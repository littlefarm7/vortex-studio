//! Servidor local de mídia, só para a janela do aplicativo.
//!
//! O WebView de alguns sistemas não toca vídeo por protocolos próprios, e um
//! vídeo é grande demais para ir como texto. O servidor atende apenas em
//! 127.0.0.1, com um endereço secreto por sessão, e só entrega materiais e
//! renderizações cadastrados.

use crate::{commands::with_store, AppState};
use std::{io::SeekFrom, path::PathBuf};
use tauri::{AppHandle, Manager, State};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use vortex_native_tools::Workspace;

pub struct MediaServer {
    base: String,
}

/// Abre o servidor em uma porta livre.
pub fn start(app: &AppHandle) -> std::io::Result<MediaServer> {
    let token = uuid::Uuid::new_v4().simple().to_string();
    let listener = tauri::async_runtime::block_on(TcpListener::bind("127.0.0.1:0"))?;
    let base = format!("http://{}/{token}", listener.local_addr()?);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let (app, token) = (app.clone(), token.clone());
            tauri::async_runtime::spawn(async move {
                // Uma falha aqui é só uma conexão fechada pelo player.
                let _ = serve(socket, &app, &token).await;
            });
        }
    });
    Ok(MediaServer { base })
}

#[tauri::command]
pub fn media_base(state: State<Option<MediaServer>>) -> Option<String> {
    state.as_ref().map(|s| s.base.clone())
}

async fn serve(mut socket: TcpStream, app: &AppHandle, token: &str) -> std::io::Result<()> {
    let mut request = Vec::new();
    let mut chunk = [0u8; 2048];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = socket.read(&mut chunk).await?;
        if n == 0 || request.len() > 16 * 1024 {
            return Ok(());
        }
        request.extend_from_slice(&chunk[..n]);
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    let mut words = request.split_whitespace();
    let method = words.next().unwrap_or_default();
    let target = words.next().unwrap_or_default();
    let path = target
        .split(['?', '#'])
        .next()
        .and_then(|t| t.strip_prefix(&format!("/{token}/")))
        .and_then(|rest| locate(app, rest));
    let found = path.filter(|p| p.is_file() && (method == "GET" || method == "HEAD"));
    let Some(path) = found else {
        return socket
            .write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
            .await;
    };
    let range = request
        .lines()
        .find(|l| l.to_lowercase().starts_with("range:"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim());
    let part = open(&path, range).await?;
    let status = match &part.range {
        Some(range) => format!("206 Partial Content\r\ncontent-range: {range}"),
        None => "200 OK".into(),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {}\r\ncontent-length: {}\r\naccept-ranges: bytes\r\n\
cache-control: no-store\r\nx-content-type-options: nosniff\r\nconnection: close\r\n\r\n",
        part.kind, part.length
    );
    socket.write_all(head.as_bytes()).await?;
    if method == "GET" {
        let mut reader = part.reader;
        tokio::io::copy(&mut reader, &mut socket).await?;
    }
    socket.shutdown().await
}

/// Trecho de um arquivo, pronto para enviar.
pub(crate) struct Part {
    /// Valor de `content-range`, se só um trecho foi pedido.
    pub range: Option<String>,
    pub length: u64,
    pub kind: &'static str,
    pub reader: tokio::io::Take<File>,
}

/// `range` é o cabeçalho do pedido, como `bytes=0-499`.
pub(crate) async fn open(path: &std::path::Path, range: Option<&str>) -> std::io::Result<Part> {
    let mut file = File::open(path).await?;
    let size = file.metadata().await?.len();
    let range = range
        .and_then(|r| r.strip_prefix("bytes="))
        .and_then(|r| parse_range(r, size));
    let (start, end) = range.unwrap_or((0, size.saturating_sub(1)));
    let length = if size == 0 { 0 } else { end - start + 1 };
    file.seek(SeekFrom::Start(start)).await?;
    Ok(Part {
        range: range.map(|_| format!("bytes {start}-{end}/{size}")),
        length,
        kind: content_type(path),
        reader: file.take(length),
    })
}

/// `asset/<canal>/<caminho>`, `render/<canal>/<id>`, `poster/<canal>/<id>` ou `thumbnail/<canal>/<vídeo>`.
pub(crate) fn locate(app: &AppHandle, rest: &str) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let mut parts = rest.splitn(3, '/');
    let (kind, channel, item) = (parts.next()?, parts.next()?, parts.next()?);
    let item = decode(item)?;
    with_store(&state, "media", |s| {
        let root = s.channel_dir(channel)?;
        let relative = match kind {
            "asset" if item.starts_with("Assets/") => item.clone(),
            "render" => {
                let render = s.get_render(channel, item.parse().unwrap_or(0))?;
                let project = s.get_project(channel, &render.project_id)?;
                format!("Projects/{}/{}", project.dir_name, render.file)
            }
            "poster" => {
                let render = s.get_render(channel, item.parse().unwrap_or(0))?;
                let project = s.get_project(channel, &render.project_id)?;
                let image = render.file.replace(".mp4", ".jpg");
                format!("Projects/{}/{image}", project.dir_name)
            }
            "thumbnail" => {
                let project = s.get_project(channel, &item)?;
                format!("Projects/{}/final/thumbnail.png", project.dir_name)
            }
            _ => return Ok(None),
        };
        // Recusa caminhos e atalhos que saiam da pasta do canal.
        Ok(Workspace::open(&root)
            .and_then(|w| w.resolve(&relative))
            .ok()
            .filter(|p| p.is_file()))
    })
    .ok()
    .flatten()
}

fn decode(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// `0-499`, `500-` ou `-500`. Só o primeiro intervalo é atendido.
fn parse_range(text: &str, size: u64) -> Option<(u64, u64)> {
    let last = size.checked_sub(1)?;
    let (a, b) = text.split(',').next()?.trim().split_once('-')?;
    let (start, end) = match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) => (a, b.min(last)),
        (Ok(a), Err(_)) => (a, last),
        (Err(_), Ok(b)) => (size.saturating_sub(b), last),
        _ => return None,
    };
    (start <= end).then_some((start, end))
}

fn content_type(path: &std::path::Path) -> &'static str {
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    match ext.to_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_follow_the_standard() {
        assert_eq!(parse_range("0-499", 1000), Some((0, 499)));
        assert_eq!(parse_range("500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("-200", 1000), Some((800, 999)));
        assert_eq!(parse_range("0-9999", 1000), Some((0, 999)));
        for bad in ["1000-", "9-1", "a-b", ""] {
            assert_eq!(parse_range(bad, 1000), None, "{bad}");
        }
        assert_eq!(parse_range("0-", 0), None);
    }

    #[test]
    fn addresses_are_decoded() {
        assert_eq!(
            decode("Assets/a%C3%A7%C3%A3o.png").unwrap(),
            "Assets/ação.png"
        );
        assert_eq!(decode("%zz"), None);
        assert_eq!(decode("%4"), None);
    }
}
