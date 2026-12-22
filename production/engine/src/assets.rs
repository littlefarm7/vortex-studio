//! Materiais do canal, em `Assets/`.

use crate::{fail, Result};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use vortex_storage::folder_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Image,
    Audio,
    Video,
    Font,
}

#[derive(Debug, Clone, Serialize)]
pub struct Asset {
    /// Relativo à pasta do canal, com `/`.
    pub path: String,
    pub kind: AssetKind,
    pub size: u64,
}

pub(crate) fn kind_of(path: &str) -> Option<AssetKind> {
    let ext = path.rsplit_once('.')?.1.to_lowercase();
    Some(match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => AssetKind::Image,
        "wav" | "mp3" | "m4a" | "aac" | "ogg" | "flac" | "opus" => AssetKind::Audio,
        "mp4" | "mov" | "webm" | "mkv" | "m4v" => AssetKind::Video,
        "ttf" | "otf" | "woff" | "woff2" => AssetKind::Font,
        _ => return None,
    })
}

/// Arquivos conhecidos em `Assets/`, em ordem alfabética.
pub fn list(channel_dir: &Path) -> Result<Vec<Asset>> {
    let mut found = Vec::new();
    let mut pending = vec![channel_dir.join("Assets")];
    while let Some(dir) = pending.pop() {
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                let path = entry
                    .path()
                    .strip_prefix(channel_dir)
                    .unwrap_or(&entry.path())
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                if let Some(kind) = kind_of(&path) {
                    found.push(Asset {
                        path,
                        kind,
                        size: entry.metadata()?.len(),
                    });
                }
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

/// Copia arquivos para a pasta do tipo deles, sem sobrescrever nada.
pub fn import(channel_dir: &Path, files: &[PathBuf]) -> Result<Vec<String>> {
    let mut added = Vec::new();
    for file in files {
        let name = file.to_string_lossy();
        let Some(kind) = kind_of(&name) else {
            return fail(
                "unsupported",
                format!("Tipo de arquivo não aceito: {}.", file.display()),
            );
        };
        let folder = match kind {
            AssetKind::Image => "Assets/Images",
            AssetKind::Audio => "Assets/Audio",
            AssetKind::Font => "Assets/Fonts",
            AssetKind::Video => "Assets/Graphics",
        };
        let stem = folder_name(&file.file_stem().unwrap_or_default().to_string_lossy());
        let ext = file
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        fs::create_dir_all(channel_dir.join(folder))?;
        added.push(copy_unique(file, channel_dir, folder, &stem, &ext)?);
    }
    Ok(added)
}

/// Copia para `folder/stem.ext`, com um número se o nome já existir.
pub(crate) fn copy_unique(
    from: &Path,
    root: &Path,
    folder: &str,
    stem: &str,
    ext: &str,
) -> Result<String> {
    for n in 1.. {
        let name = match n {
            1 => format!("{folder}/{stem}.{ext}"),
            n => format!("{folder}/{stem}-{n}.{ext}"),
        };
        // `create_new` reserva o nome: duas cópias ao mesmo tempo não colidem.
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join(&name))
        {
            Ok(_) => {
                fs::copy(from, root.join(&name)).inspect_err(|_| {
                    let _ = fs::remove_file(root.join(&name));
                })?;
                return Ok(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}
