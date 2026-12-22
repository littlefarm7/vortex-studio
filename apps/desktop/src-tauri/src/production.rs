//! Comandos de produção, renderização, materiais e pacote de publicação.

use crate::{
    commands::{internal, with_store, CmdResult, CommandError},
    video::{own_store, Jobs},
    AppState,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::{path::PathBuf, sync::Arc};
use tauri::{ipc::Channel, AppHandle, Manager, State};
use vortex_agent::Studio;
use vortex_production::{
    self as production, Asset, Engine, EngineStatus, Finding, PackageDoc, PlanDoc, ProductionError,
    Progress, RenderOptions, Voice,
};
use vortex_storage::{Author, DocKind, DocVersion, Format, Render, Store};

const VOICE: &str = "voice";

impl From<ProductionError> for CommandError {
    fn from(e: ProductionError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

fn engine(app: &AppHandle) -> CmdResult<Engine> {
    // O teste ponta a ponta usa um motor já instalado. Não existe na versão distribuída.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("VORTEX_ENGINE_DIR") {
        let browser = std::env::var_os("VORTEX_BROWSER").map(PathBuf::from);
        return Ok(Engine::new(dir.into(), browser));
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| internal(format!("Pasta de dados do aplicativo indisponível: {e}")))?;
    Ok(Engine::new(dir.join("engine"), None))
}

fn voice(store: &Store) -> CmdResult<Voice> {
    Ok(store
        .setting(VOICE)?
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default())
}

pub(crate) fn studio(app: &AppHandle, state: &AppState) -> CmdResult<Studio> {
    Ok(Studio {
        engine: engine(app)?,
        voice: with_store(state, "voice", |s| voice(s))?,
    })
}

#[derive(Clone, Serialize)]
pub struct Step {
    step: String,
    percent: Option<u8>,
}

fn reporter(channel: Channel<Step>) -> Progress {
    Arc::new(move |step, percent| {
        let _ = channel.send(Step {
            step: step.into(),
            percent,
        });
    })
}

fn data_url(kind: &str, bytes: &[u8]) -> String {
    format!("data:{kind};base64,{}", STANDARD.encode(bytes))
}

#[tauri::command(async)]
pub fn engine_status(app: AppHandle) -> CmdResult<EngineStatus> {
    Ok(engine(&app)?.status())
}

/// `license` confirma que o usuário pode usar o Remotion na licença dele.
#[tauri::command]
pub async fn install_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    license: bool,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    if !license {
        return Err(internal(
            "Confirme a licença do Remotion antes de instalar.",
        ));
    }
    let engine = engine(&app)?;
    let progress = reporter(on_step);
    state.jobs.run("engine", engine.install(&progress)).await
}

#[tauri::command(async)]
pub fn get_voice(state: State<AppState>) -> CmdResult<Voice> {
    with_store(&state, "get_voice", |s| voice(s))
}

#[tauri::command(async)]
pub fn set_voice(state: State<AppState>, voice: Voice) -> CmdResult<()> {
    let json = serde_json::to_string(&voice).map_err(|e| internal(e.to_string()))?;
    with_store(&state, "set_voice", |s| {
        Ok(s.set_setting(VOICE, Some(&json))?)
    })
}

/// Áudio de amostra, como endereço `data:`.
#[tauri::command]
pub async fn speak_sample(voice: Voice) -> CmdResult<String> {
    Ok(data_url(
        "audio/wav",
        &production::speak_sample(&voice).await?,
    ))
}

#[tauri::command(async)]
pub fn list_assets(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Asset>> {
    let dir = with_store(&state, "list_assets", |s| Ok(s.channel_dir(&channel_id)?))?;
    Ok(production::list_assets(&dir)?)
}

#[tauri::command(async)]
pub fn import_assets(
    state: State<AppState>,
    channel_id: String,
    paths: Vec<PathBuf>,
) -> CmdResult<Vec<String>> {
    let dir = with_store(&state, "import_assets", |s| {
        Ok(s.require_available(&channel_id)?)
    })?;
    Ok(production::import_assets(&dir, &paths)?)
}

#[derive(Serialize)]
pub struct ProductionView {
    /// Versão mostrada em `plan`.
    version: u32,
    current: u32,
    plan: PlanDoc,
    findings: Vec<Finding>,
    versions: Vec<DocVersion>,
    /// Versão atual do roteiro; diferente da do plano quando ele ficou para trás.
    script_version: Option<u32>,
    renders: Vec<Render>,
}

#[tauri::command(async)]
pub fn get_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    version: Option<u32>,
) -> CmdResult<ProductionView> {
    with_store(&state, "get_production", |s| {
        let (current, plan) = production::load_or_create(s, &channel_id, &project_id)?;
        let plan = match version.filter(|v| *v != current) {
            Some(v) => production::load_version(s, &channel_id, &project_id, v)?,
            None => plan,
        };
        Ok(ProductionView {
            version: version.unwrap_or(current),
            current,
            findings: production::check(&plan, &s.channel_dir(&channel_id)?)?,
            versions: s.list_project_doc_versions(&channel_id, &project_id, DocKind::Plan)?,
            script_version: s
                .project_script(&channel_id, &project_id)?
                .map(|s| s.version),
            renders: s.list_renders(&channel_id, &project_id)?,
            plan,
        })
    })
}

#[tauri::command(async)]
pub fn save_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    plan: PlanDoc,
    notes: String,
) -> CmdResult<u32> {
    with_store(&state, "save_production", |s| {
        let (version, _) =
            production::save(s, &channel_id, &project_id, plan, Author::User, &notes)?;
        Ok(version)
    })
}

