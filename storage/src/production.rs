//! Plano de produção, pacote de publicação e renderizações de cada vídeo. O
//! conteúdo dos documentos é JSON definido em `vortex-production`.

use crate::{history, now, Author, Format, Result, StorageError, Store};
use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Plan,
    Package,
}

impl DocKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Package => "package",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DocVersion {
    pub number: u32,
    pub author: Author,
    pub notes: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewRender {
    pub plan_version: u32,
    pub format: Format,
    pub height: u32,
    pub file: String,
    pub seconds: f64,
    pub report: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct Render {
    pub id: i64,
    pub project_id: String,
    pub plan_version: u32,
    pub format: Format,
    pub height: u32,
    pub file: String,
    pub seconds: f64,
    pub report: Value,
    pub created_at: i64,
}

const RENDER: &str =
    "id, project_id, plan_version, format, height, file, seconds, report, created_at";

fn render(r: &Row) -> rusqlite::Result<Render> {
    let report: String = r.get(7)?;
    Ok(Render {
        id: r.get(0)?,
        project_id: r.get(1)?,
        plan_version: r.get(2)?,
        format: match r.get_ref(3)?.as_str()? {
            "9:16" => Format::Portrait,
            _ => Format::Landscape,
        },
        height: r.get(4)?,
        file: r.get(5)?,
        seconds: r.get(6)?,
        report: serde_json::from_str(&report).unwrap_or_default(),
        created_at: r.get(8)?,
    })
}

impl Store {
    /// Grava uma nova versão do documento e devolve o número dela.
    pub fn save_project_doc(
        &mut self,
        channel_id: &str,
        project_id: &str,
        kind: DocKind,
        content: &Value,
        author: Author,
        notes: &str,
    ) -> Result<u32> {
        self.get_project(channel_id, project_id)?;
        let tx = self.conn.transaction()?;
        let number: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM project_docs
             WHERE project_id = ?1 AND kind = ?2",
            params![project_id, kind.as_str()],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO project_docs
                 (project_id, kind, number, author, notes, content, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                project_id,
                kind.as_str(),
                number,
                author.as_str(),
                notes.trim(),
                content.to_string(),
                now()
            ],
        )?;
        tx.commit()?;
        Ok(number)
    }

    /// Sem `version`, devolve a atual. `None` se ainda não há documento.
    pub fn project_doc(
        &self,
        channel_id: &str,
        project_id: &str,
        kind: DocKind,
        version: Option<u32>,
    ) -> Result<Option<(u32, Value)>> {
        self.get_project(channel_id, project_id)?;
        let found: Option<(u32, String)> = self
            .conn
            .query_row(
                "SELECT number, content FROM project_docs
                 WHERE project_id = ?1 AND kind = ?2 AND number = COALESCE(?3, number)
                 ORDER BY number DESC LIMIT 1",
                params![project_id, kind.as_str(), version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        found
            .map(|(number, content)| Ok((number, serde_json::from_str(&content)?)))
            .transpose()
    }

    pub fn list_project_doc_versions(
        &self,
        channel_id: &str,
        project_id: &str,
        kind: DocKind,
    ) -> Result<Vec<DocVersion>> {
        self.get_project(channel_id, project_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT number, author, notes, created_at FROM project_docs
             WHERE project_id = ?1 AND kind = ?2 ORDER BY number DESC",
        )?;
        let rows = stmt.query_map(params![project_id, kind.as_str()], |r| {
            Ok(DocVersion {
                number: r.get(0)?,
                author: Author::parse(r.get_ref(1)?.as_str()?),
                notes: r.get(2)?,
                created_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_render(
        &mut self,
        channel_id: &str,
        project_id: &str,
        new: &NewRender,
    ) -> Result<Render> {
        let project = self.get_project(channel_id, project_id)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO renders
                 (project_id, plan_version, format, height, file, seconds, report, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                project_id,
                new.plan_version,
                new.format.as_str(),
                new.height,
                new.file,
                new.seconds,
                new.report.to_string(),
                now()
            ],
        )?;
        let id = tx.last_insert_rowid();
        let message = format!(
            "Vídeo {:03} renderizado em {}, {} linhas",
            project.number,
            new.format.as_str(),
            new.height
        );
        history::record(&tx, channel_id, Some(project_id), "render", &message)?;
        tx.commit()?;
        self.get_render(channel_id, id)
    }

    pub fn get_render(&self, channel_id: &str, id: i64) -> Result<Render> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {RENDER} FROM renders WHERE id = ?1 AND project_id IN
                         (SELECT id FROM projects WHERE channel_id = ?2)"
                ),
                params![id, channel_id],
                render,
            )
            .optional()?
            .ok_or(StorageError::ProjectNotFound)
    }

    /// Mais recentes primeiro.
    pub fn list_renders(&self, channel_id: &str, project_id: &str) -> Result<Vec<Render>> {
        self.get_project(channel_id, project_id)?;
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {RENDER} FROM renders WHERE project_id = ?1 ORDER BY id DESC"
        ))?;
        let rows = stmt.query_map([project_id], render)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
