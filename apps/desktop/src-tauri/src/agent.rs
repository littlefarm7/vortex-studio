//! Liga o agente à interface: envia eventos, leva pedidos de autorização ao
//! usuário e permite cancelar.

use crate::{
    commands::{database_path, internal, with_store, CmdResult, CommandError},
    models, AppState,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tauri::{ipc::Channel, AppHandle, State};
use tokio::sync::{oneshot, Notify};
use vortex_agent::{Agent, AgentError, AgentEvent, PermissionRequest, Permissions};
use vortex_storage::{Conversation, Memory, Store, StoredMessage};

#[derive(Default)]
pub struct Runs {
    /// Uma resposta por canal de cada vez.
    active: Mutex<HashMap<String, Arc<Notify>>>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
}

/// Libera o canal quando a resposta termina, por qualquer motivo.
struct ActiveRun<'a> {
    runs: &'a Runs,
    channel_id: String,
    cancel: Arc<Notify>,
}

impl Runs {
    fn begin(&self, channel_id: &str) -> CmdResult<ActiveRun<'_>> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.contains_key(channel_id) {
            return Err(CommandError {
                code: "busy",
                message: "O assistente ainda está respondendo neste canal.".into(),
            });
        }
        let cancel = Arc::new(Notify::new());
        active.insert(channel_id.into(), cancel.clone());
        Ok(ActiveRun {
            runs: self,
            channel_id: channel_id.into(),
            cancel,
        })
    }
}

impl Drop for ActiveRun<'_> {
    fn drop(&mut self) {
        let mut active = self.runs.active.lock().unwrap_or_else(|e| e.into_inner());
        active.remove(&self.channel_id);
    }
}

struct AskUser {
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
}

/// Remove o pedido se a resposta for cancelada antes da decisão.
struct PendingGuard<'a>(&'a AskUser, &'a str);

impl Drop for PendingGuard<'_> {
    fn drop(&mut self) {
        let mut pending = self.0.pending.lock().unwrap_or_else(|e| e.into_inner());
        pending.remove(self.1);
    }
}

#[async_trait::async_trait]
impl Permissions for AskUser {
    async fn ask(&self, request: &PermissionRequest) -> bool {
        let _guard = PendingGuard(self, &request.id);
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(request.id.clone(), tx);
        // Sem resposta, a operação não acontece.
        rx.await.unwrap_or(false)
    }
}

impl From<AgentError> for CommandError {
    fn from(e: AgentError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

const AUTONOMOUS: &str = "agent.autonomous";

fn autonomy(store: &Store) -> CmdResult<bool> {
    Ok(store.setting(AUTONOMOUS)?.as_deref() == Some("true"))
}

#[tauri::command(async)]
pub fn get_autonomy(state: State<AppState>) -> CmdResult<bool> {
    with_store(&state, "get_autonomy", |s| autonomy(s))
}

/// Vale para os próximos pedidos, em todos os canais.
#[tauri::command(async)]
pub fn set_autonomy(state: State<AppState>, on: bool) -> CmdResult<()> {
    with_store(&state, "set_autonomy", |s| {
        Ok(s.set_setting(AUTONOMOUS, on.then_some("true"))?)
    })
}

/// Termina quando a resposta acaba. O texto e as ações chegam por `on_event`.
/// Devolve `false` se o usuário cancelou.
#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    conversation_id: Option<String>,
    text: String,
    // Falso quando o usuário escolheu um vídeo só em código.
    generated: Option<bool>,
    on_event: Channel<AgentEvent>,
) -> CmdResult<bool> {
    let choice = with_store(&state, "send_message", |s| {
        models::chosen_model(s, models::Role::Agent)
    })?
    .ok_or(CommandError {
        code: "no_model",
        message: "Escolha um modelo em Modelos de IA antes de conversar.".into(),
    })?;
    let autonomous = with_store(&state, "send_message", |s| autonomy(s))?;
    let vision = with_store(&state, "send_message", |s| {
        models::chosen_model(s, models::Role::Vision)
    })?;
    let vision = match vision {
        Some(c) => Some(models::connect(&state, c.provider).await?.open(&c.model)?),
        None => None,
    };
    let mut studio = crate::production::studio(&app, &state, &channel_id)?;
    if generated == Some(false) {
        studio.generator = None;
    }
    let run = state.runs.begin(&channel_id)?;
    let model = models::connect(&state, choice.provider)
        .await?
        .open(&choice.model)?;
    let agent = Agent::new(
        // Conexão própria: uma resposta longa não bloqueia o resto do aplicativo.
        Store::open(&database_path(&app)?)?,
        crate::skills::factory(&app)?,
        crate::editorial::research()?,
        model,
        Arc::new(AskUser {
            pending: state.runs.pending.clone(),
        }),
        Arc::new(move |event| {
            if let Err(e) = on_event.send(event) {
                tracing::warn!("evento do agente não entregue: {e}");
            }
        }),
    )
    .with_autonomy(autonomous)
    .with_vision(vision)
    .with_studio(studio);
    tracing::info!(
        channel = channel_id,
        provider = choice.provider.id(),
        model = choice.model,
        "agente iniciado"
    );
    tokio::select! {
        result = agent.run(&channel_id, conversation_id.as_deref(), &text) => {
            result.map_err(|e| {
                tracing::warn!(channel = channel_id, code = e.code(), "agente falhou: {e}");
                CommandError::from(e)
            })?;
            Ok(true)
        }
        () = run.cancel.notified() => {
            tracing::info!(channel = channel_id, "agente cancelado");
            Ok(false)
        }
    }
}

#[tauri::command]
pub fn cancel_message(state: State<AppState>, channel_id: String) {
    let active = state.runs.active.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cancel) = active.get(&channel_id) {
        cancel.notify_one();
    }
}

#[tauri::command]
pub fn answer_permission(state: State<AppState>, id: String, allow: bool) -> CmdResult<()> {
    let sender = state
        .runs
        .pending
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id)
        .ok_or_else(|| internal("Este pedido de autorização já foi encerrado."))?;
    tracing::info!(allow, "autorização respondida");
    let _ = sender.send(allow);
    Ok(())
}

#[tauri::command(async)]
pub fn list_conversations(
    state: State<AppState>,
    channel_id: String,
) -> CmdResult<Vec<Conversation>> {
    with_store(&state, "list_conversations", |s| {
        Ok(s.list_conversations(&channel_id)?)
    })
}

#[tauri::command(async)]
pub fn list_messages(
    state: State<AppState>,
    channel_id: String,
    conversation_id: String,
) -> CmdResult<Vec<StoredMessage>> {
    with_store(&state, "list_messages", |s| {
        Ok(s.list_messages(&channel_id, &conversation_id)?)
    })
}

#[tauri::command(async)]
pub fn list_memories(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Memory>> {
    with_store(&state, "list_memories", |s| {
        Ok(s.list_memories(&channel_id)?)
    })
}

#[tauri::command(async)]
pub fn delete_memory(state: State<AppState>, channel_id: String, id: i64) -> CmdResult<()> {
    with_store(&state, "delete_memory", |s| {
        Ok(s.delete_memory(&channel_id, id)?)
    })
}
