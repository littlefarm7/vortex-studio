use crate::{Result, StorageError, Store};
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};

const STORAGE_ROOT: &str = "storage_root";

impl Store {
    /// Diretório principal escolhido pelo usuário, se houver.
    pub fn storage_root(&self) -> Result<Option<PathBuf>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [STORAGE_ROOT],
                |r| r.get(0),
            )
            .optional()?;
        Ok(value.map(PathBuf::from))
    }

    /// Vale para os próximos canais. Os existentes continuam onde estão.
    pub fn set_storage_root(&self, root: &Path) -> Result<()> {
        if !root.is_absolute() {
            return Err(StorageError::Invalid(
                "Escolha um caminho completo para o diretório principal.".into(),
            ));
        }
        std::fs::create_dir_all(root).map_err(StorageError::io(root))?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![STORAGE_ROOT, path_text(root)?],
        )?;
        Ok(())
    }
}

/// Caminhos são guardados como texto. Um caminho que não é Unicode é recusado
/// aqui, em vez de ser gravado com caracteres trocados.
pub(crate) fn path_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| {
        StorageError::Invalid("O caminho contém caracteres que o aplicativo não suporta.".into())
    })
}
