//! Inspeção do vídeo pronto. Uma produção só termina depois destas verificações.

use crate::{
    audio::{duration, ffmpeg, tool, TARGET_LUFS},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ok,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub level: Level,
    pub scene: Option<u32>,
    pub message: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.scene {
            Some(n) => write!(f, "Cena {n}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Começo e fim de cada cena no vídeo pronto.
pub(crate) struct Expected<'a> {
    pub width: u32,
    pub height: u32,
    pub scenes: &'a [(u32, f64, f64)],
    pub has_sound: bool,
}

pub(crate) async fn inspect(video: &Path, expected: &Expected<'_>) -> Result<Vec<Finding>> {
    let mut out = Vec::new();
    let mut add = |level, scene, message: String| {
        out.push(Finding {
            level,
            scene,
            message,
        })
    };
    let total = expected.scenes.last().map_or(0.0, |s| s.2);
    let seconds = duration(video).await?;
    if (seconds - total).abs() > 0.3 {
        add(
            Level::Error,
            None,
            format!("O vídeo tem {seconds:.1} s, mas deveria ter {total:.1} s."),
        );
    }
    let args = [
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height",
        "-of",
        "csv=p=0",
    ];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.push(video.display().to_string());
    let size = tool("ffprobe", args).await?.stdout;
    let wanted = format!("{},{}", expected.width, expected.height);
    if size.trim().trim_end_matches(',') != wanted {
        add(
            Level::Error,
            None,
            format!("A imagem saiu em {}, e não em {wanted}.", size.trim()),
        );
    }

    let tmp = tempfile::TempDir::new()?;
    let log = tmp.path().join("som.txt");
    let picture = |filter: &str, key: &str| {
        let filter = format!("{filter},metadata=mode=print:key={key}:file=-");
        vec![
            "-i".to_string(),
            video.display().to_string(),
            "-an".into(),
            "-vf".into(),
            filter,
            "-f".into(),
            "null".into(),
            // A saída de texto já usa a saída padrão.
            log.with_extension("nada").display().to_string(),
        ]
    };
    let scene_at = |t: f64| {
        expected
            .scenes
            .iter()
            .find(|(_, start, end)| t >= *start && t < *end)
            .map(|s| s.0)
    };
    // Preto por mais de 1 s costuma ser cena vazia ou material que não carregou.
    let black = ffmpeg(picture(
        "scale=320:-2,blackdetect=d=1:pix_th=0.06:pic_th=0.995",
        "lavfi.black_start",
    ))
    .await?;
    let ends = ffmpeg(picture(
        "scale=320:-2,blackdetect=d=1:pix_th=0.06:pic_th=0.995",
        "lavfi.black_end",
    ))
    .await?;
    for (start, end) in black_spans(&black.stdout, &ends.stdout, seconds) {
        add(
            Level::Warning,
            scene_at(start),
            format!("Tela preta de {start:.1} a {end:.1} s."),
        );
    }
    let frozen = ffmpeg(picture(
        "scale=320:-2,freezedetect=n=0.0005:d=6",
        "lavfi.freezedetect.freeze_start",
    ))
    .await?;
    for t in values(&frozen.stdout, "lavfi.freezedetect.freeze_start") {
        add(
            Level::Warning,
            scene_at(t),
            format!("Imagem parada por mais de 6 s a partir de {t:.1} s."),
        );
    }

    if expected.has_sound {
        let filter = "ebur128=metadata=1:peak=true,ametadata=mode=print:file=-";
        let args = [
            "-i",
            &video.display().to_string(),
            "-vn",
            "-af",
            filter,
            "-f",
            "null",
            &log.display().to_string(),
        ];
        let sound = ffmpeg(args.map(String::from).to_vec()).await?;
        match values(&sound.stdout, "lavfi.r128.I").last() {
            Some(loudness) if *loudness > -70.0 => {
                let far = (loudness - TARGET_LUFS).abs() > 3.0;
                add(
                    if far { Level::Warning } else { Level::Ok },
                    None,
                    format!("Volume final: {loudness:.1} LUFS (alvo: {TARGET_LUFS:.0})."),
                );
            }
            _ => add(Level::Error, None, "O som do vídeo está mudo.".into()),
        }
    } else {
        add(
            Level::Warning,
            None,
            "O vídeo não tem som. Configure uma voz, grave a narração ou escolha uma trilha."
                .into(),
        );
    }
    if !out.iter().any(|f| f.level == Level::Error) {
        out.insert(
            0,
            Finding {
                level: Level::Ok,
                scene: None,
                message: "Duração e tamanho conferidos.".into(),
            },
        );
    }
    Ok(out)
}

/// Trechos pretos de 1 s ou mais. O filtro marca o começo de qualquer trecho,
/// por mais curto que seja, e não marca o fim do último.
fn black_spans(starts: &str, ends: &str, total: f64) -> Vec<(f64, f64)> {
    let ends = values(ends, "lavfi.black_end");
    values(starts, "lavfi.black_start")
        .into_iter()
        .map(|s| (s, ends.iter().copied().find(|e| *e > s).unwrap_or(total)))
        .filter(|(s, e)| e - s >= 1.0)
        .collect()
}

/// Um quadro do vídeo, em JPEG.
pub(crate) async fn frame(video: &Path, at: f64) -> Result<Vec<u8>> {
    let tmp = tempfile::TempDir::new()?;
    let file = tmp.path().join("q.jpg");
    let args = [
        "-ss",
        &format!("{at:.3}"),
        "-i",
        &video.display().to_string(),
        "-frames:v",
        "1",
        "-vf",
        "scale=-2:'min(720,ih)'",
        "-q:v",
        "4",
        &file.display().to_string(),
    ];
    ffmpeg(args.map(String::from).to_vec()).await?;
    Ok(fs::read(file)?)
}

fn values(text: &str, key: &str) -> Vec<f64> {
    text.lines()
        .filter_map(|l| l.strip_prefix(key)?.strip_prefix('=')?.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_black_moments_are_ignored() {
        let starts = "lavfi.black_start=0\nlavfi.black_start=4\nlavfi.black_start=9\n";
        let ends = "lavfi.black_end=0.4\nlavfi.black_end=5.5\n";
        assert_eq!(black_spans(starts, ends, 9.5), [(4.0, 5.5)]);
        assert_eq!(black_spans("lavfi.black_start=8", "", 10.0), [(8.0, 10.0)]);
    }
}
