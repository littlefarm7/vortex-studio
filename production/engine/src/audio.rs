//! Narração e mixagem.

use crate::{
    fail,
    narrator::{Line, Narrator},
    plan::{LayerKind, PlanDoc},
    Progress, Result,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use vortex_native_tools::{run, CommandOutput, CommandSpec};

const TIMEOUT: Duration = Duration::from_secs(1800);
/// Respiro antes e depois da fala, em segundos.
pub(crate) const LEAD: f64 = 0.15;
const TAIL: f64 = 0.35;
/// Volume final, o valor usado pelas principais plataformas.
pub(crate) const TARGET_LUFS: f64 = -14.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceEngine {
    /// A voz do sistema: SAPI, `say` ou eSpeak NG.
    #[default]
    System,
    /// Piper: a voz mais leve. Aceita também um arquivo do usuário.
    Piper,
    /// Kokoro: natural e rápido.
    Kokoro,
    /// Qwen3-TTS: o mais expressivo; mais lento sem placa de vídeo.
    Qwen,
    /// Voicebox, o narrador principal: vozes de referência, em 23 línguas.
    Voicebox,
    /// VoiceStudio, um aplicativo à parte aberto neste computador.
    Voicestudio,
    /// Sem voz sintética: só gravações.
    None,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    pub engine: VoiceEngine,
    /// Arquivo .onnx do Piper, ou o identificador da voz nos outros narradores.
    pub model: String,
}

impl Voice {
    /// Gera todas as falas do vídeo de uma vez.
    fn natural(&self, narrator: Option<&Narrator>) -> bool {
        use VoiceEngine::{Kokoro, Piper, Qwen, Voicebox, Voicestudio};
        match self.engine {
            Kokoro | Qwen | Voicebox | Voicestudio => true,
            // Um arquivo do usuário também funciona com um Piper instalado por ele.
            Piper => {
                Path::new(&self.model).extension().is_none()
                    || narrator.is_some_and(Narrator::speaks_piper)
            }
            _ => false,
        }
    }
}

/// Fala pronta de uma cena.
#[derive(Debug, Clone)]
pub(crate) struct Speech {
    pub file: PathBuf,
    pub seconds: f64,
}

/// Fala de cada cena, na ordem. `None` se a cena não tem narração ou voz.
/// Sem `narrator`, usa só o que já foi gerado.
pub(crate) async fn speeches(
    plan: &PlanDoc,
    channel_dir: &Path,
    audio_dir: &Path,
    voice: &Voice,
    narrator: Option<&Narrator>,
    progress: &Progress,
) -> Result<Vec<Option<Speech>>> {
    fs::create_dir_all(audio_dir)?;
    let natural = voice.natural(narrator);
    let mut files = Vec::with_capacity(plan.scenes.len());
    // Falas novas das vozes naturais, geradas juntas.
    let mut lines: Vec<Line> = vec![];
    let mut missing = vec![];
    for scene in &plan.scenes {
        let recorded = scene.narration_file.as_ref().map(|f| channel_dir.join(f));
        let text = scene.narration.trim();
        if recorded.is_none() && (text.is_empty() || voice.engine == VoiceEngine::None) {
            files.push(None);
            continue;
        }
        // O nome muda com o texto, a voz e a tentativa: só o que mudou é gerado de novo.
        let source = match &recorded {
            Some(path) => {
                let modified = fs::metadata(path)?.modified().ok();
                format!("{}|{modified:?}", path.display())
            }
            None if scene.narration_take > 0 => format!(
                "{text}|{:?}|{}|{}",
                voice.engine, voice.model, scene.narration_take
            ),
            None => format!("{text}|{:?}|{}", voice.engine, voice.model),
        };
        let digest = Sha256::digest(source.as_bytes());
        let id: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();
        let file = audio_dir.join(format!("scene-{:03}-{id}.wav", scene.number));
        if !file.is_file() {
            if narrator.is_none() {
                files.push(None);
                continue;
            }
            let raw = file.with_extension("bruto.wav");
            if recorded.is_none() && natural && !raw.is_file() {
                lines.push(Line {
                    text: text.into(),
                    output: raw.clone(),
                    take: scene.narration_take,
                });
            }
            missing.push((files.len(), recorded, raw));
        }
        files.push(Some(file));
    }

    if let Some(narrator) = narrator {
        // Uma parada no meio não perde as falas prontas: cada uma já é um arquivo.
        narrator.generate(voice, &lines, progress).await?;
    }
    let total = missing.len();
    for (i, (index, recorded, raw)) in missing.into_iter().enumerate() {
        progress(&format!("Preparando a narração {} de {total}", i + 1), None);
        let Some(file) = &files[index] else { continue };
        if let Some(path) = recorded {
            clean(&path, file).await?;
        } else if natural {
            let cleaned = clean(&raw, file).await;
            // Também em caso de erro: uma fala ruim não pode ser reaproveitada.
            let _ = fs::remove_file(&raw);
            cleaned?;
        } else {
            let tmp = tempfile::TempDir::new()?;
            let text = plan.scenes[index].narration.trim();
            clean(&synthesize(text, voice, tmp.path()).await?, file).await?;
        }
    }

    let mut out = Vec::with_capacity(files.len());
    for file in files {
        out.push(match file {
            Some(file) => Some(Speech {
                seconds: duration(&file).await?,
                file,
            }),
            None => None,
        });
    }
    if let Some(pace) = plan.pace {
        quicken(plan, &mut out, pace).await?;
    }
    Ok(out)
}

/// Palavras por minuto das vozes no ritmo natural, para textos curtos demais para medir.
const NATURAL_PACE: f64 = 200.0;
/// Acima disto, a fala perde a clareza.
const FASTEST: f64 = 1.6;

/// Quanto acelerar para chegar ao ritmo pedido, em passos de 0,05. Nunca desacelera.
fn speed(words: f64, seconds: f64, pace: f64) -> f64 {
    // Quarenta palavras de peso: uma frase solta não decide a velocidade.
    let natural = (words + 40.0) / (seconds / 60.0 + 40.0 / NATURAL_PACE);
    ((pace / natural).clamp(1.0, FASTEST) * 20.0).round() / 20.0
}

/// Acelera as falas geradas, sem mudar o tom. A mesma velocidade vale para o vídeo todo,
/// e as gravações do usuário ficam como estão.
async fn quicken(plan: &PlanDoc, speeches: &mut [Option<Speech>], pace: f64) -> Result<()> {
    let spoken = |i: usize| plan.scenes[i].narration_file.is_none();
    let (mut words, mut seconds) = (0, 0.0);
    for (i, speech) in speeches.iter().enumerate() {
        if let Some(speech) = speech.as_ref().filter(|_| spoken(i)) {
            words += plan.scenes[i].narration.split_whitespace().count();
            seconds += speech.seconds;
        }
    }
    let speed = speed(words as f64, seconds, pace);
    if speed < 1.05 {
        return Ok(());
    }
    for (i, speech) in speeches.iter_mut().enumerate() {
        let Some(speech) = speech.as_mut().filter(|_| spoken(i)) else {
            continue;
        };
        // A fala natural fica guardada: mudar o ritmo não gera a voz de novo.
        let file = speech
            .file
            .with_extension(format!("x{:.0}.wav", speed * 100.0));
        if !file.is_file() {
            let partial = file.with_extension("parcial.wav");
            let args = [
                "-i",
                &speech.file.display().to_string(),
                "-af",
                &format!("atempo={speed}"),
                &partial.display().to_string(),
            ];
            let done = ffmpeg(args.map(String::from).to_vec()).await?;
            if done.exit_code != Some(0) {
                return fail("voice", "Não foi possível acelerar a narração.");
            }
            fs::rename(partial, &file)?;
        }
        speech.seconds = duration(&file).await?;
        speech.file = file;
    }
    Ok(())
}

/// Duração da cena: a do plano, ou a da fala com respiro, se for maior.
pub(crate) fn scene_seconds(planned: f64, speech: Option<&Speech>) -> f64 {
    speech.map_or(planned, |s| planned.max(LEAD + s.seconds + TAIL))
}

/// Gera uma frase de amostra e devolve o WAV.
pub async fn speak_sample(
    voice: &Voice,
    narrator: &Narrator,
    progress: &Progress,
) -> Result<Vec<u8>> {
    if voice.engine == VoiceEngine::None {
        return fail("invalid", "Escolha uma voz para ouvir a amostra.");
    }
    let tmp = tempfile::TempDir::new()?;
    let text = "Esta é a voz que vai narrar os seus vídeos.";
    let raw = match voice.natural(Some(narrator)) {
        true => {
            let line = Line {
                text: text.into(),
                output: tmp.path().join("fala.wav"),
                take: 0,
            };
            let lines = [line];
            narrator.generate(voice, &lines, progress).await?;
            let [line] = lines;
            line.output
        }
        false => synthesize(text, voice, tmp.path()).await?,
    };
    let file = tmp.path().join("amostra.wav");
    clean(&raw, &file).await?;
    Ok(fs::read(file)?)
}

async fn synthesize(text: &str, voice: &Voice, dir: &Path) -> Result<PathBuf> {
    let input = dir.join("fala.txt");
    fs::write(&input, text)?;
    let path = |p: &Path| p.display().to_string();
    let mut env = vec![];
    let (program, args, output) = match voice.engine {
        VoiceEngine::Piper => {
            if !Path::new(&voice.model).is_file() {
                return fail(
                    "voice",
                    "O arquivo de voz do Piper não foi encontrado. Escolha-o em Configurações.",
                );
            }
            let out = dir.join("fala.wav");
            let args = ["-m", &voice.model, "-i", &path(&input), "-f", &path(&out)];
            ("piper", args.map(String::from).to_vec(), out)
        }
        _ if cfg!(target_os = "macos") => {
            let out = dir.join("fala.aiff");
            let args = ["-f", &path(&input), "-o", &path(&out)];
            ("say", args.map(String::from).to_vec(), out)
        }
        _ if cfg!(windows) => {
            let out = dir.join("fala.wav");
            env.push(("VORTEX_SPEECH_IN", path(&input)));
            env.push(("VORTEX_SPEECH_OUT", path(&out)));
            let script = "Add-Type -AssemblyName System.Speech; \
                $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
                $s.SetOutputToWaveFile($env:VORTEX_SPEECH_OUT); \
                $s.Speak([IO.File]::ReadAllText($env:VORTEX_SPEECH_IN)); $s.Dispose()";
            let args = ["-NoProfile", "-NonInteractive", "-Command", script];
            ("powershell", args.map(String::from).to_vec(), out)
        }
        _ => {
            let out = dir.join("fala.wav");
            let args = [
                "-v",
                "pt-br",
                "-s",
                "155",
                "-f",
                &path(&input),
                "-w",
                &path(&out),
            ];
            ("espeak-ng", args.map(String::from).to_vec(), out)
        }
    };
    let result = run(CommandSpec {
        program: program.into(),
        args,
        cwd: dir.into(),
        env,
        timeout: TIMEOUT,
    })
    .await;
    let done = match result {
        Ok(done) => done,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return fail(
                "voice",
                format!("{program} não está instalado. Instale-o, escolha outra voz em Configurações ou use gravações."),
            )
        }
        Err(e) => return Err(e.into()),
    };
    if done.exit_code != Some(0) || !output.is_file() {
        let reason = done
            .stderr
            .lines()
            .last()
            .unwrap_or("sem detalhes")
            .to_string();
        return fail("voice", format!("A voz não gerou o áudio: {reason}"));
    }
    Ok(output)
}

