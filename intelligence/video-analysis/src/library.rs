//! Biblioteca de referências: liga o banco, a pasta `References/` e as medições.
//! O banco nunca fica travado enquanto um programa externo roda.

use crate::{
    fail,
    link::{self, VIDEO_EXTENSIONS},
    measure::{self, execute, frame_name, Measurements},
    Result, Transcript,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use vortex_research::Web;
use vortex_storage::{StorageError, Store, VideoRef};

pub type SharedStore = Mutex<Store>;

pub(crate) fn lock(store: &SharedStore) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(|e| e.into_inner())
}

/// Registra o link. O título vem do site, quando ele informa.
pub async fn add_link(
    store: &SharedStore,
    web: &Web,
    channel_id: &str,
    url: &str,
) -> Result<VideoRef> {
    let url = url.trim();
    let info = match web.video_info(url).await {
        Ok(info) => info,
        Err(e) if e.code == "invalid" => return fail("invalid", e.message),
        // Sem resposta do site, a referência ainda pode receber o arquivo.
        Err(_) => None,
    };
    let (title, author) = info
        .filter(|i| !i.title.is_empty())
        .map(|i| (i.title, i.author))
        .unwrap_or_else(|| (url.to_string(), String::new()));
    Ok(lock(store).add_video_ref(channel_id, &title, &author, url)?)
}

/// Cria a referência a partir de um arquivo do computador, que é copiado.
pub async fn add_file(store: &SharedStore, channel_id: &str, source: &Path) -> Result<VideoRef> {
    check_video(source).await?;
    let title = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Vídeo".into());
    let reference = lock(store).add_video_ref(channel_id, &title, "", "")?;
    copy_in(store, channel_id, reference.id, source).await
}

/// Entrega o arquivo de uma referência que só tinha o link, ou troca o atual.
pub async fn attach_file(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    source: &Path,
) -> Result<VideoRef> {
    check_video(source).await?;
    copy_in(store, channel_id, id, source).await
}

/// Baixa o vídeo do link com o yt-dlp. A interface confirma antes com o usuário
/// que ele pode usar o material.
pub async fn download(store: &SharedStore, channel_id: &str, id: i64) -> Result<VideoRef> {
    let reference = lock(store).get_video_ref(channel_id, id)?;
    if reference.url.is_empty() {
        return fail("invalid", "Esta referência não tem link.");
    }
    let tmp = tempfile::TempDir::new()?;
    let found = link::download(&reference.url, tmp.path()).await?;
    check_video(&found.video).await?;
    copy_in(store, channel_id, id, &found.video).await?;
    if let Some(path) = found.subtitles {
        // A legenda é um extra: um formato estranho não invalida o vídeo.
        if let Ok(text) = fs::read_to_string(path) {
            let _ = import_transcript(store, channel_id, id, &text);
        }
    }
    Ok(lock(store).get_video_ref(channel_id, id)?)
}

async fn check_video(path: &Path) -> Result<()> {
    if extension(path).is_none() {
        return fail(
            "invalid_video",
            format!("Use um arquivo de vídeo: {}.", VIDEO_EXTENSIONS.join(", ")),
        );
    }
    measure::probe(path).await.map(|_| ())
}

fn extension(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    VIDEO_EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

async fn copy_in(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    source: &Path,
) -> Result<VideoRef> {
    let (dir, old) = {
        let store = lock(store);
        let reference = store.get_video_ref(channel_id, id)?;
        let dir = store.require_available(channel_id)?;
        (
            dir.join("References").join(reference.dir_name),
            reference.file,
        )
    };
    let name = format!(
        "video.{}",
        extension(source).unwrap_or_else(|| "mp4".into())
    );
    let (from, to, staging) = (source.to_path_buf(), dir.join(&name), dir.join(".copia"));
    let old = old.map(|f| dir.join(f));
    let copied = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        fs::copy(&from, &staging).inspect_err(|_| {
            let _ = fs::remove_file(&staging);
        })?;
        // A cópia anterior foi feita pelo aplicativo; o original do usuário não é tocado.
        if let Some(old) = old.filter(|o| o.is_file()) {
            fs::remove_file(old)?;
        }
        fs::rename(&staging, &to)
    });
    copied.await.map_err(std::io::Error::other)??;
    let store = lock(store);
    store.set_video_file(channel_id, id, &name)?;
    Ok(store.get_video_ref(channel_id, id)?)
}

pub(crate) fn paths(store: &SharedStore, channel_id: &str, id: i64) -> Result<(PathBuf, PathBuf)> {
    let store = lock(store);
    let reference = store.get_video_ref(channel_id, id)?;
    let Some(file) = reference.file else {
        return fail(
            "missing_file",
            format!(
                "A referência \"{}\" ainda não tem o arquivo de vídeo.",
                reference.title
            ),
        );
    };
    let dir = store
        .require_available(channel_id)?
        .join("References")
        .join(reference.dir_name);
    let video = dir.join(file);
    if !video.is_file() {
        return Err(StorageError::FolderMissing(video).into());
    }
    Ok((dir, video))
}

