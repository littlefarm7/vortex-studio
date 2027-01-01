//! Provedores de IA: endereço no SQLite, chave no cofre do sistema.
//! A chave nunca volta para a interface.

use crate::{
    commands::{internal, with_store, CmdResult, CommandError},
    production::{reporter, Step},
    AppState,
};
use serde::{Deserialize, Serialize};
use tauri::{ipc::Channel, AppHandle, Manager, State};
use vortex_local_ai::{LocalAi, Status};
use vortex_model_router::{
    ChatGptAccount, ChatGptProfile, ChatGptStore, ChatModel, Connection, LoginRequest, LoginStore,
    ModelError, OpencodeAccount, ProviderKind,
};
use vortex_storage::Store;

const AGENT_MODEL: &str = "agent.model";
const VISION_MODEL: &str = "vision.model";
const VAULT_SERVICE: &str = "studio.vortex.desktop";

impl From<ModelError> for CommandError {
    fn from(e: ModelError) -> Self {
        Self {
            code: e.code,
            message: e.message,
        }
    }
}

#[derive(Serialize)]
pub struct Provider {
    kind: ProviderKind,
    name: &'static str,
    needs_key: bool,
    /// Usa um programa que cuida do próprio login: não há endereço nem chave.
    uses_program: bool,
    base_url: String,
    has_key: bool,
    /// Conta conectada pelo navegador.
    signed_in: bool,
    chatgpt: Option<ChatGptProfile>,
    /// Motivo de o cofre do sistema não estar acessível, se for o caso.
    vault_error: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AgentModel {
    pub provider: ProviderKind,
    pub model: String,
}

fn url_setting(kind: ProviderKind) -> String {
    format!("provider.{}.url", kind.id())
}

fn vault_entry(name: &str) -> CmdResult<keyring::Entry> {
    keyring::Entry::new(VAULT_SERVICE, name).map_err(vault_failure)
}

fn vault_failure(e: keyring::Error) -> CommandError {
    tracing::warn!("cofre do sistema indisponível: {e}");
    CommandError {
        code: "vault",
        message: "O cofre de senhas do sistema não está disponível. No Linux, instale e desbloqueie o GNOME Keyring ou o KWallet.".into(),
    }
}

pub(crate) fn read_secret(name: &str) -> CmdResult<Option<String>> {
    match vault_entry(name)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(vault_failure(e)),
    }
}

pub(crate) fn save_secret(name: &str, value: &str) -> CmdResult<()> {
    vault_entry(name)?
        .set_password(value.trim())
        .map_err(vault_failure)
}

pub(crate) fn remove_secret(name: &str) -> CmdResult<()> {
    match vault_entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(vault_failure(e)),
    }
}

fn read_key(kind: ProviderKind) -> CmdResult<Option<String>> {
    if kind.needs_key() {
        read_secret(kind.id())
    } else {
        Ok(None)
    }
}

/// Login do OpenCode no cofre do sistema.
struct Vault;

impl ChatGptStore for Vault {
    fn read(&self, name: &str) -> Result<Option<String>, ModelError> {
        read_secret(name).map_err(|e| ModelError::new("vault", e.message))
    }

    fn write(&self, name: &str, value: Option<&str>) -> Result<(), ModelError> {
        match value {
            Some(value) => save_secret(name, value),
            None => remove_secret(name),
        }
        .map_err(|e| ModelError::new("vault", e.message))
    }
}

pub(crate) fn chatgpt_account() -> ChatGptAccount {
    ChatGptAccount::new(Box::new(Vault))
}

const OPENCODE_LOGIN: &str = "opencode-go.login";

impl LoginStore for Vault {
    fn load(&self) -> Option<String> {
        read_secret(OPENCODE_LOGIN).ok().flatten()
    }

    fn save(&self, value: Option<&str>) -> bool {
        match value {
            Some(value) => save_secret(OPENCODE_LOGIN, value).is_ok(),
            None => remove_secret(OPENCODE_LOGIN).is_ok(),
        }
    }
}

pub(crate) fn opencode_account() -> OpencodeAccount {
    OpencodeAccount::new(Box::new(Vault))
}

pub(crate) async fn connect(state: &AppState, kind: ProviderKind) -> CmdResult<Connection> {
    if kind == ProviderKind::ChatGpt {
        return Ok(Connection::with_chatgpt(state.chatgpt.clone()));
    }
    if kind == ProviderKind::OpencodeGo && state.opencode.signed_in().await {
        return Ok(Connection::with_account(state.opencode.clone()));
    }
    let url = with_store(state, "connect", |s| Ok(s.setting(&url_setting(kind))?))?;
    let key = read_key(kind)?;
    Ok(Connection::new(kind, url.as_deref(), key)?)
}