/// Corta o silêncio das pontas e padroniza o formato e o volume da fala.
async fn clean(raw: &Path, file: &Path) -> Result<()> {
    let trim = "silenceremove=start_periods=1:start_threshold=-50dB";
    let filter =
        format!("{trim},areverse,{trim},areverse,loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000");
    let partial = file.with_extension("parcial.wav");
    let args = [
        "-i",
        &raw.display().to_string(),
        "-vn",
        "-af",
        &filter,
        "-ac",
        "2",
        "-ar",
        "48000",
        &partial.display().to_string(),
    ];
    let done = ffmpeg(args.map(String::from).to_vec()).await?;
    if done.exit_code != Some(0) || duration(&partial).await.unwrap_or(0.0) < 0.05 {
        let _ = fs::remove_file(&partial);
        return fail(
            "voice",
            "O áudio da narração está vazio ou não pôde ser lido.",
        );
    }
    fs::rename(partial, file)?;
    Ok(())
}

pub(crate) async fn duration(file: &Path) -> Result<f64> {
    let args = [
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "csv=p=0",
    ];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.push(file.display().to_string());
    let out = tool("ffprobe", args).await?;
    match out.stdout.trim().parse::<f64>() {
        Ok(seconds) => Ok(seconds),
        Err(_) => fail(
            "invalid_audio",
            format!("Não foi possível ler {}.", file.display()),
        ),
    }
}

