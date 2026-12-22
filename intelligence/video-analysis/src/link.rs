//! Obtenção do vídeo com o yt-dlp, quando o usuário o tem instalado e autoriza.

use crate::{fail, measure::execute, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) const VIDEO_EXTENSIONS: [&str; 10] = [
    "mp4", "mov", "mkv", "webm", "avi", "m4v", "mpg", "mpeg", "ts", "wmv",
];

pub(crate) struct Downloaded {
    pub video: PathBuf,
    /// Legenda, de preferência em português.
    pub subtitles: Option<PathBuf>,
}

pub(crate) async fn download(url: &str, dir: &Path) -> Result<Downloaded> {
    let args = [
        // A configuração pessoal poderia executar comandos ou mudar a pasta.
        "--ignore-config",
        "--no-playlist",
        "--no-progress",
        "--format",
        "bv*[height<=720]+ba/b[height<=720]/b",
        "--merge-output-format",
        "mp4",
        "--max-filesize",
        "2G",
        "--write-subs",
        "--write-auto-subs",
        "--sub-langs",
        "pt,pt-BR,en",
        "--sub-format",
        "vtt",
        "--output",
        "video.%(ext)s",
        "--",
        url,
    ];
    let args = args.map(String::from).to_vec();
    let out = execute("yt-dlp", args, dir, Duration::from_secs(3600)).await?;
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    files.sort();
    let extension = |p: &Path| {
        p.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    // Uma falha só na legenda também dá código de erro: o que vale é o vídeo existir.
    let video = files.iter().find(|p| {
        p.file_stem().is_some_and(|s| s == "video")
            && VIDEO_EXTENSIONS.contains(&extension(p).as_str())
    });
    let Some(video) = video.cloned() else {
        let reason = out
            .stderr
            .lines()
            .rev()
            .find(|l| l.starts_with("ERROR"))
            .unwrap_or("o site não permitiu ou o vídeo não está disponível")
            .to_string();
        return fail(
            "download",
            format!("O yt-dlp não obteve o vídeo: {reason}. Adicione o arquivo manualmente."),
        );
    };
    let vtt: Vec<&PathBuf> = files.iter().filter(|p| extension(p) == "vtt").collect();
    let subtitles = vtt
        .iter()
        .find(|p| p.to_string_lossy().contains(".pt"))
        .or(vtt.first())
        .map(|p| p.to_path_buf());
    Ok(Downloaded { video, subtitles })
}
