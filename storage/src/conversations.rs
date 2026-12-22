use crate::{new_id, now, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StoredMessage {
    pub id: i64,
    pub content: Value,
    pub created_at: i64,
}

/// Toda função recebe o canal: uma conversa nunca é lida a partir de outro.
impl Store {
    pub fn create_conversation(&self, channel_id: &str, title: &str) -> Result<Conversation> {
        self.get_channel(channel_id)?;
        let ts = now();
        let conversation = Conversation {
            id: new_id(),
            title: title.into(),
            created_at: ts,
            updated_at: ts,
        };
        self.conn.execute(
            "INSERT INTO conversations (id, channel_id, title, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![conversation.id, channel_id, title, ts],
        )?;
        Ok(conversation)
    }

    /// Da mais recente para a mais antiga.
    pub fn list_conversations(&self, channel_id: &str) -> Result<Vec<Conversation>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, created_at, updated_at FROM conversations
             WHERE channel_id = ?1 ORDER BY updated_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([channel_id], |r| {
            Ok(Conversation {
                id: r.get(0)?,
                title: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn append_message(
        &mut self,
        channel_id: &str,
        conversation_id: &str,
        content: &Value,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let ts = now();
        let found = tx.execute(
            "UPDATE conversations SET updated_at = ?3 WHERE id = ?1 AND channel_id = ?2",
            params![conversation_id, channel_id, ts],
        )?;
        if found == 0 {
            return Err(StorageError::ConversationNotFound);
        }
        tx.execute(
            "INSERT INTO messages (conversation_id, content, created_at) VALUES (?1, ?2, ?3)",
            params![conversation_id, serde_json::to_string(content)?, ts],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Mensagens em ordem cronológica.
    pub fn list_messages(
        &self,
        channel_id: &str,
        conversation_id: &str,
    ) -> Result<Vec<StoredMessage>> {
        self.conn
            .query_row(
                "SELECT 1 FROM conversations WHERE id = ?1 AND channel_id = ?2",
                params![conversation_id, channel_id],
                |_| Ok(()),
            )
            .optional()?
            .ok_or(StorageError::ConversationNotFound)?;
        let mut stmt = self.conn.prepare(
            "SELECT id, content, created_at FROM messages WHERE conversation_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([conversation_id], |r| {
            Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?))
        })?;
        rows.map(|row| {
            let (id, content, created_at) = row?;
            Ok(StoredMessage {
                id,
                content: serde_json::from_str(&content)?,
                created_at,
            })
        })
        .collect()
    }
}