async fn has_sound(file: &Path) -> Result<bool> {
    let args = "-v error -select_streams a -show_entries stream=index -of csv=p=0";
    let mut args: Vec<String> = args.split(' ').map(String::from).collect();
    args.push(file.display().to_string());
    Ok(!tool("ffprobe", args).await?.stdout.trim().is_empty())
}

/// Junta narração, trilha e efeitos e coloca o som no vídeo mudo. Devolve
/// `false` se não havia nenhum som.
pub(crate) async fn mix(
    plan: &PlanDoc,
    channel_dir: &Path,
    speeches: &[Option<Speech>],
    lengths: &[f64],
    silent: &Path,
    output: &Path,
) -> Result<bool> {
    let total: f64 = lengths.iter().sum();
    let mut args = vec!["-i".to_string(), silent.display().to_string()];
    let mut filters = Vec::new();
    let mut voices = Vec::new();
    let mut effects = Vec::new();
    let mut inputs = 1;
    let mut start = 0.0;
    for ((scene, speech), length) in plan.scenes.iter().zip(speeches).zip(lengths) {
        let mut place = |file: &Path,
                         cut: Option<(f64, f64)>,
                         at: f64,
                         volume: f64,
                         list: &mut Vec<String>| {
            if let Some((from, seconds)) = cut {
                args.extend([
                    "-ss".into(),
                    from.to_string(),
                    "-t".into(),
                    seconds.to_string(),
                ]);
            }
            args.extend(["-i".into(), file.display().to_string()]);
            let ms = (at * 1000.0).round() as u64;
            let label = format!("[s{inputs}]");
            filters.push(format!(
                "[{inputs}:a]aresample=48000,aformat=channel_layouts=stereo,volume={volume},adelay={ms}:all=1{label}"
            ));
            list.push(label);
            inputs += 1;
        };
        if let Some(speech) = speech {
            place(&speech.file, None, start + LEAD, 1.0, &mut voices);
        }
        for layer in &scene.layers {
            let LayerKind::Video {
                src, from, sound, ..
            } = &layer.kind
            else {
                continue;
            };
            let file = channel_dir.join(src);
            if *sound <= 0.0 || layer.start >= *length || !has_sound(&file).await? {
                continue;
            }
            let end = layer.end.unwrap_or(*length).min(*length);
            place(
                &file,
                Some((*from, end - layer.start)),
                start + layer.start,
                *sound,
                &mut effects,
            );
        }
        for effect in &scene.sound_effects {
            let at = start + effect.at.min(*length);
            place(
                &channel_dir.join(&effect.file),
                None,
                at,
                effect.volume,
                &mut effects,
            );
        }
        start += length;
    }

    let join = |labels: &[String], name: &str| {
        format!(
            "{}amix=inputs={}:normalize=0:duration=longest,apad,atrim=0:{total}{name}",
            labels.concat(),
            labels.len()
        )
    };
    let mut parts = Vec::new();
    if !voices.is_empty() {
        filters.push(join(&voices, "[voz]"));
        parts.push("[voz]".to_string());
    }
    if let Some(music) = &plan.music {
        args.extend([
            "-stream_loop".into(),
            "-1".into(),
            "-i".into(),
            channel_dir.join(&music.file).display().to_string(),
        ]);
        let fade = (total - 1.5).max(0.0);
        filters.push(format!(
            "[{inputs}:a]aresample=48000,aformat=channel_layouts=stereo,volume={},atrim=0:{total},afade=t=in:d=0.8,afade=t=out:st={fade}:d=1.5[trilha]",
            music.volume
        ));
        if voices.is_empty() {
            parts.push("[trilha]".into());
        } else {
            // A trilha abaixa enquanto há fala.
            filters.push("[voz]asplit=2[voz1][voz2]".into());
            filters.push("[trilha][voz2]sidechaincompress=threshold=0.03:ratio=8:attack=80:release=500[baixa]".into());
            parts = vec!["[voz1]".into(), "[baixa]".into()];
        }
    }
    if !effects.is_empty() {
        filters.push(join(&effects, "[efeitos]"));
        parts.push("[efeitos]".into());
    }
    if parts.is_empty() {
        fs::copy(silent, output)?;
        return Ok(false);
    }
    filters.push(format!(
        "{}amix=inputs={}:normalize=0:duration=longest,atrim=0:{total},loudnorm=I={TARGET_LUFS}:TP=-1.5:LRA=11,aresample=48000[som]",
        parts.concat(),
        parts.len()
    ));
    args.extend(
        [
            "-filter_complex",
            &filters.join(";"),
            "-map",
            "0:v",
            "-map",
            "[som]",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ]
        .map(String::from),
    );
    args.push(output.display().to_string());
    let done = ffmpeg(args).await?;
    if done.exit_code != Some(0) {
        let reason: String = done
            .stderr
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        return fail("mix", format!("Falha ao juntar o som: {reason}"));
    }
    Ok(true)
}

