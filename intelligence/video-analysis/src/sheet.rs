//! Folhas de imagens: muitos quadros em uma só, para ver o conjunto de uma vez.
//!
//! Um pedido com uma folha é muito mais rápido do que um pedido por quadro.

use crate::{
    fail,
    measure::{execute, frame_name, probe, Measurements},
    Result,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use vortex_storage::{Store, VideoRef};

const TIMEOUT: Duration = Duration::from_secs(120);
/// Quadros na visão geral de uma referência.
const OVERVIEW: usize = 20;
/// Quadros de uma tira de movimento.
const STRIP: u32 = 8;

/// Junta imagens da esquerda para a direita, de cima para baixo.
pub async fn sheet(images: &[Vec<u8>], columns: usize) -> Result<Vec<u8>> {
    if images.is_empty() || columns == 0 {
        return fail("invalid", "Não há imagens para juntar.");
    }
    let tmp = tempfile::TempDir::new()?;
    for (i, image) in images.iter().enumerate() {
        fs::write(tmp.path().join(frame_name(i as u32 + 1)), image)?;
    }
    let columns = columns.min(images.len());
    let rows = images.len().div_ceil(columns);
    // Perto de 1.900 pontos de largura: legível, sem pesar.
    let width = (1920 / columns).min(960) / 2 * 2;
    let filter = format!("scale={width}:-2,tile={columns}x{rows}:padding=6:color=0x808080");
    let args = [
        "-hide_banner",
        "-nostdin",
        "-v",
        "error",
        "-i",
        "%03d.jpg",
        "-frames:v",
        "1",
        "-vf",
        &filter,
        "-q:v",
        "4",
        "-y",
        "folha.jpg",
    ];
    let args = args.map(String::from).to_vec();
    execute("ffmpeg", args, tmp.path(), TIMEOUT).await?;
    match fs::read(tmp.path().join("folha.jpg")) {
        Ok(bytes) => Ok(bytes),
        Err(_) => fail("invalid_video", "Não foi possível juntar as imagens."),
    }
}

/// Colunas para `count` imagens: em pé cabem mais lado a lado.
pub fn columns(count: usize, portrait: bool) -> usize {
    let most = if portrait { 6 } else { 4 };
    match count {
        0..=2 => count.max(1),
        3..=4 if !portrait => 2,
        _ => most.min(count),
    }
}

fn measured(reference: &VideoRef) -> Result<Measurements> {
    let found = reference
        .measurements
        .clone()
        .and_then(|m| serde_json::from_value(m).ok());
    match found {
        Some(m) => Ok(m),
        None => fail("not_analyzed", "Esta referência ainda não foi analisada."),
    }
}

fn video_file(store: &Store, channel_id: &str, reference: &VideoRef) -> Result<PathBuf> {
    let Some(file) = &reference.file else {
        return fail("missing_file", "A referência está sem o arquivo de vídeo.");
    };
    Ok(store
        .channel_dir(channel_id)?
        .join("References")
        .join(&reference.dir_name)
        .join(file))
}

/// Quadros do vídeo inteiro em uma folha, com a legenda de cada um, na ordem.
///
/// Um plano longo, em que a câmera ou os elementos mudam sem corte, precisa de mais
/// de um quadro: quando há poucos cortes, os quadros são tirados por tempo.
pub async fn overview(
    store: &Mutex<Store>,
    channel_id: &str,
    id: i64,
    limit: usize,
) -> Result<(Vec<u8>, Vec<String>)> {
    let limit = limit.clamp(1, OVERVIEW);
    let (m, video, shots) = {
        let store = store.lock().unwrap_or_else(|e| e.into_inner());
        let reference = store.get_video_ref(channel_id, id)?;
        let m = measured(&reference)?;
        let all: Vec<(u32, f64)> = m
            .shots
            .iter()
            .filter_map(|s| Some((s.frame?, (s.start + s.end) / 2.0)))
            .collect();
        let wanted = all.len().min(limit);
        let shots = (0..wanted)
            .map(|i| all[i * all.len() / wanted])
            .map(|(n, at)| {
                let image = crate::frame(&store, channel_id, id, n)?;
                Ok((image, format!("quadro {n}, {at:.1} s")))
            })
            .collect::<Result<Vec<_>>>()?;
        let video = video_file(&store, channel_id, &reference).ok();
        (m, video, shots)
    };
    let by_time = ((m.duration / 1.5) as usize)
        .clamp(4, limit.max(4))
        .min(limit);
    let found = match video.filter(|v| shots.len() < by_time && v.is_file()) {
        Some(video) => {
            let step = m.duration / by_time as f64;
            let times: Vec<f64> = (0..by_time).map(|i| step * (i as f64 + 0.5)).collect();
            let images = frames_at(&video, &times).await?;
            images
                .into_iter()
                .zip(times.iter().map(|t| format!("{t:.1} s")))
                .collect()
        }
        None => shots,
    };
    let (images, labels): (Vec<_>, Vec<_>) = found.into_iter().unzip();
    let columns = columns(images.len(), m.height > m.width);
    Ok((sheet(&images, columns).await?, labels))
}

/// Quadros grandes nos segundos pedidos.
pub async fn moments(
    store: &Mutex<Store>,
    channel_id: &str,
    id: i64,
    times: &[f64],
) -> Result<Vec<Vec<u8>>> {
    let video = {
        let store = store.lock().unwrap_or_else(|e| e.into_inner());
        let reference = store.get_video_ref(channel_id, id)?;
        video_file(&store, channel_id, &reference)?
    };
    frames_at(&video, times).await
}

/// Quadros de um arquivo qualquer, nos segundos pedidos.
pub async fn frames_at(video: &Path, times: &[f64]) -> Result<Vec<Vec<u8>>> {
    let last = probe(video).await?.duration - 0.05;
    let tmp = tempfile::TempDir::new()?;
    let video = std::path::absolute(video)?.display().to_string();
    let mut out = Vec::with_capacity(times.len());
    for (i, at) in times.iter().enumerate() {
        let name = frame_name(i as u32 + 1);
        let at = format!("{:.3}", at.clamp(0.0, last.max(0.0)));
        let args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &at,
            "-i",
            &video,
            "-frames:v",
            "1",
            "-vf",
            "scale='min(960,iw)':-2",
            "-q:v",
            "4",
            "-y",
            &name,
        ];
        execute(
            "ffmpeg",
            args.map(String::from).to_vec(),
            tmp.path(),
            TIMEOUT,
        )
        .await?;
        match fs::read(tmp.path().join(&name)) {
            Ok(bytes) => out.push(bytes),
            Err(_) => {
                return fail(
                    "invalid_video",
                    format!("O vídeo não tem imagem em {at} s."),
                )
            }
        }
    }
    Ok(out)
}

