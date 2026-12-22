//! Pastas físicas dos canais e dos vídeos.
//!
//! Toda pasta de canal tem um arquivo marcador com o id do canal. É ele que
//! prova, ao relocalizar, que a pasta escolhida é mesmo a daquele canal.

use crate::{Result, StorageError};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const MARKER: &str = ".vortex-channel.json";

const CHANNEL_TREE: &[&str] = &[
    "Identity",
    "References",
    "Blueprints",
    "Skills",
    "Scripts",
    "Assets/Images",
    "Assets/Audio",
    "Assets/Fonts",
    "Assets/Graphics",
    "Projects",
    "Exports/Videos",
    "Exports/Thumbnails",
    "Exports/Metadata",
    "Renders",
    "History",
    "Logs",
];

const PROJECT_TREE: &[&str] = &[
    "source",
    "assets",
    "code",
    "audio",
    "renders",
    "thumbnail",
    "final",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderStatus {
    Available,
    Missing,
    NotWritable,
    Mismatch,
}

#[derive(Serialize, Deserialize)]
struct Marker {
    channel_id: String,
}

/// Converte um nome em nome de pasta válido em Windows, macOS e Linux.
/// "Geopolítica Oculta" vira "Geopolitica-Oculta".
pub fn folder_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = strip_accent(c);
        if c.is_alphanumeric() || c == '_' {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        // Limite em bytes: é o que os sistemas de arquivos contam.
        if out.len() >= 60 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    let upper = out.to_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit()));
    match (out.is_empty(), reserved) {
        (true, _) => "Canal".into(),
        (_, true) => format!("Canal-{out}"),
        _ => out,
    }
}

fn strip_accent(c: char) -> char {
    const FROM: &str = "áàâãäéèêëíìîïóòôõöúùûüçñÁÀÂÃÄÉÈÊËÍÌÎÏÓÒÔÕÖÚÙÛÜÇÑ";
    const TO: &str = "aaaaaeeeeiiiiooooouuuucnAAAAAEEEEIIIIOOOOOUUUUCN";
    FROM.chars()
        .position(|f| f == c)
        .and_then(|i| TO.chars().nth(i))
        .unwrap_or(c)
}

/// Cria a pasta do canal dentro de `parent`, sem nunca reutilizar uma existente.
/// Se algo falhar no meio, remove o que acabou de criar.
pub(crate) fn create_channel_dir(parent: &Path, name: &str, channel_id: &str) -> Result<PathBuf> {
    fs::create_dir_all(parent).map_err(StorageError::io(parent))?;
    let base = folder_name(name);
    let dir = create_new_dir((1..).map(|n| match n {
        1 => parent.join(&base),
        n => parent.join(format!("{base}-{n}")),
    }))?;
    let filled = ensure_channel_tree(&dir).and_then(|()| {
        write_json(
            &dir.join(MARKER),
            &Marker {
                channel_id: channel_id.into(),
            },
        )
    });
    if let Err(e) = filled {
        let _ = fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(dir)
}

/// Recria subpastas apagadas. Não altera as que já existem.
pub(crate) fn ensure_channel_tree(dir: &Path) -> Result<()> {
    create_tree(dir, CHANNEL_TREE)
}

/// Cria `Projects/Video-NNN` a partir de `first`, pulando números já usados no disco.
pub(crate) fn create_project_dir(channel_dir: &Path, first: u32) -> Result<(u32, String)> {
    let projects = channel_dir.join("Projects");
    let dir = create_new_dir((first..).map(|n| projects.join(format!("Video-{n:03}"))))?;
    if let Err(e) = create_tree(&dir, PROJECT_TREE) {
        let _ = fs::remove_dir_all(&dir);
        return Err(e);
    }
    let name = dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let number = name["Video-".len()..].parse().unwrap_or(first);
    Ok((number, name))
}

fn create_tree(dir: &Path, tree: &[&str]) -> Result<()> {
    for sub in tree {
        let path = dir.join(sub);
        fs::create_dir_all(&path).map_err(StorageError::io(&path))?;
    }
    Ok(())
}

/// `create_dir` falha se a pasta já existe, então nada é sobrescrito,
/// mesmo com duas criações simultâneas.
fn create_new_dir(candidates: impl Iterator<Item = PathBuf>) -> Result<PathBuf> {
    for path in candidates {
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(StorageError::io(path)(e)),
        }
    }
    unreachable!("a lista de candidatos é infinita")
}

pub(crate) fn inspect(dir: &Path, channel_id: &str) -> FolderStatus {
    if !dir.is_dir() {
        return FolderStatus::Missing;
    }
    let marker = fs::read(dir.join(MARKER))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Marker>(&bytes).ok());
    if marker.is_none_or(|m| m.channel_id != channel_id) {
        return FolderStatus::Mismatch;
    }
    let probe = dir.join(format!(".vortex-write-test-{}", uuid::Uuid::new_v4()));
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(probe);
            FolderStatus::Available
        }
        Err(_) => FolderStatus::NotWritable,
    }
}

/// Grava em arquivo temporário e renomeia: uma queda no meio não corrompe o anterior.
pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    };
    write().map_err(StorageError::io(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_portable() {
        assert_eq!(folder_name("Geopolítica Oculta"), "Geopolitica-Oculta");
        assert_eq!(folder_name("../../etc/passwd"), "etc-passwd");
        assert_eq!(folder_name("C:\\Windows?*"), "C-Windows");
        assert_eq!(folder_name("..."), "Canal");
        assert_eq!(folder_name("con"), "Canal-con");
        assert_eq!(folder_name("COM1"), "Canal-COM1");
        assert_eq!(folder_name("日本史"), "日本史");
        assert!(folder_name(&"歴".repeat(200)).len() <= 63);
    }

    #[test]
    fn accent_tables_match() {
        assert_eq!(strip_accent('Ñ'), 'N');
        assert_eq!(strip_accent('ñ'), 'n');
        assert_eq!(strip_accent('Á'), 'A');
    }
}