/// Mede o vídeo e guarda o resultado e os quadros.
pub async fn analyze(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<Measurements> {
    let (dir, video) = paths(store, channel_id, id)?;
    let staging = tempfile::Builder::new()
        .prefix(".quadros-")
        .tempdir_in(&dir)?;
    let new_frames = staging.path().join("frames");
    let result = measure::measure(&video, &new_frames, progress).await?;
    let frames = dir.join("frames");
    if frames.is_dir() {
        fs::remove_dir_all(&frames)?;
    }
    fs::rename(&new_frames, &frames)?;
    let value = serde_json::to_value(&result).map_err(StorageError::from)?;
    let text = serde_json::to_string_pretty(&value).map_err(StorageError::from)?;
    fs::write(dir.join("measurements.json"), text)?;
    lock(store).set_measurements(channel_id, id, &value)?;
    Ok(result)
}

/// JPEG de um quadro extraído.
pub fn frame(store: &Store, channel_id: &str, id: i64, number: u32) -> Result<Vec<u8>> {
    let reference = store.get_video_ref(channel_id, id)?;
    let path = store
        .channel_dir(channel_id)?
        .join("References")
        .join(reference.dir_name)
        .join("frames")
        .join(frame_name(number));
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(_) => fail(
            "invalid",
            format!("O quadro {number} não existe nesta referência."),
        ),
    }
}

/// Guarda uma legenda ou transcrição pronta.
pub fn import_transcript(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    text: &str,
) -> Result<Transcript> {
    let transcript = Transcript::parse(text)?;
    let value = serde_json::to_value(&transcript).map_err(StorageError::from)?;
    lock(store).set_transcript(channel_id, id, &value)?;
    Ok(transcript)
}

/// Programa que ouve, instalado pelo aplicativo. Recebe depois o áudio, a saída e o
/// limite em segundos.
#[derive(Debug, Clone)]
pub struct Listener {
    pub program: PathBuf,
    pub args: Vec<PathBuf>,
}

/// Quanto se ouve de uma referência longa durante o estudo: basta para medir o ritmo.
const ENOUGH: u32 = 600;

/// Ouve a referência durante o estudo, se ainda não há transcrição. Um vídeo sem fala
/// fica marcado, para não ser ouvido de novo.
pub async fn listen(store: &SharedStore, channel_id: &str, id: i64, listener: &Listener) {
    // Usa o processador todo: uma de cada vez.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let Ok((dir, video)) = paths(store, channel_id, id) else {
        return;
    };
    let known = lock(store)
        .get_video_ref(channel_id, id)
        .is_ok_and(|r| r.transcript.is_some());
    let mark = dir.join("sem-fala");
    let newer = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
    if known || newer(&mark).is_some_and(|m| Some(m) >= newer(&video)) {
        return;
    }
    // Um extra: sem ele, o estudo continua.
    if let Err(e) = hear(store, channel_id, id, &video, listener, ENOUGH).await {
        if e.code() == "invalid_transcript" {
            let _ = fs::write(mark, "");
        }
    }
}

async fn hear(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    video: &Path,
    listener: &Listener,
    limit: u32,
) -> Result<Transcript> {
    let tmp = tempfile::TempDir::new()?;
    let args = [
        "-v",
        "error",
        "-nostdin",
        "-i",
        &video.display().to_string(),
        "-t",
        &limit.to_string(),
        "-vn",
        "-ac",
        "1",
        "-ar",
        "16000",
        "-c:a",
        "pcm_s16le",
        "fala.wav",
    ];
    let hour = Duration::from_secs(3600);
    execute("ffmpeg", args.map(String::from).to_vec(), tmp.path(), hour).await?;
    if !tmp.path().join("fala.wav").is_file() {
        return fail("invalid_transcript", "Este vídeo não tem som.");
    }
    let mut args: Vec<String> = listener
        .args
        .iter()
        .map(|a| a.display().to_string())
        .collect();
    args.extend(["fala.wav".into(), "video.json".into(), limit.to_string()]);
    let program = listener.program.display().to_string();
    let out = execute(&program, args, tmp.path(), hour).await?;
    let Ok(text) = fs::read_to_string(tmp.path().join("video.json")) else {
        let reason = out.stderr.lines().last().unwrap_or_default().to_string();
        return fail(
            "transcription",
            format!("A fala não foi transcrita. {reason}"),
        );
    };
    if !text.contains("\"text\"") {
        return fail("invalid_transcript", "Não há fala neste vídeo.");
    }
    import_transcript(store, channel_id, id, &text)
}

/// Transcreve com o ouvinte do aplicativo ou, sem ele, com o programa `whisper`
/// (openai-whisper), que baixa o modelo da internet na primeira vez.
pub async fn transcribe(
    store: &SharedStore,
    channel_id: &str,
    id: i64,
    listener: Option<&Listener>,
) -> Result<Transcript> {
    let (_, video) = paths(store, channel_id, id)?;
    if let Some(listener) = listener {
        return hear(store, channel_id, id, &video, listener, 4 * 3600).await;
    }
    let tmp = tempfile::TempDir::new()?;
    let mut args = vec![video.display().to_string()];
    args.extend(
        [
            "--model",
            "small",
            "--output_format",
            "json",
            "--output_dir",
            ".",
            "--verbose",
            "False",
        ]
        .map(String::from),
    );
    let out = execute("whisper", args, tmp.path(), Duration::from_secs(2 * 3600)).await?;
    let Ok(text) = fs::read_to_string(tmp.path().join("video.json")) else {
        let reason = out.stderr.lines().last().unwrap_or_default().to_string();
        return fail(
            "transcription",
            format!("O Whisper não gerou a transcrição. {reason}"),
        );
    };
    import_transcript(store, channel_id, id, &text)
}