/// Oito instantes seguidos de um trecho: mostra animação, câmera e transição, que
/// um quadro parado não revela. Devolve também os segundos de cada um.
pub async fn motion(
    store: &Mutex<Store>,
    channel_id: &str,
    id: i64,
    start: f64,
    seconds: f64,
) -> Result<(Vec<u8>, Vec<f64>)> {
    let video = {
        let store = store.lock().unwrap_or_else(|e| e.into_inner());
        let reference = store.get_video_ref(channel_id, id)?;
        video_file(&store, channel_id, &reference)?
    };
    strip(&video, start, seconds).await
}

pub(crate) async fn strip(video: &Path, start: f64, seconds: f64) -> Result<(Vec<u8>, Vec<f64>)> {
    let info = probe(video).await?;
    let seconds = seconds.clamp(0.2, 10.0).min(info.duration);
    let start = start.clamp(0.0, (info.duration - seconds).max(0.0));
    let step = seconds / f64::from(STRIP);
    let tmp = tempfile::TempDir::new()?;
    let columns = if info.height > info.width { STRIP } else { 4 };
    let filter = format!(
        "fps={}/{seconds:.3},scale={}:-2,tile={columns}x{}:padding=6:color=0x808080",
        STRIP,
        1920 / columns / 2 * 2,
        STRIP / columns
    );
    let video = std::path::absolute(video)?.display().to_string();
    let (at, length) = (format!("{start:.3}"), format!("{seconds:.3}"));
    let args = [
        "-hide_banner",
        "-nostdin",
        "-v",
        "error",
        "-ss",
        &at,
        "-t",
        &length,
        "-i",
        &video,
        "-frames:v",
        "1",
        "-vf",
        &filter,
        "-q:v",
        "4",
        "-y",
        "tira.jpg",
    ];
    let args = args.map(String::from).to_vec();
    execute("ffmpeg", args, tmp.path(), TIMEOUT).await?;
    let Ok(bytes) = fs::read(tmp.path().join("tira.jpg")) else {
        return fail(
            "invalid_video",
            "Não foi possível ler este trecho do vídeo.",
        );
    };
    let times = (0..STRIP).map(|i| start + step * f64::from(i)).collect();
    Ok((bytes, times))
}
