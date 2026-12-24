//! Liga o agente à interface: envia eventos, leva pedidos de autorização ao
//! usuário e permite cancelar.

use crate::{
    commands::{database_path, internal, with_store, CmdResult, CommandError},
    models, AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, AppHandle, Manager, State};
use tokio::sync::{oneshot, Notify};
use vortex_agent::{Agent, AgentError, AgentEvent, PermissionRequest, Permissions};
use vortex_storage::{Conversation, Memory, Store, StoredMessage};

/// Por este tempo, uma resposta curta ainda aparece nas outras telas.
const RECENT: Duration = Duration::from_secs(20);

type Active = Arc<Mutex<HashMap<String, Arc<Run>>>>;

#[derive(Default)]
pub struct Runs {
    /// Uma resposta por canal de cada vez.
    active: Active,
    /// Última resposta de cada canal: uma tela que não a viu ainda pode mostrá-la.
    last: Active,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
    /// Pedidos à espera, por canal. Ficam aqui, e não na tela: um celular que dorme
    /// não interrompe a fila.
    queue: Mutex<HashMap<String, VecDeque<Queued>>>,
    /// Últimos pedidos terminados, para o aviso no celular.
    finished: Mutex<Vec<Finished>>,
}

#[derive(Clone, Deserialize)]
pub struct Queued {
    text: String,
    /// Falso impede o uso de IA generativa neste pedido.
    generated: Option<bool>,
}

/// Resposta em andamento. Outra tela, no computador ou no celular, pode entrar no
/// meio e ver tudo desde o começo.
struct Run {
    id: String,
    cancel: Notify,
    text: String,
    conversation: Option<String>,
    /// Mensagens que a conversa já tinha.
    before: usize,
    events: Mutex<Vec<AgentEvent>>,
    news: Notify,
    /// Quando terminou.
    over: Mutex<Option<Instant>>,
}

#[derive(Clone, Serialize)]
struct Finished {
    id: String,
    canal: String,
    titulo: String,
    ok: bool,
}

#[derive(Serialize)]
pub struct RunState {
    active: Option<ActiveRun>,
    queued: usize,
}

/// Pedido em andamento, para uma tela que chegou depois.
#[derive(Serialize)]
struct ActiveRun {
    id: String,
    /// Autorização que espera resposta.
    permission: Option<String>,
    conversation_id: Option<String>,
    text: String,
    before: usize,
}

impl Run {
    fn add(&self, event: &AgentEvent) {
        let mut events = self.events.lock().unwrap_or_else(|e| e.into_inner());
        // O texto chega letra a letra. Junto, ocupa pouco e é relido de uma vez.
        match (events.last_mut(), event) {
            (Some(AgentEvent::Text { delta: old }), AgentEvent::Text { delta })
                if old.len() < 2000 =>
            {
                old.push_str(delta)
            }
            _ => events.push(event.clone()),
        }
        drop(events);
        self.news.notify_waiters();
    }

    fn over(&self) -> Option<Instant> {
        *self.over.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Libera o canal quando a resposta termina, por qualquer motivo.
struct RunGuard {
    active: Active,
    last: Active,
    channel_id: String,
    run: Arc<Run>,
}

impl Runs {
    fn begin(
        &self,
        channel_id: &str,
        text: &str,
        conversation: Option<String>,
        before: usize,
    ) -> CmdResult<RunGuard> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.contains_key(channel_id) {
            return Err(CommandError {
                code: "busy",
                message: "O assistente ainda está respondendo neste canal.".into(),
            });
        }
        let run = Arc::new(Run {
            id: uuid::Uuid::new_v4().simple().to_string(),
            cancel: Notify::new(),
            text: text.into(),
            conversation,
            before,
            events: Mutex::default(),
            news: Notify::new(),
            over: Mutex::default(),
        });
        active.insert(channel_id.into(), run.clone());
        Ok(RunGuard {
            active: self.active.clone(),
            last: self.last.clone(),
            channel_id: channel_id.into(),
            run,
        })
    }

    /// Resposta em andamento, ou a que acabou de terminar.
    fn current(&self, channel_id: &str) -> Option<Arc<Run>> {
        let find = |runs: &Active| {
            let runs = runs.lock().unwrap_or_else(|e| e.into_inner());
            runs.get(channel_id).cloned()
        };
        find(&self.active)
            .or_else(|| find(&self.last).filter(|r| r.over().is_some_and(|t| t.elapsed() < RECENT)))
    }

    /// Autorização que o pedido espera, se alguém ainda não respondeu.
    fn waiting(&self, run: &Run) -> Option<String> {
        let events = run.events.lock().unwrap_or_else(|e| e.into_inner());
        let Some(AgentEvent::PermissionNeeded(request)) = events.last() else {
            return None;
        };
        let pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        pending
            .contains_key(&request.id)
            .then(|| request.id.clone())
    }

    /// Anota um trabalho terminado, para o aviso no celular.
    pub(crate) fn finish(&self, channel: &str, text: &str, ok: bool) {
        let mut finished = self.finished.lock().unwrap_or_else(|e| e.into_inner());
        finished.push(Finished {
            id: uuid::Uuid::new_v4().simple().to_string(),
            canal: channel.into(),
            titulo: title(text),
            ok,
        });
        let extra = finished.len().saturating_sub(20);
        finished.drain(..extra);
    }
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        *self.run.over.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        last.insert(self.channel_id.clone(), self.run.clone());
        drop(last);
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        active.remove(&self.channel_id);
        drop(active);
        self.run.news.notify_waiters();
    }
}