/// Abre o modelo escolhido. O deste computador é ligado aqui, se preciso.
pub(crate) async fn open(
    app: &AppHandle,
    state: &AppState,
    choice: &AgentModel,
) -> CmdResult<Box<dyn ChatModel>> {
    let connection = if choice.provider == ProviderKind::Local {
        let served = local_ai(app)?.serve(&choice.model).await?;
        Connection::local(served.url, served.key)
    } else {
        connect(state, choice.provider).await?
    };
    Ok(connection.open(&choice.model)?)
}

fn local_ai(app: &AppHandle) -> CmdResult<LocalAi> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| internal(e.to_string()))?;
    Ok(LocalAi::new(dir.join("ia-local")))
}

/// O computador, os modelos abertos que cabem nele e os que já foram baixados.
#[tauri::command]
pub async fn local_ai_status(app: AppHandle) -> CmdResult<Status> {
    Ok(local_ai(&app)?.status().await)
}

/// Baixa, testa e passa a usar. `cancel_production("local-ai")` interrompe.
#[tauri::command]
pub async fn install_local_ai(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    let ai = local_ai(&app)?;
    let progress = reporter(on_step);
    state
        .jobs
        .run("local-ai", ai.install(&id, &progress))
        .await?;
    use_local_ai(state, id)
}

/// O mesmo modelo conversa e vê os quadros: dois juntos não caberiam na memória.
#[tauri::command(async)]
pub fn use_local_ai(state: State<AppState>, id: String) -> CmdResult<()> {
    let choice = AgentModel {
        provider: ProviderKind::Local,
        model: id,
    };
    let json = serde_json::to_string(&choice).map_err(|e| internal(e.to_string()))?;
    with_store(&state, "use_local_ai", |s| {
        s.set_setting(AGENT_MODEL, Some(&json))?;
        Ok(s.set_setting(VISION_MODEL, None)?)
    })
}

/// Apaga do disco. Se estava em uso, o assistente fica sem modelo.
#[tauri::command(async)]
pub fn remove_local_ai(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    if state.jobs.running("local-ai") {
        return Err(internal("Espere o download terminar ou pare-o antes."));
    }
    local_ai(&app)?.remove(&id)?;
    with_store(&state, "remove_local_ai", |s| {
        for role in [Role::Agent, Role::Vision] {
            let used = chosen_model(s, role)?
                .is_some_and(|c| c.provider == ProviderKind::Local && c.model == id);
            if used {
                s.set_setting(role.setting(), None)?;
            }
        }
        Ok(())
    })
}

/// Para que o modelo é usado.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Agent,
    /// Descreve imagens. Sem escolha, o modelo do agente é usado.
    Vision,
}

impl Role {
    fn setting(self) -> &'static str {
        match self {
            Self::Agent => AGENT_MODEL,
            Self::Vision => VISION_MODEL,
        }
    }
}

pub(crate) fn chosen_model(store: &Store, role: Role) -> CmdResult<Option<AgentModel>> {
    store
        .setting(role.setting())?
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|e| internal(format!("A escolha de modelo salva é inválida: {e}")))
}

#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> CmdResult<Vec<Provider>> {
    let signed_in = state.opencode.signed_in().await;
    ProviderKind::ALL
        .into_iter()
        .map(|kind| {
            let url = with_store(&state, "list_providers", |s| {
                Ok(s.setting(&url_setting(kind))?)
            })?;
            let key = read_key(kind);
            let profile = (kind == ProviderKind::ChatGpt)
                .then(|| state.chatgpt.profile())
                .transpose();
            let vault_error = profile
                .as_ref()
                .err()
                .map(|e| e.message.clone())
                .or_else(|| key.as_ref().err().map(|e| e.message.clone()));
            let chatgpt = profile.ok().flatten();
            Ok(Provider {
                kind,
                name: kind.name(),
                needs_key: kind.needs_key(),
                uses_program: kind.uses_program(),
                base_url: url.unwrap_or_else(|| kind.default_url().into()),
                has_key: matches!(key, Ok(Some(_))),
                signed_in: (signed_in && kind == ProviderKind::OpencodeGo)
                    || chatgpt.as_ref().is_some_and(|p| p.active.is_some()),
                chatgpt,
                vault_error,
            })
        })
        .collect()
}

