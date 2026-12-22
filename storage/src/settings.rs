use crate::{Result, StorageError, Store};
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};

const STORAGE_ROOT: &str = "storage_root";

impl Store {
    /// Diretório principal escolhido pelo usuário, se houver.
    pub fn storage_root(&self) -> Result<Option<PathBuf>> {
        Ok(self.setting(STORAGE_ROOT)?.map(PathBuf::from))
    }

    /// Preferência simples do aplicativo. Nunca use para chaves de API:
    /// elas ficam no cofre do sistema.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// `None` remove a preferência.
    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?,
            None => self
                .conn
                .execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    /// Vale para os próximos canais. Os existentes continuam onde estão.
    pub fn set_storage_root(&self, root: &Path) -> Result<()> {
        if !root.is_absolute() {
            return Err(StorageError::Invalid(
                "Escolha um caminho completo para o diretório principal.".into(),
            ));
        }
        std::fs::create_dir_all(root).map_err(StorageError::io(root))?;
        self.set_setting(STORAGE_ROOT, Some(path_text(root)?))
    }
}

/// Caminhos são guardados como texto. Um caminho que não é Unicode é recusado
/// aqui, em vez de ser gravado com caracteres trocados.
pub(crate) fn path_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| {
        StorageError::Invalid("O caminho contém caracteres que o aplicativo não suporta.".into())
    })
}
