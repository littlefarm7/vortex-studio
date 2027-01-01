//! Referências em vídeo e Blueprints. Medições, transcrição e Blueprint são JSON
//! com o formato definido em `vortex-video-analysis`.

use crate::{folder_name, history, now, Author, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct VideoRef {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub url: String,
    /// Pasta em `References/`.
    pub dir_name: String,
    pub file: Option<String>,
    pub measurements: Option<Value>,
    pub transcript: Option<Value>,
    /// Um modelo com visão já descreveu quadros deste vídeo.
    pub frames_viewed: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Blueprint {
    pub id: i64,
    pub title: String,
    /// Pasta em `Blueprints/`.
    pub dir_name: String,
    pub is_mold: bool,
    pub skill_id: Option<String>,
    pub version: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlueprintVersion {
    pub number: u32,
    pub author: Author,
    pub notes: String,
    pub created_at: i64,
}

const REF: &str = "id, title, author, url, dir_name, file, measurements, transcript, \
                   frames_viewed, created_at";

fn video_ref(r: &Row) -> rusqlite::Result<VideoRef> {
    let json = |text: Option<String>| text.and_then(|t| serde_json::from_str(&t).ok());
    Ok(VideoRef {
        id: r.get(0)?,
        title: r.get(1)?,
        author: r.get(2)?,
        url: r.get(3)?,
        dir_name: r.get(4)?,
        file: r.get(5)?,
        measurements: json(r.get(6)?),
        transcript: json(r.get(7)?),
        frames_viewed: r.get(8)?,
        created_at: r.get(9)?,
    })
}

/// Ritmo comum de narração, em palavras por minuto. Acima disto, a fala é acelerada.
pub const COMMON_PACE: f64 = 175.0;

const BLUEPRINT: &str = "id, title, dir_name, is_mold, skill_id, \
    (SELECT MAX(number) FROM blueprint_versions WHERE blueprint_id = blueprints.id), \
    created_at, updated_at";

fn blueprint(r: &Row) -> rusqlite::Result<Blueprint> {
    Ok(Blueprint {
        id: r.get(0)?,
        title: r.get(1)?,
        dir_name: r.get(2)?,
        is_mold: r.get(3)?,
        skill_id: r.get(4)?,
        version: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

impl Store {
    pub fn add_video_ref(
        &mut self,
        channel_id: &str,
        title: &str,
        author: &str,
        url: &str,
    ) -> Result<VideoRef> {
        self.get_channel(channel_id)?;
        let title: String = title.trim().chars().take(200).collect();
        if title.is_empty() {
            return Err(StorageError::Invalid(
                "Informe o título da referência.".into(),
            ));
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO video_refs (channel_id, title, author, url, dir_name, created_at)
             VALUES (?1, ?2, ?3, ?4, '', ?5)",
            params![channel_id, title, author, url, now()],
        )?;
        let id = tx.last_insert_rowid();
        let dir = format!("{id:03}-{}", folder_name(&title));
        tx.execute(
            "UPDATE video_refs SET dir_name = ?2 WHERE id = ?1",
            params![id, dir],
        )?;
        let message = format!("Referência adicionada: {title}");
        history::record(&tx, channel_id, None, "reference", &message)?;
        tx.commit()?;
        self.get_video_ref(channel_id, id)
    }

    pub fn get_video_ref(&self, channel_id: &str, id: i64) -> Result<VideoRef> {
        self.conn
            .query_row(
                &format!("SELECT {REF} FROM video_refs WHERE channel_id = ?1 AND id = ?2"),
                params![channel_id, id],
                video_ref,
            )
            .optional()?
            .ok_or(StorageError::VideoRefNotFound)
    }

    pub fn list_video_refs(&self, channel_id: &str) -> Result<Vec<VideoRef>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {REF} FROM video_refs WHERE channel_id = ?1 ORDER BY id DESC"
        ))?;
        let rows = stmt.query_map([channel_id], video_ref)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Um arquivo novo invalida o que foi medido no anterior.
    pub fn set_video_file(&self, channel_id: &str, id: i64, file: &str) -> Result<()> {
        self.update_ref(
            channel_id,
            id,
            "file = ?3, measurements = NULL, frames_viewed = 0",
            Some(file),
        )
    }

    pub fn set_measurements(&self, channel_id: &str, id: i64, value: &Value) -> Result<()> {
        let json = value.to_string();
        self.update_ref(channel_id, id, "measurements = ?3", Some(&json))
    }

    pub fn set_transcript(&self, channel_id: &str, id: i64, value: &Value) -> Result<()> {
        let json = value.to_string();
        self.update_ref(channel_id, id, "transcript = ?3", Some(&json))
    }

    pub fn mark_frames_viewed(&self, channel_id: &str, id: i64) -> Result<()> {
        self.update_ref(channel_id, id, "frames_viewed = (?3 IS NULL)", None)
    }

    /// `change` é sempre texto fixo deste arquivo, nunca dado externo.
    fn update_ref(
        &self,
        channel_id: &str,
        id: i64,
        change: &str,
        value: Option<&str>,
    ) -> Result<()> {
        let found = self.conn.execute(
            &format!("UPDATE video_refs SET {change} WHERE channel_id = ?1 AND id = ?2"),
            params![channel_id, id, value],
        )?;
        if found == 0 {
            return Err(StorageError::VideoRefNotFound);
        }
        Ok(())
    }

    /// Cria o Blueprint (sem `id`) ou uma nova versão dele.
    pub fn save_blueprint(
        &mut self,
        channel_id: &str,
        id: Option<i64>,
        title: &str,
        content: &Value,
        author: Author,
        notes: &str,
    ) -> Result<Blueprint> {
        self.get_channel(channel_id)?;
        let ts = now();
        let tx = self.conn.transaction()?;
        let id = match id {
            Some(id) => {
                let found = tx.execute(
                    "UPDATE blueprints SET title = ?3, updated_at = ?4
                     WHERE id = ?1 AND channel_id = ?2",
                    params![id, channel_id, title, ts],
                )?;
                if found == 0 {
                    return Err(StorageError::BlueprintNotFound);
                }
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO blueprints (channel_id, title, dir_name, created_at, updated_at)
                     VALUES (?1, ?2, '', ?3, ?3)",
                    params![channel_id, title, ts],
                )?;
                let id = tx.last_insert_rowid();
                let dir = format!("{id:03}-{}", folder_name(title));
                tx.execute(
                    "UPDATE blueprints SET dir_name = ?2 WHERE id = ?1",
                    params![id, dir],
                )?;
                id
            }
        };
        let number: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM blueprint_versions WHERE blueprint_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO blueprint_versions
                 (blueprint_id, number, author, notes, content, created_at)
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
        let message = format!("Blueprint {title}: versão {number}");
        history::record(&tx, channel_id, None, "blueprint", &message)?;
        tx.commit()?;
        self.get_blueprint(channel_id, id)
    }

    pub fn get_blueprint(&self, channel_id: &str, id: i64) -> Result<Blueprint> {
        self.conn
            .query_row(
                &format!("SELECT {BLUEPRINT} FROM blueprints WHERE channel_id = ?1 AND id = ?2"),
                params![channel_id, id],
                blueprint,
            )
            .optional()?
            .ok_or(StorageError::BlueprintNotFound)
    }

    /// O molde do canal vem primeiro.
    pub fn list_blueprints(&self, channel_id: &str) -> Result<Vec<Blueprint>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {BLUEPRINT} FROM blueprints WHERE channel_id = ?1 AND archived_at IS NULL
             ORDER BY is_mold DESC, updated_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([channel_id], blueprint)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ritmo da fala nas referências do molde, em palavras por minuto, se for acelerado.
    pub fn mold_pace(&self, channel_id: &str) -> Result<Option<f64>> {
        let Some(mold) = self
            .list_blueprints(channel_id)?
            .into_iter()
            .find(|b| b.is_mold)
        else {
            return Ok(None);
        };
        let doc = self.blueprint_content(channel_id, mold.id, mold.version)?;
        Ok(doc["measured"]["words_per_minute"]
            .as_f64()
            .filter(|pace| *pace > COMMON_PACE))
    }

    pub fn blueprint_content(&self, channel_id: &str, id: i64, version: u32) -> Result<Value> {
        self.get_blueprint(channel_id, id)?;
        let content: String = self
            .conn
            .query_row(
                "SELECT content FROM blueprint_versions WHERE blueprint_id = ?1 AND number = ?2",
                params![id, version],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StorageError::BlueprintNotFound)?;
        Ok(serde_json::from_str(&content)?)
    }

    pub fn list_blueprint_versions(
        &self,
        channel_id: &str,
        id: i64,
    ) -> Result<Vec<BlueprintVersion>> {
        self.get_blueprint(channel_id, id)?;
        let mut stmt = self.conn.prepare(
            "SELECT number, author, notes, created_at FROM blueprint_versions
             WHERE blueprint_id = ?1 ORDER BY number DESC",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok(BlueprintVersion {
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

    /// Define o molde do canal. Só um Blueprint por canal ocupa esse lugar.
    pub fn set_mold(&self, channel_id: &str, id: i64) -> Result<()> {
        let blueprint = self.get_blueprint(channel_id, id)?;
        self.conn.execute(
            "UPDATE blueprints SET is_mold = (id = ?2) WHERE channel_id = ?1",
            params![channel_id, id],
        )?;
        let message = format!("Molde do canal: {}", blueprint.title);
        self.record_event(channel_id, "blueprint", &message)
    }

    /// Skill de produção gerada a partir do Blueprint.
    pub fn set_blueprint_skill(&self, channel_id: &str, id: i64, skill_id: &str) -> Result<()> {
        self.get_blueprint(channel_id, id)?;
        self.conn.execute(
            "UPDATE blueprints SET skill_id = ?2 WHERE id = ?1",
            params![id, skill_id],
        )?;
        Ok(())
    }
}