/// Abre o navegador e espera a confirmação. Devolve `false` se o login não pôde ser
/// guardado e vale só até o aplicativo fechar. `cancel_production` interrompe.
#[tauri::command]
pub async fn opencode_sign_in(
    app: AppHandle,
    state: State<'_, AppState>,
    on_request: Channel<LoginRequest>,
) -> CmdResult<bool> {
    let show = move |request: LoginRequest| {
        // O endereço também aparece na tela, para o caso de o navegador não abrir.
        if let Err(e) = crate::commands::open_target(&app, &request.url) {
            tracing::warn!("navegador não abriu: {e}");
        }
        let _ = on_request.send(request);
    };
    state
        .jobs
        .run("opencode-login", state.opencode.sign_in(show))
        .await
}

#[tauri::command]
pub async fn chatgpt_sign_in(
    app: AppHandle,
    state: State<'_, AppState>,
    index: Option<usize>,
) -> CmdResult<()> {
    state
        .jobs
        .run(
            "chatgpt-login",
            state
                .chatgpt
                .sign_in(index, |url| crate::commands::open_target(&app, url).is_ok()),
        )
        .await
}

#[tauri::command]
pub async fn chatgpt_sign_out(state: State<'_, AppState>) -> CmdResult<bool> {
    let revoked = state.chatgpt.sign_out().await?;
    with_store(&state, "chatgpt_sign_out", |s| {
        for role in [Role::Agent, Role::Vision] {
            if chosen_model(s, role)?.is_some_and(|c| c.provider == ProviderKind::ChatGpt) {
                s.set_setting(role.setting(), None)?;
            }
        }
        Ok(revoked)
    })
}

#[tauri::command]
pub async fn chatgpt_models(state: State<'_, AppState>) -> CmdResult<Vec<(String, String)>> {
    Ok(state.chatgpt.models().await?)
}

#[tauri::command]
pub fn chatgpt_usage(app: AppHandle) -> CmdResult<()> {
    crate::commands::open_target(&app, "https://chatgpt.com/settings/usage").map_err(internal)
}

/// Abre o login do Claude Code e espera o usuário concluir no navegador.
#[tauri::command]
pub async fn claude_sign_in(state: State<'_, AppState>) -> CmdResult<()> {
    state
        .jobs
        .run("claude-login", vortex_model_router::claude_code_sign_in())
        .await
}

#[tauri::command]
pub async fn opencode_sign_out(state: State<'_, AppState>) -> CmdResult<()> {
    state.opencode.sign_out().await;
    Ok(())
}

/// Endereço vazio volta ao padrão.
#[tauri::command(async)]
pub fn save_provider_url(state: State<AppState>, kind: ProviderKind, url: String) -> CmdResult<()> {
    if kind.needs_key() || kind.uses_program() || kind == ProviderKind::ChatGpt {
        return Err(internal("O endereço deste provedor é fixo."));
    }
    let url = url.trim();
    Connection::new(kind, Some(url), None)?;
    with_store(&state, "save_provider_url", |s| {
        Ok(s.set_setting(&url_setting(kind), (!url.is_empty()).then_some(url))?)
    })
}

#[tauri::command(async)]
pub fn save_provider_key(kind: ProviderKind, key: String) -> CmdResult<()> {
    if !kind.needs_key() {
        return Err(internal("Este provedor não aceita chave."));
    }
    // Também recusa chave vazia.
    Connection::new(kind, None, Some(key.clone()))?;
    save_secret(kind.id(), &key)
}

#[tauri::command(async)]
pub fn remove_provider_key(kind: ProviderKind) -> CmdResult<()> {
    remove_secret(kind.id())
}

/// Consulta o provedor agora. É o teste de conexão da interface.
#[tauri::command]
pub async fn list_models(state: State<'_, AppState>, kind: ProviderKind) -> CmdResult<Vec<String>> {
    let connection = connect(&state, kind).await?;
    connection.list_models().await.map_err(|e| {
        tracing::warn!(provider = kind.id(), code = e.code, "{}", e.message);
        e.into()
    })
}

#[tauri::command(async)]
pub fn get_model(state: State<AppState>, role: Role) -> CmdResult<Option<AgentModel>> {
    with_store(&state, "get_model", |s| chosen_model(s, role))
}

/// Escolha nula remove a preferência.
#[tauri::command(async)]
pub fn set_model(state: State<AppState>, role: Role, choice: Option<AgentModel>) -> CmdResult<()> {
    let json = choice
        .map(|c| serde_json::to_string(&c))
        .transpose()
        .map_err(|e| internal(e.to_string()))?;
    with_store(&state, "set_model", |s| {
        Ok(s.set_setting(role.setting(), json.as_deref())?)
    })
}