fn title(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(90)
        .collect()
}

/// Pedidos em andamento e terminados, com o nome do canal.
pub(crate) fn overview(app: &AppHandle) -> serde_json::Value {
    let state = app.state::<AppState>();
    let running: Vec<_> = {
        let active = state.runs.active.lock().unwrap_or_else(|e| e.into_inner());
        active
            .iter()
            .map(|(id, run)| (id.clone(), run.clone()))
            .collect()
    };
    let mut finished = state
        .runs
        .finished
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let name = |id: &str| {
        with_store(&state, "overview", |s| Ok(s.get_channel(id)?.identity.name)).unwrap_or_default()
    };
    finished.iter_mut().for_each(|f| f.canal = name(&f.canal));
    let running: Vec<_> = running
        .iter()
        .map(|(id, run)| {
            serde_json::json!({ "canal": name(id), "titulo": title(&run.text), "espera": state.runs.waiting(run).is_some() })
        })
        .collect();
    serde_json::json!({ "andamento": running, "terminados": finished, "trabalhos": state.jobs.count() })
}

#[tauri::command(async)]
pub fn run_state(state: State<AppState>, channel_id: String) -> RunState {
    let active = state.runs.current(&channel_id).map(|run| ActiveRun {
        id: run.id.clone(),
        permission: state.runs.waiting(&run),
        conversation_id: run.conversation.clone(),
        text: run.text.clone(),
        before: run.before,
    });
    let queue = state.runs.queue.lock().unwrap_or_else(|e| e.into_inner());
    RunState {
        active,
        queued: queue.get(&channel_id).map_or(0, VecDeque::len),
    }
}

/// Atende os pedidos um depois do outro, cada um em uma conversa nova.
#[tauri::command(async)]
pub fn queue_messages(
    app: AppHandle,
    state: State<AppState>,
    channel_id: String,
    requests: Vec<Queued>,
) -> CmdResult<()> {
    with_store(&state, "queue_messages", |s| {
        s.channel_dir(&channel_id)?;
        models::chosen_model(s, models::Role::Agent)
    })?
    .ok_or_else(no_model)?;
    {
        let mut queue = state.runs.queue.lock().unwrap_or_else(|e| e.into_inner());
        queue
            .entry(channel_id.clone())
            .or_default()
            .extend(requests);
    }
    next(app, channel_id);
    Ok(())
}

#[tauri::command(async)]
pub fn clear_queue(state: State<AppState>, channel_id: String) {
    let mut queue = state.runs.queue.lock().unwrap_or_else(|e| e.into_inner());
    queue.remove(&channel_id);
}

/// Começa o próximo pedido da fila, se o canal estiver livre.
fn next(app: AppHandle, channel_id: String) {
    let state = app.state::<AppState>();
    let run = {
        let mut queue = state.runs.queue.lock().unwrap_or_else(|e| e.into_inner());
        let Some(waiting) = queue.get_mut(&channel_id) else {
            return;
        };
        let Some(first) = waiting.front().cloned() else {
            return;
        };
        // Ocupado: quem está respondendo chama de novo ao terminar.
        let Ok(run) = state.runs.begin(&channel_id, &first.text, None, 0) else {
            return;
        };
        waiting.pop_front();
        (run, first)
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (run, asked) = run;
        let _ = answer(app, run, asked.text, asked.generated, None).await;
    });
}

fn no_model() -> CommandError {
    CommandError {
        code: "no_model",
        message: "Escolha um modelo em Modelos de IA antes de conversar.".into(),
    }
}

