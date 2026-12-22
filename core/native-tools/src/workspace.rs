//! Acesso a arquivos restrito a uma pasta: a do canal ativo.

use serde::Serialize;
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug)]
pub enum FileError {
    /// O caminho sai da pasta do canal ou aponta para um arquivo do aplicativo.
    Forbidden(String),
    NotFound(String),
    Invalid(String),
    Io(String),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Forbidden(m) | Self::NotFound(m) | Self::Invalid(m) | Self::Io(m) => {
                f.write_str(m)
            }
        }
    }
}

impl std::error::Error for FileError {}

type Result<T> = std::result::Result<T, FileError>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// Onde ficou a versão anterior, se o arquivo já existia.
    pub previous: Option<String>,
}

pub struct Workspace {
    root: PathBuf,
}

/// Arquivos mantidos pelo aplicativo, que o agente não pode alterar.
const PROTECTED: [&str; 2] = [".vortex-channel.json", "identity/identity.json"];
const VERSIONS: &str = "History/versions";
/// Versões de Skills são imutáveis: só mudam pela Skill Factory.
const PROTECTED_DIRS: [&str; 2] = ["history/versions", "skills"];

impl Workspace {
    pub fn open(root: &Path) -> Result<Self> {
        let root = root
            .canonicalize()
            .map_err(|e| FileError::Io(format!("Pasta do canal indisponível: {e}")))?;
        Ok(Self { root })
    }

    /// Resolve um caminho relativo. Recusa `..`, caminhos absolutos e atalhos
    /// (links simbólicos) que levem para fora da pasta.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf> {
        let outside = || {
            FileError::Forbidden(format!(
                "\"{relative}\" fica fora da pasta do canal. Use um caminho relativo a ela."
            ))
        };
        let mut path = self.root.clone();
        for part in Path::new(&relative.replace('\\', "/")).components() {
            match part {
                // ':' cobre "C:" e fluxos alternativos do Windows.
                Component::Normal(p) if !p.to_string_lossy().contains(':') => path.push(p),
                Component::CurDir => {}
                _ => return Err(outside()),
            }
        }
        // Confere o trecho que já existe no disco, seguindo os atalhos.
        let mut existing = path.as_path();
        while fs::symlink_metadata(existing).is_err() {
            existing = existing.parent().ok_or_else(outside)?;
        }
        let real = existing.canonicalize().map_err(|_| outside())?;
        if !real.starts_with(&self.root) {
            return Err(outside());
        }
        Ok(path)
    }

    /// Conteúdo de uma pasta, em ordem alfabética, até `limit` itens.
    /// O segundo valor diz se havia mais.
    pub fn list(&self, relative: &str, limit: usize) -> Result<(Vec<Entry>, bool)> {
        let dir = self.resolve(relative)?;
        let mut entries = Vec::new();
        for item in fs::read_dir(&dir).map_err(|e| io_error(relative, e))? {
            let item = item.map_err(|e| io_error(relative, e))?;
            let meta = item.metadata().map_err(|e| io_error(relative, e))?;
            entries.push(Entry {
                path: self.relative(&item.path()),
                is_dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
            });
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        let more = entries.len() > limit;
        entries.truncate(limit);
        Ok((entries, more))
    }

    /// Lê texto UTF-8, até `limit` bytes. O segundo valor diz se foi cortado.
    pub fn read_text(&self, relative: &str, limit: usize) -> Result<(String, bool)> {
        let path = self.resolve(relative)?;
        if path.is_dir() {
            return Err(FileError::Invalid(format!("\"{relative}\" é uma pasta.")));
        }
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| io_error(relative, e))?;
        let cut = bytes.len() > limit;
        bytes.truncate(limit);
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            // Um corte pode cair no meio de um caractere: descarta só essa sobra.
            Err(e) if cut && e.utf8_error().error_len().is_none() => {
                let valid = e.utf8_error().valid_up_to();
                let mut bytes = e.into_bytes();
                bytes.truncate(valid);
                String::from_utf8(bytes).unwrap_or_default()
            }
            Err(_) => {
                return Err(FileError::Invalid(format!(
                    "\"{relative}\" não é um arquivo de texto."
                )))
            }
        };
        Ok((text, cut))
    }

    pub fn exists(&self, relative: &str) -> Result<bool> {
        Ok(self.resolve(relative)?.exists())
    }

    /// Verifica se o caminho pode receber um arquivo, sem gravar nada.
    pub fn check_writable(&self, relative: &str) -> Result<PathBuf> {
        let path = self.resolve(relative)?;
        let key = self.relative(&path).to_lowercase();
        if path == self.root || path.is_dir() {
            return Err(FileError::Invalid(format!("\"{relative}\" é uma pasta.")));
        }
        let in_protected_dir = PROTECTED_DIRS.iter().any(|dir| {
            key.strip_prefix(dir)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        });
        if PROTECTED.contains(&key.as_str()) || in_protected_dir {
            return Err(FileError::Forbidden(format!(
                "\"{relative}\" é mantido pelo aplicativo e não pode ser alterado."
            )));
        }
        if fs::symlink_metadata(&path).is_ok_and(|m| m.is_symlink()) {
            return Err(FileError::Forbidden(format!(
                "\"{relative}\" é um atalho para outro arquivo."
            )));
        }
        Ok(path)
    }

    /// Grava um arquivo novo. Falha se ele já existir.
    pub fn create(&self, relative: &str, content: &str) -> Result<()> {
        let path = self.check_writable(relative)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| io_error(relative, e))?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| io_error(relative, e))?;
        file.write_all(content.as_bytes())
            .map_err(|e| io_error(relative, e))
    }

    /// Substitui um arquivo e guarda a versão anterior em `History/versions`.
    pub fn replace(&self, relative: &str, content: &str) -> Result<Written> {
        let path = self.check_writable(relative)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let folder = Path::new(&self.relative(&path))
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf();
        let backup = self
            .root
            .join(VERSIONS)
            .join(folder)
            .join(format!("{stamp}-{name}"));
        let step = || -> std::io::Result<()> {
            fs::create_dir_all(backup.parent().unwrap_or(&self.root))?;
            fs::copy(&path, &backup)?;
            // Grava ao lado e renomeia: uma falha no meio não perde o original.
            let tmp = path.with_file_name(format!(".{name}.{stamp}.tmp"));
            fs::write(&tmp, content)?;
            fs::rename(&tmp, &path).inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
        };
        step().map_err(|e| io_error(relative, e))?;
        Ok(Written {
            previous: Some(self.relative(&backup)),
        })
    }

    /// Mantém uma cópia gerada pelo aplicativo. Só grava se mudou, e guarda a
    /// versão anterior, que pode ter sido editada à mão.
    pub fn sync(&self, relative: &str, content: &str) -> Result<()> {
        if !self.exists(relative)? {
            return self.create(relative, content);
        }
        match self.read_text(relative, content.len() + 1) {
            Ok((current, _)) if current == content => Ok(()),
            _ => self.replace(relative, content).map(|_| ()),
        }
    }

    /// Caminho relativo, sempre com `/`.
    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }
}