pub(crate) async fn ffmpeg(args: Vec<String>) -> Result<CommandOutput> {
    let mut all: Vec<String> = ["-y", "-hide_banner", "-nostdin", "-v", "error"]
        .map(String::from)
        .to_vec();
    all.extend(args);
    tool("ffmpeg", all).await
}

pub(crate) async fn tool(program: &str, args: Vec<String>) -> Result<CommandOutput> {
    let result = run(CommandSpec {
        program: program.into(),
        args,
        cwd: std::env::temp_dir(),
        env: vec![],
        timeout: TIMEOUT,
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

/// Divide a fala em legendas curtas. O tempo de cada uma é proporcional ao
/// tamanho do texto: uma aproximação, não a posição exata das palavras.
pub(crate) fn captions(text: &str, seconds: f64, max_chars: usize) -> Vec<(f64, f64, String)> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        // Uma frase nova começa em outra legenda.
        let fits = lines.last().is_some_and(|l| {
            l.chars().count() + word.chars().count() < max_chars && !l.ends_with(['.', '!', '?'])
        });
        match lines.last_mut() {
            Some(line) if fits => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    let total: usize = lines.iter().map(|l| l.chars().count()).sum();
    let mut at = LEAD;
    lines
        .into_iter()
        .map(|line| {
            let start = at;
            at += seconds * line.chars().count() as f64 / total.max(1) as f64;
            (start, at, line)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narration_follows_the_reference_pace() {
        // 100 palavras em 30 s são 200 por minuto.
        assert_eq!(speed(100.0, 30.0, 260.0), 1.3);
        assert_eq!(speed(100.0, 30.0, 150.0), 1.0);
        assert_eq!(speed(100.0, 30.0, 900.0), FASTEST);
        // Uma frase curta e rápida não muda muito a conta.
        assert!((speed(5.0, 1.0, 260.0) - 1.25).abs() < 0.06);
    }

    #[test]
    fn captions_cover_the_speech_in_order() {
        let lines = captions(
            "O gelo recuou. Uma rota apareceu no mapa do mundo inteiro.",
            4.0,
            24,
        );
        let text: Vec<&str> = lines.iter().map(|l| l.2.as_str()).collect();
        assert_eq!(
            text,
            [
                "O gelo recuou.",
                "Uma rota apareceu no",
                "mapa do mundo inteiro."
            ]
        );
        assert!((lines[2].1 - (LEAD + 4.0)).abs() < 1e-6);
        assert!(lines.windows(2).all(|w| w[0].1 == w[1].0));
        assert!(captions("", 1.0, 20).is_empty());
    }
}
