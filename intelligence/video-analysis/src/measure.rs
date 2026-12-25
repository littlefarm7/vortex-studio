//! Medições objetivas com FFmpeg.

use crate::{fail, Result};
use futures_util::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::Path, time::Duration};
use vortex_native_tools::{run, CommandOutput, CommandSpec};

const MAX_DURATION: f64 = 3.0 * 3600.0;
const MAX_FRAMES: usize = 40;
const MIN_SHOT: f64 = 0.15;
const TIMEOUT: Duration = Duration::from_secs(3600);
/// Quadros extraídos ao mesmo tempo.
const TOGETHER: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub start: f64,
    pub end: f64,
    /// Número do quadro extraído do meio do plano, se houver.
    pub frame: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Swatch {
    pub hex: String,
    /// De 0 a 1.
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurements {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Trechos entre cortes secos. Fusões e transições graduais não são detectadas.
    pub shots: Vec<Shot>,
    pub palette: Vec<Swatch>,
    /// De 0 a 100.
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    /// Diferença mediana entre quadros a cada 0,25 s, de 0 a 100.
    pub motion: f64,
    /// LUFS. `None` se o vídeo não tem áudio.
    pub loudness: Option<f64>,
    pub loudness_range: Option<f64>,
    /// Volume médio de cada segundo, em LUFS.
    pub loudness_curve: Vec<f64>,
    /// Parte do vídeo em silêncio, de 0 a 1.
    pub silence_share: f64,
    /// Parte do vídeo com a imagem parada, de 0 a 1.
    #[serde(default)]
    pub still_share: Option<f64>,
    /// Maior trecho parado, em segundos.
    #[serde(default)]
    pub longest_still: Option<f64>,
    /// Segundo da primeira mudança forte na imagem.
    #[serde(default)]
    pub first_change: Option<f64>,
}

impl Measurements {
    pub fn shot_lengths(&self) -> Vec<f64> {
        let mut lengths: Vec<f64> = self.shots.iter().map(|s| s.end - s.start).collect();
        lengths.sort_by(f64::total_cmp);
        lengths
    }

    pub fn cuts_per_minute(&self) -> f64 {
        self.shots.len().saturating_sub(1) as f64 / (self.duration / 60.0)
    }

    pub fn motion_label(&self) -> &'static str {
        match self.motion {
            m if m < 1.0 => "baixo",
            m if m < 4.0 => "médio",
            _ => "alto",
        }
    }
}

pub(crate) struct Probe {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    fps: f64,
    has_audio: bool,
}

