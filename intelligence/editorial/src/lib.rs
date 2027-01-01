//! Roteiros estruturados em cenas.
//!
//! O roteiro fica no banco, com versões. A cada gravação, uma cópia legível
//! (`script.md`) e outra para a produção (`storyboard.json`) vão para
//! `Scripts/` e, se houver, para a pasta do vídeo ligado a ele.

mod boards;
mod check;
mod export;

pub use boards::render_for as render_storyboard;
pub use check::{check, Issue, Severity};
pub use export::{markdown, storyboard};

use serde::{Deserialize, Serialize};
use vortex_native_tools::FileError;
use vortex_storage::{Author, Format, Project, Script, StorageError, Store};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScriptDoc {
    pub title: String,
    pub format: Format,
    /// Duração pretendida do vídeo.
    pub target_seconds: u32,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Hook,
    Intro,
    #[default]
    Development,
    Climax,
    Ending,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    /// Posição, a partir de 1. Refeita ao gravar.
    pub number: u32,
    pub section: Section,
    pub narration: String,
    pub on_screen_text: String,
    /// O que aparece na tela.
    pub visual: String,
    /// Câmera, ritmo, transição e animação.
    pub direction: String,
    pub duration_seconds: f64,
    pub sound_effects: Vec<String>,
    pub music: String,
    /// Imagens, mapas e arquivos de que a cena precisa.
    pub assets: Vec<String>,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimStatus {
    /// Exige ao menos uma fonte cuja página foi lida.
    Confirmed,
    Uncertain,
}

/// Uma afirmação factual da cena e as fontes que a sustentam.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub text: String,
    pub status: ClaimStatus,
    #[serde(default)]
    pub sources: Vec<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum EditorialError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("{0}")]
    File(#[from] FileError),
    #[error("{}", .0.iter().map(Issue::to_string).collect::<Vec<_>>().join("\n"))]
    Problems(Vec<Issue>),
    #[error("{0}")]
    Invalid(String),
}

impl EditorialError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(e) => e.code(),
            Self::File(_) => "io",
            Self::Problems(_) => "script_problems",
            Self::Invalid(_) => "invalid",
        }
    }
}

pub type Result<T> = std::result::Result<T, EditorialError>;

#[derive(Debug, Clone, Serialize)]
pub struct SavedScript {
    pub script: Script,
    /// Avisos: não impedem gravar.
    pub issues: Vec<Issue>,
}

/// Grava uma nova versão, se o roteiro não tiver erros.
pub fn save(
    store: &mut Store,
    channel_id: &str,
    id: Option<i64>,
    topic_id: Option<i64>,
    mut doc: ScriptDoc,
    author: Author,
    notes: &str,
) -> Result<SavedScript> {
    doc.title = doc.title.trim().into();
    for (i, scene) in doc.scenes.iter_mut().enumerate() {
        scene.number = i as u32 + 1;
    }
    let mut issues = check(
        &doc,
        &store.list_sources(channel_id)?,
        store.mold_pace(channel_id)?,
    );
    if issues.iter().any(|i| i.severity == Severity::Error) {
        issues.retain(|i| i.severity == Severity::Error);
        return Err(EditorialError::Problems(issues));
    }
    if let Some(id) = id {
        if load(store, channel_id, id)? == doc
            && store.get_script(channel_id, id)?.topic_id == topic_id
        {
            return Err(EditorialError::Invalid(
                "Nada mudou em relação à versão atual.".into(),
            ));
        }
    }
    let content = serde_json::to_value(&doc).map_err(StorageError::from)?;
    let title = doc.title.clone();
    let script = store.save_script(channel_id, id, topic_id, &title, &content, author, notes)?;
    // O roteiro já está salvo no banco: uma pasta indisponível vira aviso.
    if let Err(e) = export::write(store, channel_id, &script, &doc) {
        issues.push(Issue {
            severity: Severity::Warning,
            scene: None,
            message: format!("O roteiro foi salvo, mas a cópia em arquivo falhou: {e}"),
        });
    }
    Ok(SavedScript { script, issues })
}

/// Versão atual do roteiro.
pub fn load(store: &Store, channel_id: &str, id: i64) -> Result<ScriptDoc> {
    let script = store.get_script(channel_id, id)?;
    load_version(store, channel_id, id, script.version)
}

pub fn load_version(store: &Store, channel_id: &str, id: i64, version: u32) -> Result<ScriptDoc> {
    let content = store.script_content(channel_id, id, version)?;
    Ok(serde_json::from_value(content).map_err(StorageError::from)?)
}

/// Cria o vídeo do roteiro, com o título e a proporção dele.
pub fn create_video(store: &mut Store, channel_id: &str, id: i64) -> Result<Project> {
    let script = store.get_script(channel_id, id)?;
    if script.project_id.is_some() {
        return Err(EditorialError::Invalid(
            "Este roteiro já está ligado a um vídeo.".into(),
        ));
    }
    let doc = load(store, channel_id, id)?;
    let project = store.create_project(channel_id, &doc.title, doc.format)?;
    store.link_script(channel_id, id, &project.id)?;
    let script = store.get_script(channel_id, id)?;
    export::write(store, channel_id, &script, &doc)?;
    Ok(project)
}
