//! Registro das Skills. O conteúdo fica em disco e é cuidado pela Skill Factory.

use crate::{history, now, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    User,
    Agent,
    /// Veio com o aplicativo.
    App,
}

impl Author {
    pub(crate) fn parse(text: &str) -> Self {
        match text {
            "agent" => Self::Agent,
            "app" => Self::App,
            _ => Self::User,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
            Self::App => "app",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    /// Falta alguma verificação, como o teste próprio.
    Pending,
    Valid,
    Invalid,
}

impl VersionStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Valid => "valid",
            Self::Invalid => "invalid",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Skill {
    pub id: String,
    /// `None` para Skills globais.
    pub channel_id: Option<String>,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub active_version: Option<u32>,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillVersion {
    pub number: u32,
    pub author: Author,
    pub notes: String,
    pub status: VersionStatus,
    #[serde(skip)]
    pub hash: String,
    pub report: Value,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillEvent {
    pub message: String,
    pub created_at: i64,
}

const COLUMNS: &str =
    "id, channel_id, slug, name, description, active_version, enabled, created_at";

fn skill(r: &Row) -> rusqlite::Result<Skill> {
    Ok(Skill {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        slug: r.get(2)?,
        name: r.get(3)?,
        description: r.get(4)?,
        active_version: r.get(5)?,
        enabled: r.get(6)?,
        created_at: r.get(7)?,
    })
}

const VERSION_COLUMNS: &str = "number, author, notes, status, hash, report, created_at";

fn version(r: &Row) -> rusqlite::Result<SkillVersion> {
    let report: String = r.get(5)?;
    Ok(SkillVersion {
        number: r.get(0)?,
        author: match r.get_ref(1)?.as_str()? {
            "agent" => Author::Agent,
            "app" => Author::App,
            _ => Author::User,
        },
        notes: r.get(2)?,
        status: match r.get_ref(3)?.as_str()? {
            "valid" => VersionStatus::Valid,
            "invalid" => VersionStatus::Invalid,
            _ => VersionStatus::Pending,
        },
        hash: r.get(4)?,
        report: serde_json::from_str(&report).unwrap_or_default(),
        created_at: r.get(6)?,
    })
}

impl Store {
    pub fn insert_skill(&self, skill: &Skill) -> Result<()> {
        if self
            .find_skill(skill.channel_id.as_deref(), &skill.slug)?
            .is_some()
        {
            return Err(StorageError::Invalid(format!(
                "Já existe uma Skill com o identificador \"{}\" aqui.",
                skill.slug
            )));
        }
        self.conn.execute(
            &format!("INSERT INTO skills ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"),
            params![
                skill.id,
                skill.channel_id,
                skill.slug,
                skill.name,
                skill.description,
                skill.active_version,
                skill.enabled,
                skill.created_at
            ],
        )?;
        Ok(())
    }

    /// Desfaz `insert_skill` quando a primeira versão não pôde ser gravada.
    pub fn remove_skill_without_versions(&self, id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM skills WHERE id = ?1
             AND NOT EXISTS (SELECT 1 FROM skill_versions WHERE skill_id = ?1)",
            [id],
        )?;
        Ok(())
    }

    /// Só o nível pedido: globais com `None`, ou as de um canal.
    pub fn list_skills(&self, channel_id: Option<&str>) -> Result<Vec<Skill>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM skills WHERE channel_id IS ?1 ORDER BY name COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([channel_id], skill)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_skill(&self, id: &str) -> Result<Skill> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM skills WHERE id = ?1"),
                [id],
                skill,
            )
            .optional()?
            .ok_or(StorageError::SkillNotFound)
    }

    pub fn find_skill(&self, channel_id: Option<&str>, slug: &str) -> Result<Option<Skill>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM skills WHERE channel_id IS ?1 AND slug = ?2"),
                params![channel_id, slug],
                skill,
            )
            .optional()?)
    }

    pub fn insert_skill_version(&self, skill_id: &str, v: &SkillVersion) -> Result<()> {
        self.conn.execute(
            "INSERT INTO skill_versions
                 (skill_id, number, author, notes, status, hash, report, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                skill_id,
                v.number,
                v.author.as_str(),
                v.notes,
                v.status.as_str(),
                v.hash,
                v.report.to_string(),
                v.created_at
            ],
        )?;
        Ok(())
    }

    /// Da mais nova para a mais antiga.
    pub fn list_skill_versions(&self, skill_id: &str) -> Result<Vec<SkillVersion>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {VERSION_COLUMNS} FROM skill_versions WHERE skill_id = ?1 ORDER BY number DESC"
        ))?;
        let rows = stmt.query_map([skill_id], version)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_skill_version(&self, skill_id: &str, number: u32) -> Result<SkillVersion> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {VERSION_COLUMNS} FROM skill_versions
                     WHERE skill_id = ?1 AND number = ?2"
                ),
                params![skill_id, number],
                version,
            )
            .optional()?
            .ok_or(StorageError::SkillNotFound)
    }

    pub fn set_skill_report(
        &self,
        skill_id: &str,
        number: u32,
        status: VersionStatus,
        report: &Value,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE skill_versions SET status = ?3, report = ?4
             WHERE skill_id = ?1 AND number = ?2",
            params![skill_id, number, status.as_str(), report.to_string()],
        )?;
        Ok(())
    }

    /// Põe uma versão em uso. Só aceita versões validadas.
    pub fn activate_skill_version(
        &self,
        skill_id: &str,
        number: u32,
        name: &str,
        description: &str,
    ) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE skills SET active_version = ?2, name = ?3, description = ?4
             WHERE id = ?1 AND EXISTS (SELECT 1 FROM skill_versions
                 WHERE skill_id = ?1 AND number = ?2 AND status = 'valid')",
            params![skill_id, number, name, description],
        )?;
        if changed == 0 {
            return Err(StorageError::Invalid(
                "Esta versão ainda não passou na validação.".into(),
            ));
        }
        Ok(())
    }

    pub fn set_skill_enabled(&self, skill_id: &str, enabled: bool) -> Result<()> {
        self.get_skill(skill_id)?;
        self.conn.execute(
            "UPDATE skills SET enabled = ?2 WHERE id = ?1",
            params![skill_id, enabled],
        )?;
        Ok(())
    }

    /// Registra no histórico da Skill e, se ela for de um canal, no do canal.
    pub fn record_skill_event(&self, skill: &Skill, message: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO skill_events (skill_id, message, created_at) VALUES (?1, ?2, ?3)",
            params![skill.id, message, now()],
        )?;
        if let Some(channel) = &skill.channel_id {
            let message = format!("Skill {}: {message}", skill.slug);
            history::record(&self.conn, channel, None, "skill", &message)?;
        }
        Ok(())
    }

    pub fn list_skill_events(&self, skill_id: &str) -> Result<Vec<SkillEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT message, created_at FROM skill_events WHERE skill_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([skill_id], |r| {
            Ok(SkillEvent {
                message: r.get(0)?,
                created_at: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