/// Mede o vídeo e grava os quadros em `frames`, que não pode existir.
/// `progress` recebe a etapa atual, em português.
pub(crate) async fn measure(
    video: &Path,
    frames: &Path,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<Measurements> {
    progress("Lendo o arquivo");
    let info = probe(video).await?;
    let tmp = tempfile::TempDir::new()?;

    progress("Detectando cortes, medindo a imagem e o som");
    // Os filtros gravam em arquivos do diretório atual: caminhos com ":" e
    // espaços exigiriam escape diferente em cada sistema.
    let graph = "[0:v:0]scale=320:-2,split=2[a][b];\
        [a]scdet=t=10,metadata=mode=print:key=lavfi.scd.time:file=cuts.txt[x];\
        [b]fps=4,signalstats,metadata=mode=print:file=stats.txt[y]";
    let args = [
        "-filter_complex",
        graph,
        "-map",
        "[x]",
        "-f",
        "null",
        "-",
        "-map",
        "[y]",
        "-f",
        "null",
        "-",
    ];
    // O som usa pouco processador: mede junto com a imagem.
    let sound = async {
        if info.has_audio {
            let filter = "silencedetect=noise=-40dB:d=0.4,ebur128=metadata=1,\
                ametadata=mode=print:file=audio.txt";
            let args = ["-map", "0:a:0", "-af", filter, "-f", "null", "-"];
            ffmpeg(tmp.path(), video, &args).await?;
        }
        Ok(())
    };
    tokio::try_join!(ffmpeg(tmp.path(), video, &args), sound)?;
    let mut shots = shots(&read(tmp.path(), "cuts.txt"), info.duration);
    let stats = read(tmp.path(), "stats.txt");
    let average = |key| mean(&values(&stats, key));

    let (still_share, longest_still, first_change) =
        pulse(&values(&stats, "lavfi.signalstats.YDIF"));

    let mut loudness = None;
    let mut loudness_range = None;
    let mut loudness_curve = vec![];
    let mut silence_share = 1.0;
    if info.has_audio {
        let audio = read(tmp.path(), "audio.txt");
        // -70 é o valor que o filtro usa quando não há som suficiente para medir.
        loudness = values(&audio, "lavfi.r128.I")
            .last()
            .copied()
            .filter(|v| *v > -70.0);
        loudness_range = loudness.and(values(&audio, "lavfi.r128.LRA").last().copied());
        loudness_curve = curve(&audio);
        silence_share = (silence(&audio, info.duration) / info.duration).clamp(0.0, 1.0);
    }

    progress("Extraindo quadros");
    fs::create_dir_all(frames)?;
    extract_frames(video, frames, &mut shots).await?;
    progress("Calculando a paleta");
    let palette = palette(frames, tmp.path()).await?;

    Ok(Measurements {
        duration: round(info.duration),
        width: info.width,
        height: info.height,
        fps: round(info.fps),
        shots,
        palette,
        // A luminância de vídeo vai de 16 a 235.
        brightness: round(((average("lavfi.signalstats.YAVG") - 16.0) / 2.19).clamp(0.0, 100.0)),
        contrast: round(
            ((average("lavfi.signalstats.YHIGH") - average("lavfi.signalstats.YLOW")) / 2.19)
                .clamp(0.0, 100.0),
        ),
        saturation: round((average("lavfi.signalstats.SATAVG") / 1.81).clamp(0.0, 100.0)),
        motion: round(median(values(&stats, "lavfi.signalstats.YDIF")) / 2.55),
        loudness,
        loudness_range,
        loudness_curve,
        // Somar zero tira o sinal de "-0".
        silence_share: round(silence_share) + 0.0,
        still_share: Some(round(still_share)),
        longest_still: Some(round(longest_still)),
        first_change,
    })
}

/// Pulso da imagem, a partir da diferença entre quadros a cada 0,25 s: parte
/// parada, maior trecho parado e primeira mudança forte.
fn pulse(differences: &[f64]) -> (f64, f64, Option<f64>) {
    const STILL: f64 = 0.4;
    const STRONG: f64 = 12.0;
    // O primeiro valor compara com um quadro que não existe.
    let differences = differences.get(1..).unwrap_or_default();
    if differences.is_empty() {
        return (0.0, 0.0, None);
    }
    let still = differences.iter().filter(|d| **d < STILL).count();
    let (mut longest, mut run) = (0, 0);
    for d in differences {
        run = if *d < STILL { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let first = differences.iter().position(|d| *d > STRONG);
    (
        still as f64 / differences.len() as f64,
        longest as f64 * 0.25,
        first.map(|i| (i + 1) as f64 * 0.25),
    )
}

pub(crate) async fn probe(video: &Path) -> Result<Probe> {
    let args = [
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.push(video.display().to_string());
    let out = execute("ffprobe", args, Path::new("."), Duration::from_secs(60)).await?;
    let unreadable = "Este arquivo não é um vídeo que o FFmpeg consiga ler.";
    if out.exit_code != Some(0) {
        return fail("invalid_video", unreadable);
    }
    let Ok(json) = serde_json::from_str::<Value>(&out.stdout) else {
        return fail("invalid_video", unreadable);
    };
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let kind = |k: &str| streams.iter().find(|s| s["codec_type"] == k);
    // Capas de áudio aparecem como vídeo de um quadro só.
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let Some(stream) = video else {
        return fail("invalid_video", "O arquivo não tem imagem de vídeo.");
    };
    let number = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok());
    let duration = number(&json["format"]["duration"])
        .or_else(|| number(&stream["duration"]))
        .unwrap_or(0.0);
    if duration < 0.5 {
        return fail(
            "invalid_video",
            "O vídeo é curto demais ou não informa a duração.",
        );
    }
    if duration > MAX_DURATION {
        return fail(
            "invalid_video",
            "O vídeo passa de 3 horas. Use um trecho menor.",
        );
    }
    let fps = stream["avg_frame_rate"]
        .as_str()
        .and_then(|r| r.split_once('/'))
        .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?))
        .filter(|f| f.is_finite())
        .unwrap_or(0.0);
    let mut size = (
        stream["width"].as_u64().unwrap_or(0) as u32,
        stream["height"].as_u64().unwrap_or(0) as u32,
    );
    // Celulares gravam deitado e marcam a rotação à parte.
    let rotated = stream["side_data_list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["rotation"].as_f64())
        .any(|r| (r.abs() - 90.0).abs() < 1.0 || (r.abs() - 270.0).abs() < 1.0);
    if rotated {
        size = (size.1, size.0);
    }
    Ok(Probe {
        duration,
        width: size.0,
        height: size.1,
        fps,
        has_audio: kind("audio").is_some(),
    })
}

fn shots(cuts: &str, duration: f64) -> Vec<Shot> {
    let mut edges = vec![0.0];
    for cut in values(cuts, "lavfi.scd.time") {
        if cut - edges[edges.len() - 1] >= MIN_SHOT && duration - cut >= MIN_SHOT {
            edges.push(cut);
        }
    }
    edges.push(duration);
    edges
        .windows(2)
        .map(|w| Shot {
            start: round(w[0]),
            end: round(w[1]),
            frame: None,
        })
        .collect()
}

/// Um quadro do meio de cada plano. Em vídeos com muitos planos, escolhe uma
/// amostra espaçada por igual.
async fn extract_frames(video: &Path, dir: &Path, shots: &mut [Shot]) -> Result<()> {
    let total = shots.len();
    let wanted = total.min(MAX_FRAMES);
    let jobs: Vec<_> = (0..wanted)
        .map(|i| {
            let at = i * total / wanted;
            (at, i as u32 + 1, (shots[at].start + shots[at].end) / 2.0)
        })
        .collect();
    let mut done = stream::iter(jobs)
        .map(|(shot, number, at)| async move {
            let at = format!("{at:.3}");
            let mut args: Vec<String> =
                ["-hide_banner", "-nostdin", "-v", "error", "-ss", &at, "-i"]
                    .map(String::from)
                    .to_vec();
            args.push(video.display().to_string());
            args.extend(
                [
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale='min(960,iw)':-2",
                    "-q:v",
                    "4",
                    "-y",
                ]
                .map(String::from),
            );
            args.push(frame_name(number));
            execute("ffmpeg", args, dir, Duration::from_secs(120)).await?;
            Ok::<_, crate::VideoError>((shot, number))
        })
        .buffer_unordered(TOGETHER);
    while let Some(result) = done.next().await {
        let (shot, number) = result?;
        // Perto do fim, o vídeo pode acabar antes do instante pedido.
        if dir.join(frame_name(number)).is_file() {
            shots[shot].frame = Some(number);
        }
    }
    drop(done);
    if shots.iter().all(|s| s.frame.is_none()) {
        return fail(
            "invalid_video",
            "Não foi possível extrair quadros deste vídeo.",
        );
    }
    Ok(())
}

pub(crate) fn frame_name(number: u32) -> String {
    format!("{number:03}.jpg")
}

/// Cores dominantes da amostra de quadros, das mais às menos presentes.
async fn palette(frames: &Path, tmp: &Path) -> Result<Vec<Swatch>> {
    let mut pixels = Vec::new();
    let mut names: Vec<_> = fs::read_dir(frames)?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    names.sort();
    for path in names {
        let mut args: Vec<String> = ["-hide_banner", "-nostdin", "-v", "error", "-i"]
            .map(String::from)
            .to_vec();
        args.push(path.display().to_string());
        args.extend(
            [
                "-vf",
                "scale=48:48",
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
                "-y",
                "px.raw",
            ]
            .map(String::from),
        );
        execute("ffmpeg", args, tmp, Duration::from_secs(60)).await?;
        pixels.extend(fs::read(tmp.join("px.raw")).unwrap_or_default());
    }
    Ok(dominant_colors(&pixels))
}

fn dominant_colors(rgb: &[u8]) -> Vec<Swatch> {
    // Agrupa em caixas de 16 níveis por canal e guarda a cor média de cada uma.
    let mut boxes = std::collections::BTreeMap::<[u8; 3], (u64, [u64; 3])>::new();
    for p in rgb.chunks_exact(3) {
        let entry = boxes.entry([p[0] >> 4, p[1] >> 4, p[2] >> 4]).or_default();
        entry.0 += 1;
        for (sum, v) in entry.1.iter_mut().zip(p) {
            *sum += u64::from(*v);
        }
    }
    let mut colors: Vec<(u64, [f64; 3])> = boxes
        .into_values()
        .map(|(n, sum)| (n, sum.map(|s| s as f64 / n as f64)))
        .collect();
    colors.sort_by_key(|c| std::cmp::Reverse(c.0));
    let distance = |a: &[f64; 3], b: &[f64; 3]| -> f64 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let mut groups: Vec<(u64, [f64; 3])> = Vec::new();
    for (n, color) in colors {
        match groups.iter_mut().find(|g| distance(&g.1, &color) < 60.0) {
            Some(group) => group.0 += n,
            None => groups.push((n, color)),
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.0));
    let total = (rgb.len() / 3).max(1) as f64;
    groups
        .into_iter()
        .take(6)
        .map(|(n, c)| Swatch {
            hex: format!("#{:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8),
            share: round(n as f64 / total),
        })
        .filter(|s| s.share >= 0.01)
        .collect()
}

async fn ffmpeg(cwd: &Path, video: &Path, rest: &[&str]) -> Result<()> {
    let mut args: Vec<String> = ["-hide_banner", "-nostdin", "-v", "error", "-i"]
        .map(String::from)
        .to_vec();
    args.push(video.display().to_string());
    args.extend(rest.iter().map(|a| a.to_string()));
    let out = execute("ffmpeg", args, cwd, TIMEOUT).await?;
    if out.timed_out {
        return fail(
            "timeout",
            "A análise passou de uma hora e foi interrompida.",
        );
    }
    if out.exit_code != Some(0) {
        let reason: String = out
            .stderr
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        return fail(
            "invalid_video",
            format!("O FFmpeg não conseguiu analisar o vídeo: {reason}"),
        );
    }
    Ok(())
}

pub(crate) async fn execute(
    program: &str,
    args: Vec<String>,
    cwd: &Path,
    timeout: Duration,
) -> Result<CommandOutput> {
    let result = run(CommandSpec {
        program: program.into(),
        args,
        cwd: cwd.into(),
        env: vec![],
        timeout,
    })
    .await;
    match result {
        Ok(out) => Ok(out),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => fail(
            "missing_program",
            format!("{program} não está instalado. Veja a tela Ferramentas."),
        ),
        Err(e) => Err(e.into()),
    }
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

/// Valores de `chave=número`, na ordem em que aparecem.
fn values(text: &str, key: &str) -> Vec<f64> {
    text.lines()
        .filter_map(|l| l.strip_prefix(key)?.strip_prefix('=')?.trim().parse().ok())
        .filter(|v: &f64| v.is_finite())
        .collect()
}

/// Volume de cada segundo. O silêncio vem como "-inf" em alguns FFmpeg, como o do macOS:
/// sem contar esses valores, a curva ficaria mais curta que o vídeo.
fn curve(audio: &str) -> Vec<f64> {
    let levels: Vec<f64> = audio
        .lines()
        .filter_map(|l| l.strip_prefix("lavfi.r128.M=")?.trim().parse().ok())
        .map(|v: f64| if v.is_finite() { v.max(-120.0) } else { -120.0 })
        .collect();
    levels
        .chunks(10)
        .map(|second| round(mean(second).max(-70.0)))
        .collect()
}

fn silence(audio: &str, duration: f64) -> f64 {
    let starts = values(audio, "lavfi.silence_start");
    let mut ends = values(audio, "lavfi.silence_end");
    // Um silêncio até o fim do vídeo não tem marca de término.
    ends.resize(starts.len(), duration);
    starts.iter().zip(ends).map(|(s, e)| (e - s).max(0.0)).sum()
}

pub(crate) fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

pub(crate) fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        (values[middle - 1] + values[middle]) / 2.0
    }
}

pub(crate) fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_keeps_its_place_in_the_volume_curve() {
        let second = |v: &str| format!("lavfi.r128.M={v}\n").repeat(10);
        for silent in ["-inf", "nan", "-120.691"] {
            let audio = [second("-20.0"), second(silent), second("-30.0")].concat();
            assert_eq!(curve(&audio), [-20.0, -70.0, -30.0], "{silent}");
        }
    }

    #[test]
    fn pulse_finds_still_parts_and_the_first_change() {
        assert_eq!(pulse(&[0.0]), (0.0, 0.0, None));
        let (share, longest, first) = pulse(&[90.0, 0.0, 0.1, 20.0, 0.0, 0.0, 0.0, 3.0]);
        assert!((share - 5.0 / 7.0).abs() < 1e-9);
        assert_eq!((longest, first), (0.75, Some(0.75)));
    }

    #[test]
    fn colors_are_grouped_by_presence() {
        let mut px = [250u8, 10, 10].repeat(60);
        px.extend([240u8, 20, 20].repeat(10));
        px.extend([5u8, 5, 5].repeat(30));
        let colors = dominant_colors(&px);
        assert_eq!(colors.len(), 2);
        assert_eq!((colors[0].share, colors[1].share), (0.7, 0.3));
        assert_eq!(colors[1].hex, "#050505");
        assert!(dominant_colors(&[]).is_empty());
    }

    #[test]
    fn silence_until_the_end_counts() {
        let audio = "lavfi.silence_start=1\nlavfi.silence_end=2\nlavfi.silence_start=8\n";
        assert_eq!(silence(audio, 10.0), 3.0);
    }
}