#[tauri::command(async)]
pub fn refresh_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<u32> {
    with_store(&state, "refresh_production", |s| {
        Ok(production::refresh(s, &channel_id, &project_id)?.0)
    })
}

#[derive(Serialize)]
pub struct Drawn {
    images: Vec<(u32, String)>,
    findings: Vec<Finding>,
}

/// `plan` permite ver mudanças ainda não salvas.
#[tauri::command]
pub async fn preview_scenes(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    plan: Option<PlanDoc>,
    scenes: Vec<u32>,
    format: Option<Format>,
) -> CmdResult<Drawn> {
    let studio = studio(&app, &state)?;
    let store = own_store(&app)?;
    let job = production::preview(
        &store,
        &studio.engine,
        &channel_id,
        &project_id,
        plan,
        &scenes,
        format,
        &studio.voice,
    );
    let (images, findings) = state
        .jobs
        .run(&format!("preview-{project_id}"), job)
        .await?;
    Ok(Drawn {
        images: images
            .into_iter()
            .map(|(n, jpeg)| (n, data_url("image/jpeg", &jpeg)))
            .collect(),
        findings,
    })
}

#[tauri::command]
pub async fn render_video(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    format: Format,
    lines: u32,
    on_step: Channel<Step>,
) -> CmdResult<Render> {
    let studio = studio(&app, &state)?;
    let store = own_store(&app)?;
    let options = RenderOptions {
        format: Some(format),
        lines,
        voice: studio.voice,
    };
    let progress = reporter(on_step);
    let job = production::render(
        &store,
        &studio.engine,
        &channel_id,
        &project_id,
        &options,
        &progress,
    );
    state.jobs.run(&project_id, job).await
}

/// Interrompe a renderização de um vídeo ou, com `engine`, a instalação do motor.
#[tauri::command]
pub fn cancel_production(jobs: State<AppState>, id: String) {
    Jobs::cancel(&jobs.jobs, &id);
}

#[derive(Serialize)]
pub struct PackageView {
    /// Nulo enquanto é só uma sugestão.
    version: Option<u32>,
    doc: PackageDoc,
}

#[tauri::command(async)]
pub fn get_package(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<PackageView> {
    with_store(&state, "get_package", |s| {
        let (version, doc) = production::load_package(s, &channel_id, &project_id)?;
        Ok(PackageView { version, doc })
    })
}

#[tauri::command(async)]
pub fn save_package(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    doc: PackageDoc,
) -> CmdResult<u32> {
    with_store(&state, "save_package", |s| {
        Ok(production::save_package(
            s,
            &channel_id,
            &project_id,
            doc,
            Author::User,
            "",
        )?)
    })
}

/// Com `keep`, grava `final/thumbnail.png`.
#[tauri::command]
pub async fn draw_thumbnail(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    doc: PackageDoc,
    keep: bool,
) -> CmdResult<Drawn> {
    let engine = engine(&app)?;
    let store = own_store(&app)?;
    let job = production::render_thumbnail(&store, &engine, &channel_id, &project_id, &doc, keep);
    let (png, findings) = state
        .jobs
        .run(&format!("thumbnail-{project_id}"), job)
        .await?;
    Ok(Drawn {
        images: vec![(1, data_url("image/png", &png))],
        findings,
    })
}

#[tauri::command(async)]
pub fn export_video(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<Vec<String>> {
    with_store(&state, "export_video", |s| {
        Ok(production::export(s, &channel_id, &project_id)?)
    })
}
