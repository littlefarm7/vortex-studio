//! Comandos chamados pela interface. Todos usam `async` para rodar fora da
//! thread da janela: um disco externo lento não pode congelar o aplicativo.

use crate::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use vortex_native_tools::ToolStatus;
use vortex_storage::{Channel, ChannelIdentity, Event, Format, Project, StorageError, Store};

#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<StorageError> for CommandError {
    fn from(e: StorageError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

pub(crate) type CmdResult<T> = Result<T, CommandError>;

pub(crate) fn internal(message: impl Into<String>) -> CommandError {
    CommandError {
        code: "internal",
        message: message.into(),
    }
}

/// Executa `action` com o banco e registra no log qualquer falha.
pub(crate) fn with_store<T>(
    state: &AppState,
    name: &str,
    action: impl FnOnce(&mut Store) -> CmdResult<T>,
) -> CmdResult<T> {
    let mut guard = state
        .store
        .lock()
        .map_err(|_| internal("O banco ficou indisponível. Reinicie o aplicativo."))?;
    let store = guard.as_mut().map_err(|e| e.clone())?;
    action(store).inspect_err(|e| {
        tracing::warn!(command = name, code = e.code, "{}", e.message);
    })
}

pub(crate) fn database_path(app: &AppHandle) -> CmdResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("vortex.db"))
        .map_err(|e| internal(format!("Pasta de dados do aplicativo indisponível: {e}")))
}

fn storage_root(app: &AppHandle, store: &Store) -> CmdResult<PathBuf> {
    if let Some(root) = store.storage_root()? {
        return Ok(root);
    }
    app.path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .map(|d| d.join("VortexStudio"))
        .map_err(|_| internal("Escolha um diretório principal em Configurações."))
}

#[tauri::command(async)]
pub fn list_channels(state: State<AppState>) -> CmdResult<Vec<Channel>> {
    with_store(&state, "list_channels", |s| Ok(s.list_channels()?))
}

/// `parent` é a pasta escolhida pelo usuário. Sem ela, usa o diretório principal.
#[tauri::command(async)]
pub fn create_channel(
    app: AppHandle,
    state: State<AppState>,
    identity: ChannelIdentity,
    parent: Option<PathBuf>,
) -> CmdResult<Channel> {
    with_store(&state, "create_channel", |s| {
        let parent = match parent {
            Some(p) => p,
            None => storage_root(&app, s)?.join("Channels"),
        };
        let channel = s.create_channel(&identity, &parent)?;
        tracing::info!(channel = channel.id, "canal criado");
        Ok(channel)
    })
}

#[tauri::command(async)]
pub fn update_channel(
    state: State<AppState>,
    id: String,
    identity: ChannelIdentity,
) -> CmdResult<Channel> {
    with_store(&state, "update_channel", |s| {
        Ok(s.update_channel(&id, &identity)?)
    })
}

#[tauri::command(async)]
pub fn set_channel_archived(
    state: State<AppState>,
    id: String,
    archived: bool,
) -> CmdResult<Channel> {
    with_store(&state, "set_channel_archived", |s| {
        Ok(s.set_archived(&id, archived)?)
    })
}

#[tauri::command(async)]
pub fn relocate_channel(state: State<AppState>, id: String, dir: PathBuf) -> CmdResult<Channel> {
    with_store(&state, "relocate_channel", |s| {
        Ok(s.relocate_channel(&id, &dir)?)
    })
}

/// Recebe o id, nunca um caminho: a interface só abre pastas cadastradas.
#[tauri::command(async)]
pub fn open_channel_folder(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    let dir = with_store(&state, "open_channel_folder", |s| Ok(s.channel_dir(&id)?))?;
    open_folder(&app, dir)
}

#[tauri::command(async)]
pub fn list_projects(state: State<AppState>) -> CmdResult<Vec<Project>> {
    with_store(&state, "list_projects", |s| Ok(s.list_projects()?))
}

#[tauri::command(async)]
pub fn create_project(
    state: State<AppState>,
    channel_id: String,
    title: String,
    format: Format,
) -> CmdResult<Project> {
    with_store(&state, "create_project", |s| {
        let project = s.create_project(&channel_id, &title, format)?;
        tracing::info!(channel = channel_id, project = project.id, "vídeo criado");
        Ok(project)
    })
}

#[tauri::command(async)]
pub fn open_project_folder(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    let dir = with_store(&state, "open_project_folder", |s| Ok(s.project_dir(&id)?))?;
    open_folder(&app, dir)
}

/// Abre uma pasta ou página no programa padrão do sistema.
pub(crate) fn open_target(app: &AppHandle, target: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let _ = app;
        vortex_native_tools::open_external(target).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        use tauri_plugin_opener::OpenerExt;
        let opener = app.opener();
        let opened = if target.starts_with("https://") {
            opener.open_url(target, None::<&str>)
        } else {
            opener.open_path(target, None::<&str>)
        };
        opened.map_err(|e| e.to_string())
    }
}

pub(crate) fn open_folder(app: &AppHandle, dir: PathBuf) -> CmdResult<()> {
    open_target(app, &dir.to_string_lossy()).map_err(|e| {
        tracing::warn!("não abriu {}: {e}", dir.display());
        internal(format!(
            "O sistema não conseguiu abrir {}: {e}",
            dir.display()
        ))
    })
}

#[tauri::command(async)]
pub fn list_events(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Event>> {
    with_store(&state, "list_events", |s| {
        Ok(s.list_events(&channel_id, 200)?)
    })
}

#[derive(Serialize)]
pub struct Settings {
    storage_root: PathBuf,
    database: PathBuf,
    logs: Option<PathBuf>,
    version: &'static str,
}

#[tauri::command(async)]
pub fn get_settings(app: AppHandle, state: State<AppState>) -> CmdResult<Settings> {
    with_store(&state, "get_settings", |s| read_settings(&app, s))
}

#[tauri::command(async)]
pub fn set_storage_root(
    app: AppHandle,
    state: State<AppState>,
    root: PathBuf,
) -> CmdResult<Settings> {
    with_store(&state, "set_storage_root", |s| {
        s.set_storage_root(&root)?;
        read_settings(&app, s)
    })
}

fn read_settings(app: &AppHandle, store: &Store) -> CmdResult<Settings> {
    Ok(Settings {
        storage_root: storage_root(app, store)?,
        database: database_path(app)?,
        logs: app.path().app_log_dir().ok(),
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[tauri::command(async)]
pub fn detect_tools() -> Vec<ToolStatus> {
    vortex_native_tools::detect_tools()
}
