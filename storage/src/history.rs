use crate::{now, Result, Store};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: i64,
    pub project_id: Option<String>,
    pub kind: String,
    pub message: String,
    pub created_at: i64,
}

impl Store {
    pub fn record_event(&self, channel_id: &str, kind: &str, message: &str) -> Result<()> {
        record(&self.conn, channel_id, None, kind, message)
    }

    /// Eventos do canal, do mais recente para o mais antigo.
    pub fn list_events(&self, channel_id: &str, limit: u32) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, kind, message, created_at FROM events
             WHERE channel_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![channel_id, limit], |r| {
            Ok(Event {
                id: r.get(0)?,
                project_id: r.get(1)?,
                kind: r.get(2)?,
                message: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

pub(crate) fn record(
    conn: &Connection,
    channel_id: &str,
    project_id: Option<&str>,
    kind: &str,
    message: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO events (channel_id, project_id, kind, message, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![channel_id, project_id, kind, message, now()],
    )?;
    Ok(())
}
