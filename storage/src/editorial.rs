//! Fontes, pautas e roteiros. Toda função recebe o canal e nunca devolve dados de outro.
//! O formato do roteiro é definido em `vortex-editorial`; aqui ele é só JSON.

use crate::{history, now, Author, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Só apareceu em uma busca: ninguém leu a página.
    #[default]
    Result,
    /// O aplicativo leu a página e guardou o texto.
    Page,
}

#[derive(Debug, Clone, Default)]
pub struct NewSource {
    pub url: String,
    pub title: String,
    pub publisher: String,
    /// Data informada pela página ou pela busca, como veio.
    pub date: String,
    pub kind: SourceKind,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub publisher: String,
    pub date: String,
    pub kind: SourceKind,
    pub accessed_at: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TopicStatus {
    #[default]
    Idea,
    Approved,
    Discarded,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopicInput {
    pub title: String,
    /// O recorte: o que diferencia este vídeo de outros sobre o tema.
    pub angle: String,
    pub summary: String,
    pub status: TopicStatus,
    /// 1 é a mais alta.
    pub priority: u8,
    pub sources: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Topic {
    pub id: i64,
    #[serde(flatten)]
    pub input: TopicInput,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Script {
    pub id: i64,
    pub topic_id: Option<i64>,
    pub project_id: Option<String>,
    pub title: String,
    /// Pasta em `Scripts/` com a cópia legível.
    pub dir_name: String,
    /// Versão mais recente, que é a atual.
    pub version: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScriptVersion {
    pub number: u32,
    pub author: Author,
    pub notes: String,
    pub created_at: i64,
}

const SOURCE: &str = "id, url, title, publisher, date, kind, accessed_at";

fn source(r: &Row) -> rusqlite::Result<Source> {
    Ok(Source {
        id: r.get(0)?,
        url: r.get(1)?,
        title: r.get(2)?,
        publisher: r.get(3)?,
        date: r.get(4)?,
        kind: match r.get_ref(5)?.as_str()? {
            "page" => SourceKind::Page,
            _ => SourceKind::Result,
        },
        accessed_at: r.get(6)?,
    })
}

const TOPIC: &str = "id, title, angle, summary, status, priority, sources, created_at, updated_at";

fn topic(r: &Row) -> rusqlite::Result<Topic> {
    let sources: String = r.get(6)?;
    Ok(Topic {
        id: r.get(0)?,
        input: TopicInput {
            title: r.get(1)?,
            angle: r.get(2)?,
            summary: r.get(3)?,
            status: match r.get_ref(4)?.as_str()? {
                "approved" => TopicStatus::Approved,
                "discarded" => TopicStatus::Discarded,
                _ => TopicStatus::Idea,
            },
            priority: r.get(5)?,
            sources: serde_json::from_str(&sources).unwrap_or_default(),
        },
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

const SCRIPT: &str = "id, topic_id, project_id, title, dir_name, \
    (SELECT MAX(number) FROM script_versions WHERE script_id = scripts.id), created_at, updated_at";

fn script(r: &Row) -> rusqlite::Result<Script> {
    Ok(Script {
        id: r.get(0)?,
        topic_id: r.get(1)?,
        project_id: r.get(2)?,
        title: r.get(3)?,
        dir_name: r.get(4)?,
        version: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

impl Store {
    /// Cria ou atualiza pela URL. Uma página já lida não volta a ser só resultado.
    pub fn save_source(&self, channel_id: &str, new: &NewSource) -> Result<Source> {
        self.get_channel(channel_id)?;
        let kind = match new.kind {
            SourceKind::Page => "page",
            SourceKind::Result => "result",
        };
        self.conn.execute(
            "INSERT INTO sources
                 (channel_id, url, title, publisher, date, kind, content, accessed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (channel_id, url) DO UPDATE SET
                 title = excluded.title, publisher = excluded.publisher, date = excluded.date,
                 kind = excluded.kind, content = excluded.content,
                 accessed_at = excluded.accessed_at
             WHERE excluded.kind = 'page' OR sources.kind = 'result'",
            params![
                channel_id,
                new.url,
                new.title,
                new.publisher,
                new.date,
                kind,
                new.content,
                now()
            ],
        )?;
        self.find_source(channel_id, &new.url)?
            .ok_or(StorageError::SourceNotFound)
    }

    pub fn find_source(&self, channel_id: &str, url: &str) -> Result<Option<Source>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {SOURCE} FROM sources WHERE channel_id = ?1 AND url = ?2"),
                params![channel_id, url],
                source,
            )
            .optional()?)
    }

    /// Mais recentes primeiro.
    pub fn list_sources(&self, channel_id: &str) -> Result<Vec<Source>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {SOURCE} FROM sources WHERE channel_id = ?1 ORDER BY accessed_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([channel_id], source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn source_content(&self, channel_id: &str, id: i64) -> Result<String> {
        self.conn
            .query_row(
                "SELECT content FROM sources WHERE channel_id = ?1 AND id = ?2",
                params![channel_id, id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StorageError::SourceNotFound)
    }

    pub fn save_topic(
        &self,
        channel_id: &str,
        id: Option<i64>,
        input: &TopicInput,
    ) -> Result<Topic> {
        self.get_channel(channel_id)?;
        let title = input.title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(StorageError::Invalid(
                "O título da pauta deve ter de 1 a 200 caracteres.".into(),
            ));
        }
        if !(1..=3).contains(&input.priority) {
            return Err(StorageError::Invalid(
                "A prioridade vai de 1 (alta) a 3 (baixa).".into(),
            ));
        }
        for source in &input.sources {
            self.source_content(channel_id, *source)?;
        }
        let status = match input.status {
            TopicStatus::Idea => "idea",
            TopicStatus::Approved => "approved",
            TopicStatus::Discarded => "discarded",
        };
        let sources = serde_json::to_string(&input.sources)?;
        let ts = now();
        let id = match id {
            Some(id) => {
                let found = self.conn.execute(
                    "UPDATE topics SET title = ?3, angle = ?4, summary = ?5, status = ?6,
                         priority = ?7, sources = ?8, updated_at = ?9
                     WHERE id = ?1 AND channel_id = ?2",
                    params![
                        id,
                        channel_id,
                        title,
                        input.angle.trim(),
                        input.summary.trim(),
                        status,
                        input.priority,
                        sources,
                        ts
                    ],
                )?;
                if found == 0 {
                    return Err(StorageError::TopicNotFound);
                }
                id
            }
            None => {
                self.conn.execute(
                    "INSERT INTO topics (channel_id, title, angle, summary, status, priority,
                         sources, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                    params![
                        channel_id,
                        title,
                        input.angle.trim(),
                        input.summary.trim(),
                        status,
                        input.priority,
                        sources,
                        ts
                    ],
                )?;
                let id = self.conn.last_insert_rowid();
                self.record_event(channel_id, "topic", &format!("Pauta criada: {title}"))?;
                id
            }
        };
        self.get_topic(channel_id, id)
    }

    pub fn get_topic(&self, channel_id: &str, id: i64) -> Result<Topic> {
        self.conn
            .query_row(
                &format!("SELECT {TOPIC} FROM topics WHERE channel_id = ?1 AND id = ?2"),
                params![channel_id, id],
                topic,
            )
            .optional()?
            .ok_or(StorageError::TopicNotFound)
    }

    /// Por prioridade e depois pelas mais recentes.
    pub fn list_topics(&self, channel_id: &str) -> Result<Vec<Topic>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TOPIC} FROM topics WHERE channel_id = ?1 ORDER BY priority, id DESC"
        ))?;
        let rows = stmt.query_map([channel_id], topic)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Cria o roteiro (sem `id`) ou uma nova versão dele.
    #[allow(clippy::too_many_arguments)]
    pub fn save_script(
        &mut self,
        channel_id: &str,
        id: Option<i64>,
        topic_id: Option<i64>,
        title: &str,
        content: &Value,
        author: Author,
        notes: &str,
    ) -> Result<Script> {
        self.get_channel(channel_id)?;
        if let Some(topic) = topic_id {
            self.get_topic(channel_id, topic)?;
        }
        let ts = now();
        let tx = self.conn.transaction()?;
        let id = match id {
            Some(id) => {
                let found = tx.execute(
                    "UPDATE scripts SET title = ?3, topic_id = ?4, updated_at = ?5
                     WHERE id = ?1 AND channel_id = ?2",
                    params![id, channel_id, title, topic_id, ts],
                )?;
                if found == 0 {
                    return Err(StorageError::ScriptNotFound);
                }
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO scripts (channel_id, topic_id, title, dir_name, created_at, updated_at)
                     VALUES (?1, ?2, ?3, '', ?4, ?4)",
                    params![channel_id, topic_id, title, ts],
                )?;
                let id = tx.last_insert_rowid();
                // O número evita que dois roteiros de mesmo título dividam a pasta.
                let dir = format!("{id:03}-{}", crate::folder_name(title));
                tx.execute(
                    "UPDATE scripts SET dir_name = ?2 WHERE id = ?1",
                    params![id, dir],
                )?;
                id
            }
        };
        let number: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM script_versions WHERE script_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO script_versions (script_id, number, author, notes, content, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                number,
                author.as_str(),
                notes.trim(),
                content.to_string(),
                ts
            ],
        )?;
        history::record(
            &tx,
            channel_id,
            None,
            "script",
            &format!("Roteiro {title}: versão {number}"),
        )?;
        tx.commit()?;
        self.get_script(channel_id, id)
    }

    pub fn get_script(&self, channel_id: &str, id: i64) -> Result<Script> {
        self.conn
            .query_row(
                &format!("SELECT {SCRIPT} FROM scripts WHERE channel_id = ?1 AND id = ?2"),
                params![channel_id, id],
                script,
            )
            .optional()?
            .ok_or(StorageError::ScriptNotFound)
    }

    pub fn list_scripts(&self, channel_id: &str) -> Result<Vec<Script>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {SCRIPT} FROM scripts WHERE channel_id = ?1 ORDER BY updated_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([channel_id], script)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn script_content(&self, channel_id: &str, id: i64, version: u32) -> Result<Value> {
        self.get_script(channel_id, id)?;
        let content: String = self
            .conn
            .query_row(
                "SELECT content FROM script_versions WHERE script_id = ?1 AND number = ?2",
                params![id, version],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StorageError::ScriptNotFound)?;
        Ok(serde_json::from_str(&content)?)
    }

    pub fn list_script_versions(&self, channel_id: &str, id: i64) -> Result<Vec<ScriptVersion>> {
        self.get_script(channel_id, id)?;
        let mut stmt = self.conn.prepare(
            "SELECT number, author, notes, created_at FROM script_versions
             WHERE script_id = ?1 ORDER BY number DESC",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok(ScriptVersion {
                number: r.get(0)?,
                author: match r.get_ref(1)?.as_str()? {
                    "agent" => Author::Agent,
                    _ => Author::User,
                },
                notes: r.get(2)?,
                created_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Roteiro ligado a um vídeo.
    pub fn project_script(&self, channel_id: &str, project_id: &str) -> Result<Option<Script>> {
        Ok(self
            .conn
            .query_row(
                &format!(
                    "SELECT {SCRIPT} FROM scripts WHERE channel_id = ?1 AND project_id = ?2
                     ORDER BY id DESC LIMIT 1"
                ),
                params![channel_id, project_id],
                script,
            )
            .optional()?)
    }

    /// Liga o roteiro a um vídeo do mesmo canal.
    pub fn link_script(&self, channel_id: &str, id: i64, project_id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE scripts SET project_id = ?3 WHERE id = ?1 AND channel_id = ?2
             AND EXISTS (SELECT 1 FROM projects WHERE id = ?3 AND channel_id = ?2)",
            params![id, channel_id, project_id],
        )?;
        if changed == 0 {
            return Err(StorageError::ScriptNotFound);
        }
        Ok(())
    }
}
