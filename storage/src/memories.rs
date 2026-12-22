use crate::{now, Result, StorageError, Store};
use rusqlite::params;
use serde::Serialize;

/// Fato que o agente guardou sobre um canal e que vale para as próximas conversas.
#[derive(Debug, Clone, Serialize)]
pub struct Memory {
    pub id: i64,
    pub content: String,
    pub created_at: i64,
}

const MAX_MEMORIES: i64 = 100;
const MAX_CHARS: usize = 500;

impl Store {
    pub fn add_memory(&self, channel_id: &str, content: &str) -> Result<Memory> {
        let content = content.trim();
        if content.is_empty() || content.chars().count() > MAX_CHARS {
            return Err(StorageError::Invalid(format!(
                "Uma memória deve ter de 1 a {MAX_CHARS} caracteres."
            )));
        }
        self.get_channel(channel_id)?;
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM memories WHERE channel_id = ?1",
            [channel_id],
            |r| r.get(0),
        )?;
        if count >= MAX_MEMORIES {
            return Err(StorageError::Invalid(format!(
                "O canal já tem {MAX_MEMORIES} memórias. Exclua alguma antes de criar outra."
            )));
        }
        let created_at = now();
        self.conn.execute(
            "INSERT INTO memories (channel_id, content, created_at) VALUES (?1, ?2, ?3)",
            params![channel_id, content, created_at],
        )?;
        Ok(Memory {
            id: self.conn.last_insert_rowid(),
            content: content.into(),
            created_at,
        })
    }

    pub fn list_memories(&self, channel_id: &str) -> Result<Vec<Memory>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, content, created_at FROM memories WHERE channel_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([channel_id], |r| {
            Ok(Memory {
                id: r.get(0)?,
                content: r.get(1)?,
                created_at: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_memory(&self, channel_id: &str, id: i64) -> Result<()> {
        let found = self.conn.execute(
            "DELETE FROM memories WHERE id = ?1 AND channel_id = ?2",
            params![id, channel_id],
        )?;
        if found == 0 {
            return Err(StorageError::Invalid(
                "Esta memória não existe neste canal.".into(),
            ));
        }
        Ok(())
    }
}
