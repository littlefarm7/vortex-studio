use crate::{history, layout, new_id, now, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[serde(rename = "16:9")]
    Landscape,
    #[serde(rename = "9:16")]
    Portrait,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Landscape => "16:9",
            Self::Portrait => "9:16",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Project {
    pub id: String,
    pub channel_id: String,
    pub number: u32,
    pub title: String,
    pub format: Format,
    pub dir_name: String,
    pub created_at: i64,
}

const COLUMNS: &str = "id, channel_id, number, title, format, dir_name, created_at";

fn from_row(r: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        number: r.get(2)?,
        title: r.get(3)?,
        format: match r.get_ref(4)?.as_str()? {
            "9:16" => Format::Portrait,
            _ => Format::Landscape,
        },
        dir_name: r.get(5)?,
        created_at: r.get(6)?,
    })
}

impl Store {
    pub fn get_project(&self, channel_id: &str, id: &str) -> Result<Project> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1 AND channel_id = ?2"),
                params![id, channel_id],
                from_row,
            )
            .optional()?
            .ok_or(StorageError::ProjectNotFound)
    }

    pub fn create_project(
        &mut self,
        channel_id: &str,
        title: &str,
        format: Format,
    ) -> Result<Project> {
        let title = title.trim();
        if title.is_empty() {
            return Err(StorageError::Invalid("Informe o título do vídeo.".into()));
        }
        let channel_dir = self.require_available(channel_id)?;

        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let next: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM projects WHERE channel_id = ?1",
            [channel_id],
            |r| r.get(0),
        )?;
        let (number, dir_name) = layout::create_project_dir(&channel_dir, next)?;
        let project = Project {
            id: new_id(),
            channel_id: channel_id.into(),
            number,
            title: title.into(),
            format,
            dir_name,
            created_at: now(),
        };
        let saved = (|| {
            tx.execute(
                &format!("INSERT INTO projects ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"),
                params![
                    project.id,
                    project.channel_id,
                    project.number,
                    project.title,
                    project.format.as_str(),
                    project.dir_name,
                    project.created_at
                ],
            )?;
            history::record(
                &tx,
                channel_id,
                Some(&project.id),
                "project_created",
                &format!("Vídeo {:03} criado: {}", project.number, project.title),
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = saved {
            // A pasta acabou de ser criada por esta chamada; nada do usuário está nela.
            let _ = std::fs::remove_dir_all(channel_dir.join("Projects").join(&project.dir_name));
            return Err(e);
        }
        Ok(project)
    }

    /// Todos os vídeos, em ordem de canal e número.
    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM projects ORDER BY channel_id, number"
        ))?;
        let rows = stmt.query_map([], from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Caminho da pasta do vídeo, já verificado no disco.
    pub fn project_dir(&self, project_id: &str) -> Result<PathBuf> {
        let project = self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
                [project_id],
                from_row,
            )
            .optional()?
            .ok_or(StorageError::ProjectNotFound)?;
        let dir = self
            .channel_dir(&project.channel_id)?
            .join("Projects")
            .join(&project.dir_name);
        if !dir.is_dir() {
            return Err(StorageError::FolderMissing(dir));
        }
        Ok(dir)
    }
}
