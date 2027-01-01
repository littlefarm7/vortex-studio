//! Comandos de referências e Blueprints.

use crate::{
    commands::{database_path, with_store, CmdResult, CommandError},
    editorial, skills, AppState,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    future::Future,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{ipc::Channel, AppHandle, State};
use tokio::sync::Notify;
use vortex_skill_factory::Saved;
use vortex_storage::{Author, Blueprint, BlueprintVersion, Store, VideoRef};
use vortex_video_analysis::{self as video, BlueprintDoc, Interpretation, VideoError};

impl From<VideoError> for CommandError {
    fn from(e: VideoError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

/// Trabalhos longos: um de cada vez por referência, vídeo ou motor.
#[derive(Default)]
pub struct Jobs(Mutex<HashMap<String, Arc<Notify>>>);

impl Jobs {
    pub(crate) fn running(&self, id: &str) -> bool {
        let jobs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        jobs.contains_key(id)
    }

    pub(crate) fn running_any(&self) -> bool {
        !self.0.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
    }

    pub(crate) fn running_for_project(&self, id: &str) -> bool {
        self.running(id)
            || self.running(&format!("preview-{id}"))
            || self.running(&format!("thumbnail-{id}"))
    }

    /// Executa o trabalho e permite cancelar. Cancelar descarta o futuro, o que
    /// também encerra o programa externo.
    pub(crate) async fn run<T, E>(
        &self,
        id: &str,
        job: impl Future<Output = Result<T, E>>,
    ) -> CmdResult<T>
    where
        CommandError: From<E>,
    {
        let cancel = Arc::new(Notify::new());
        {
            let mut jobs = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if jobs.contains_key(id) {
                return Err(CommandError {
                    code: "busy",
                    message: "Este item já está sendo processado.".into(),
                });
            }
            jobs.insert(id.into(), cancel.clone());
        }
        let _guard = JobGuard(self, id.into());
        tokio::select! {
            result = job => result.map_err(|e| {
                let e = CommandError::from(e);
                tracing::warn!(job = id, code = e.code, "{}", e.message);
                e
            }),
            () = cancel.notified() => Err(CommandError {
                code: "cancelled",
                message: "Processamento interrompido.".into(),
            }),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub(crate) fn cancel(&self, id: &str) {
        let jobs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cancel) = jobs.get(id) {
            cancel.notify_one();
        }
    }
}

struct JobGuard<'a>(&'a Jobs, String);

impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        let mut jobs = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        jobs.remove(&self.1);
    }
}

/// Identificador do trabalho de uma referência.
fn job_id(id: i64) -> String {
    format!("ref-{id}")
}

/// Conexão própria: um trabalho longo não bloqueia o resto do aplicativo.
pub(crate) fn own_store(app: &AppHandle) -> CmdResult<Mutex<Store>> {
    Ok(Mutex::new(Store::open(&database_path(app)?)?))
}

#[tauri::command(async)]
pub fn list_references(state: State<AppState>, channel_id: String) -> CmdResult<Vec<VideoRef>> {
    with_store(&state, "list_references", |s| {
        Ok(s.list_video_refs(&channel_id)?)
    })
}

#[tauri::command]
pub async fn add_reference_link(
    app: AppHandle,
    channel_id: String,
    url: String,
) -> CmdResult<VideoRef> {
    let web = editorial::web()?;
    Ok(video::add_link(&own_store(&app)?, &web, &channel_id, &url).await?)
}

#[tauri::command]
pub async fn add_reference_file(
    app: AppHandle,
    channel_id: String,
    path: PathBuf,
) -> CmdResult<VideoRef> {
    Ok(video::add_file(&own_store(&app)?, &channel_id, &path).await?)
}

#[tauri::command]
pub async fn attach_reference_file(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    id: i64,
    path: PathBuf,
) -> CmdResult<VideoRef> {
    let store = own_store(&app)?;
    let job = video::attach_file(&store, &channel_id, id, &path);
    state.jobs.run(&job_id(id), job).await
}

/// `rights` confirma que o usuário pode usar o vídeo. Sem isso, nada é baixado.
#[tauri::command]
pub async fn download_reference(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    id: i64,
    rights: bool,
) -> CmdResult<VideoRef> {
    if !rights {
        return Err(CommandError {
            code: "invalid",
            message: "Confirme que você pode usar este vídeo antes de baixar.".into(),
        });
    }
    let store = own_store(&app)?;
    state
        .jobs
        .run(&job_id(id), video::download(&store, &channel_id, id))
        .await
}

#[tauri::command]
pub async fn analyze_reference(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    id: i64,
    on_step: Channel<String>,
) -> CmdResult<()> {
    let store = own_store(&app)?;
    let progress = move |step: &str| {
        let _ = on_step.send(step.to_string());
    };
    state
        .jobs
        .run(
            &job_id(id),
            video::analyze(&store, &channel_id, id, &progress),
        )
        .await?;
    Ok(())
}

#[tauri::command]
pub fn cancel_reference_job(state: State<AppState>, id: i64) {
    state.jobs.cancel(&job_id(id));
}

#[tauri::command]
pub async fn transcribe_reference(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<()> {
    let store = own_store(&app)?;
    let listener = crate::production::narrator(&app)?.listener();
    state
        .jobs
        .run(
            &job_id(id),
            video::transcribe(&store, &channel_id, id, listener.as_ref()),
        )
        .await?;
    Ok(())
}

#[tauri::command(async)]
pub fn import_reference_transcript(
    app: AppHandle,
    channel_id: String,
    id: i64,
    path: PathBuf,
) -> CmdResult<()> {
    let text = std::fs::read(&path).map_err(VideoError::from)?;
    let text = String::from_utf8_lossy(&text);
    video::import_transcript(&own_store(&app)?, &channel_id, id, &text)?;
    Ok(())
}

/// Quadro como endereço `data:`, que a política de conteúdo já permite.
#[tauri::command(async)]
pub fn reference_frame(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    number: u32,
) -> CmdResult<String> {
    with_store(&state, "reference_frame", |s| {
        let jpeg = video::frame(s, &channel_id, id, number)?;
        Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))
    })
}

