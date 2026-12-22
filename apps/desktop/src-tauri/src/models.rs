//! Provedores de IA: endereço no SQLite, chave no cofre do sistema.
//! A chave nunca volta para a interface.

use crate::{
    commands::{internal, with_store, CmdResult, CommandError},
    AppState,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use vortex_model_router::{Connection, ModelError, ProviderKind};
use vortex_storage::Store;

const AGENT_MODEL: &str = "agent.model";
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
    base_url: String,
    has_key: bool,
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

fn vault_entry(kind: ProviderKind) -> CmdResult<keyring::Entry> {
    keyring::Entry::new(VAULT_SERVICE, kind.id()).map_err(vault_failure)
}

fn vault_failure(e: keyring::Error) -> CommandError {
    tracing::warn!("cofre do sistema indisponível: {e}");
    CommandError {
        code: "vault",
        message: "O cofre de senhas do sistema não está disponível. No Linux, instale e desbloqueie o GNOME Keyring ou o KWallet.".into(),
    }
}

fn read_key(kind: ProviderKind) -> CmdResult<Option<String>> {
    if !kind.needs_key() {
        return Ok(None);
    }
    match vault_entry(kind)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(vault_failure(e)),
    }
}

pub(crate) fn connect(state: &AppState, kind: ProviderKind) -> CmdResult<Connection> {
    let url = with_store(state, "connect", |s| Ok(s.setting(&url_setting(kind))?))?;
    let key = read_key(kind)?;
    Ok(Connection::new(kind, url.as_deref(), key)?)
}

pub(crate) fn chosen_model(store: &Store) -> CmdResult<Option<AgentModel>> {
    store
        .setting(AGENT_MODEL)?
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|e| internal(format!("A escolha de modelo salva é inválida: {e}")))
}

#[tauri::command(async)]
pub fn list_providers(state: State<AppState>) -> CmdResult<Vec<Provider>> {
    ProviderKind::ALL
        .into_iter()
        .map(|kind| {
            let url = with_store(&state, "list_providers", |s| {
                Ok(s.setting(&url_setting(kind))?)
            })?;
            let key = read_key(kind);
            Ok(Provider {
                kind,
                name: kind.name(),
                needs_key: kind.needs_key(),
                base_url: url.unwrap_or_else(|| kind.default_url().into()),
                has_key: matches!(key, Ok(Some(_))),
                vault_error: key.err().map(|e| e.message),
            })
        })
        .collect()
}

/// Endereço vazio volta ao padrão.
#[tauri::command(async)]
pub fn save_provider_url(state: State<AppState>, kind: ProviderKind, url: String) -> CmdResult<()> {
    if kind.needs_key() {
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
    // Também recusa chave vazia.
    Connection::new(kind, None, Some(key.clone()))?;
    vault_entry(kind)?
        .set_password(key.trim())
        .map_err(vault_failure)
}

#[tauri::command(async)]
pub fn remove_provider_key(kind: ProviderKind) -> CmdResult<()> {
    match vault_entry(kind)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(vault_failure(e)),
    }
}

/// Consulta o provedor agora. É o teste de conexão da interface.
#[tauri::command]
pub async fn list_models(state: State<'_, AppState>, kind: ProviderKind) -> CmdResult<Vec<String>> {
    let connection = connect(&state, kind)?;
    connection.list_models().await.map_err(|e| {
        tracing::warn!(provider = kind.id(), code = e.code, "{}", e.message);
        e.into()
    })
}

#[tauri::command(async)]
pub fn get_agent_model(state: State<AppState>) -> CmdResult<Option<AgentModel>> {
    with_store(&state, "get_agent_model", |s| chosen_model(s))
}

#[tauri::command(async)]
pub fn set_agent_model(state: State<AppState>, choice: AgentModel) -> CmdResult<()> {
    let json = serde_json::to_string(&choice).map_err(|e| internal(e.to_string()))?;
    with_store(&state, "set_agent_model", |s| {
        Ok(s.set_setting(AGENT_MODEL, Some(&json))?)
    })
}