fn io_error(relative: &str, e: std::io::Error) -> FileError {
    match e.kind() {
        ErrorKind::NotFound => FileError::NotFound(format!("\"{relative}\" não existe.")),
        ErrorKind::AlreadyExists => FileError::Invalid(format!("\"{relative}\" já existe.")),
        _ => FileError::Io(format!("Falha em \"{relative}\": {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("canal")).unwrap();
        fs::write(tmp.path().join("segredo.txt"), "x").unwrap();
        let ws = Workspace::open(&tmp.path().join("canal")).unwrap();
        (tmp, ws)
    }

    #[test]
    fn paths_cannot_leave_the_channel() {
        let (_tmp, ws) = setup();
        for bad in [
            "../segredo.txt",
            "a/../../segredo.txt",
            "/etc/passwd",
            "..\\segredo.txt",
            "C:\\Windows",
        ] {
            assert!(
                matches!(ws.read_text(bad, 10), Err(FileError::Forbidden(_))),
                "{bad}"
            );
            assert!(ws.create(bad, "x").is_err(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_leave_the_channel() {
        let (tmp, ws) = setup();
        let canal = tmp.path().join("canal");
        std::os::unix::fs::symlink(tmp.path(), canal.join("fora")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("nao-existe"), canal.join("solto")).unwrap();
        assert!(ws.read_text("fora/segredo.txt", 10).is_err());
        assert!(ws.create("fora/novo.txt", "x").is_err());
        assert!(ws.create("solto", "x").is_err());
        assert!(!tmp.path().join("nao-existe").exists());
    }

    #[test]
    fn replacing_keeps_the_previous_version() {
        let (tmp, ws) = setup();
        ws.create("Scripts/a.md", "um").unwrap();
        assert!(ws.create("Scripts/a.md", "dois").is_err());
        let previous = ws
            .replace("Scripts/a.md", "dois")
            .unwrap()
            .previous
            .unwrap();
        assert_eq!(ws.read_text("Scripts/a.md", 100).unwrap().0, "dois");
        assert_eq!(ws.read_text(&previous, 100).unwrap().0, "um");
        assert!(ws.replace(&previous, "x").is_err());
        assert_eq!(
            fs::read_dir(tmp.path().join("canal/Scripts"))
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn app_files_are_protected() {
        let (_tmp, ws) = setup();
        for p in [
            ".vortex-channel.json",
            "Identity/identity.json",
            "identity/IDENTITY.json",
            "Skills/x/v1/SKILL.md",
            "",
        ] {
            assert!(ws.create(p, "x").is_err(), "{p}");
        }
    }

    #[test]
    fn long_text_is_cut_between_characters() {
        let (_tmp, ws) = setup();
        ws.create("a.txt", "ação").unwrap();
        assert_eq!(ws.read_text("a.txt", 2).unwrap(), ("a".into(), true));
        fs::write(ws.root.join("b.bin"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(ws.read_text("b.bin", 100).is_err());
    }
}