/// Repassa a resposta em andamento desde o começo e termina com ela. Devolve
/// `false` se não havia nenhuma.
#[tauri::command]
pub async fn watch_run(
    state: State<'_, AppState>,
    channel_id: String,
    id: String,
    on_event: Channel<AgentEvent>,
) -> CmdResult<bool> {
    let Some(run) = state.runs.current(&channel_id).filter(|r| r.id == id) else {
        return Ok(false);
    };
    let (mut sent, mut size) = (0usize, 0usize);
    loop {
        let news = run.news.notified();
        tokio::pin!(news);
        news.as_mut().enable();
        let over = run.over().is_some();
        let fresh: Vec<AgentEvent> = {
            let events = run.events.lock().unwrap_or_else(|e| e.into_inner());
            let mut fresh = vec![];
            // O último texto pode ter crescido depois de enviado.
            if let (Some(AgentEvent::Text { delta }), true) = (
                sent.checked_sub(1).and_then(|i: usize| events.get(i)),
                size > 0,
            ) {
                if delta.len() > size {
                    fresh.push(AgentEvent::Text {
                        delta: delta[size..].into(),
                    });
                }
            }
            fresh.extend(events[sent..].iter().cloned());
            sent = events.len();
            size = match events.last() {
                Some(AgentEvent::Text { delta }) => delta.len(),
                _ => 0,
            };
            fresh
        };
        for event in fresh {
            if on_event.send(event).is_err() {
                return Ok(true);
            }
        }
        if over {
            return Ok(true);
        }
        news.await;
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
    generated: Option<bool>,
    on_event: Channel<AgentEvent>,
) -> CmdResult<bool> {
    let before = match &conversation_id {
        Some(id) => with_store(&state, "send_message", |s| {
            Ok(s.list_messages(&channel_id, id)?.len())
        })?,
        None => 0,
    };
    let guard = state
        .runs
        .begin(&channel_id, &text, conversation_id, before)?;
    answer(app.clone(), guard, text, generated, Some(on_event)).await
}

/// Atende um pedido. `on_event` é a tela que o fez; as outras acompanham por `watch_run`.
async fn answer(
    app: AppHandle,
    guard: RunGuard,
    text: String,
    // Falso quando o usuário escolheu um vídeo só em código.
    generated: Option<bool>,
    on_event: Option<Channel<AgentEvent>>,
) -> CmdResult<bool> {
    let state = app.state::<AppState>();
    let (run, channel_id) = (guard.run.clone(), guard.channel_id.clone());
    let work = async {
        let agent = prepare(&app, &run, &channel_id, generated, on_event).await?;
        agent
            .run(&channel_id, run.conversation.as_deref(), &text)
            .await
            .map_err(|e| {
                tracing::warn!(channel = channel_id, code = e.code(), "agente falhou: {e}");
                CommandError::from(e)
            })
    };
    let done = tokio::select! {
        result = work => result.map(|()| true),
        () = run.cancel.notified() => {
            tracing::info!(channel = channel_id, "agente cancelado");
            // Parar vale para tudo o que foi pedido.
            clear_queue(app.state(), channel_id.clone());
            run.add(&AgentEvent::Notice { text: "Resposta interrompida.".into() });
            Ok(false)
        }
    };
    if let Err(e) = &done {
        // Quem só acompanha não recebe a resposta do comando.
        run.add(&AgentEvent::Notice {
            text: e.message.clone(),
        });
    }
    // Quem cancelou já sabe: o aviso é para o que terminou sozinho.
    if !matches!(done, Ok(false)) {
        state.runs.finish(&channel_id, &text, done.is_ok());
    }
    drop(guard);
    next(app.clone(), channel_id);
    done
}

async fn prepare(
    app: &AppHandle,
    run: &Arc<Run>,
    channel_id: &str,
    generated: Option<bool>,
    on_event: Option<Channel<AgentEvent>>,
) -> CmdResult<Agent> {
    let state = app.state::<AppState>();
    let choice = with_store(&state, "send_message", |s| {
        models::chosen_model(s, models::Role::Agent)
    })?
    .ok_or_else(no_model)?;
    let autonomous = with_store(&state, "send_message", |s| autonomy(s))?;
    let vision = with_store(&state, "send_message", |s| {
        models::chosen_model(s, models::Role::Vision)
    })?;
    let vision = match vision {
        Some(c) => Some(models::connect(&state, c.provider).await?.open(&c.model)?),
        None => None,
    };
    let mut studio = crate::production::studio(app, &state, channel_id)?;
    if generated == Some(false) {
        studio.generator = None;
    }
    let model = models::connect(&state, choice.provider)
        .await?
        .open(&choice.model)?;
    tracing::info!(
        channel = channel_id,
        provider = choice.provider.id(),
        model = choice.model,
        "agente iniciado"
    );
    let log = run.clone();
    Ok(Agent::new(
        // Conexão própria: uma resposta longa não bloqueia o resto do aplicativo.
        Store::open(&database_path(app)?)?,
        crate::skills::factory(app)?,
        crate::editorial::research()?,
        model,
        Arc::new(AskUser {
            pending: state.runs.pending.clone(),
        }),
        Arc::new(move |event| {
            log.add(&event);
            if let Some(Err(e)) = on_event.as_ref().map(|c| c.send(event)) {
                tracing::warn!("evento do agente não entregue: {e}");
            }
        }),
    )
    .with_autonomy(autonomous)
    .with_vision(vision)
    .with_studio(studio))
}

#[tauri::command]
pub fn cancel_message(state: State<AppState>, channel_id: String) {
    let active = state.runs.active.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(run) = active.get(&channel_id) {
        run.cancel.notify_one();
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