#[tauri::command(async)]
pub fn list_blueprints(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Blueprint>> {
    with_store(&state, "list_blueprints", |s| {
        Ok(s.list_blueprints(&channel_id)?)
    })
}

#[derive(Serialize)]
pub struct BlueprintView {
    blueprint: Blueprint,
    version: u32,
    doc: BlueprintDoc,
    versions: Vec<BlueprintVersion>,
}

/// Sem `version`, mostra a atual.
#[tauri::command(async)]
pub fn get_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    version: Option<u32>,
) -> CmdResult<BlueprintView> {
    with_store(&state, "get_blueprint", |s| {
        let blueprint = s.get_blueprint(&channel_id, id)?;
        let version = version.unwrap_or(blueprint.version);
        Ok(BlueprintView {
            doc: video::load_version(s, &channel_id, id, version)?,
            versions: s.list_blueprint_versions(&channel_id, id)?,
            blueprint,
            version,
        })
    })
}

#[derive(Deserialize)]
pub struct BlueprintInput {
    id: Option<i64>,
    title: String,
    references: Vec<i64>,
    interpretation: Interpretation,
    notes: String,
}

/// Grava o Blueprint e a Skill dele.
#[tauri::command]
pub async fn save_blueprint(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    input: BlueprintInput,
) -> CmdResult<Blueprint> {
    let saved = with_store(&state, "save_blueprint", |s| {
        Ok(video::save(
            s,
            &channel_id,
            input.id,
            &input.title,
            &input.references,
            input.interpretation,
            Author::User,
            &input.notes,
        )?)
    })?;
    create_blueprint_skill(app, channel_id.clone(), saved.id).await?;
    with_store(&state, "save_blueprint", |s| {
        Ok(s.get_blueprint(&channel_id, saved.id)?)
    })
}

/// Um Blueprint antigo pode ainda não ter Skill: sem ela, o molde não seria seguido.
#[tauri::command]
pub async fn set_channel_mold(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<()> {
    let missing = with_store(&state, "set_channel_mold", |s| {
        s.set_mold(&channel_id, id)?;
        Ok(s.get_blueprint(&channel_id, id)?.skill_id.is_none())
    })?;
    if missing {
        create_blueprint_skill(app, channel_id, id).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn create_blueprint_skill(
    app: AppHandle,
    channel_id: String,
    id: i64,
) -> CmdResult<Saved> {
    let factory = skills::factory(&app)?;
    Ok(video::create_skill(&own_store(&app)?, &factory, &channel_id, id, Author::User).await?)
}
