use crate::{
    account::{Access, KeySource, OpencodeAccount},
    chat::{ChatModel, SdkModel},
    claude_code::{self, ClaudeCode},
    ModelError,
};
use opencode_ai::providers::{anthropic::Anthropic, openai_compatible::OpenAiCompatible};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    sync::{Arc, Once},
    time::Duration,
};

/// O OpenCode Go pede que cada programa se identifique.
pub(crate) const USER_AGENT: &str = concat!("vortex-studio/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    /// Modelo baixado e aberto pelo próprio Vortex.
    Local,
    Ollama,
    #[serde(rename = "llama.cpp")]
    LlamaCpp,
    /// Assinatura do Claude, pelo Claude Code do usuário.
    ClaudeCode,
    #[serde(rename = "chatgpt")]
    ChatGpt,
    /// Assinatura OpenCode Go.
    OpencodeGo,
    /// API da Anthropic, paga por uso.
    Anthropic,
}

impl ProviderKind {
    /// Os que o usuário conecta. O `Local` tem uma tela só dele.
    pub const ALL: [Self; 6] = [
        Self::ChatGpt,
        Self::ClaudeCode,
        Self::OpencodeGo,
        Self::Ollama,
        Self::LlamaCpp,
        Self::Anthropic,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Ollama => "ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::ClaudeCode => "claude-code",
            Self::ChatGpt => "chatgpt",
            Self::Anthropic => "anthropic",
            Self::OpencodeGo => "opencode-go",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "IA neste computador",
            Self::Ollama => "Ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::ClaudeCode => "Claude pela assinatura",
            Self::ChatGpt => "OpenAI · ChatGPT",
            Self::Anthropic => "Claude pela API",
            Self::OpencodeGo => "OpenCode Go",
        }
    }

    /// Provedores na nuvem usam chave e endereço fixo; os locais, o contrário.
    /// Assim uma chave nunca é enviada a um endereço digitado.
    pub fn needs_key(self) -> bool {
        matches!(self, Self::Anthropic | Self::OpencodeGo)
    }

    /// Usa um programa do usuário, que cuida do próprio login.
    pub fn uses_program(self) -> bool {
        self == Self::ClaudeCode
    }

    pub fn default_url(self) -> &'static str {
        match self {
            Self::Ollama => "http://127.0.0.1:11434",
            Self::LlamaCpp => "http://127.0.0.1:8080",
            Self::Anthropic => "https://api.anthropic.com",
            Self::ChatGpt => "https://api.openai.com/v1",
            // Só este endereço usa a assinatura. O /inference/openai cobra por uso.
            Self::OpencodeGo => "https://opencode.ai/inference/go",
            Self::ClaudeCode | Self::Local => "",
        }
    }
}

/// Dados para conectar a um provedor. Não implementa `Debug` para que a chave
/// não chegue aos registros por engano.
#[derive(Clone)]
pub struct Connection {
    kind: ProviderKind,
    pub(crate) base_url: String,
    api_key: Option<String>,
    /// Login na conta, no lugar da chave.
    account: Option<Arc<OpencodeAccount>>,
    chatgpt: Option<Arc<crate::ChatGptAccount>>,
}

impl Connection {
    /// `base_url` só vale para provedores locais; vazio usa o endereço padrão.
    pub fn new(
        kind: ProviderKind,
        base_url: Option<&str>,
        api_key: Option<String>,
    ) -> Result<Self, ModelError> {
        if kind == ProviderKind::ChatGpt {
            return Err(crate::chatgpt::login_required());
        }
        if kind.needs_key() && api_key.as_deref().is_none_or(|k| k.trim().is_empty()) {
            return Err(ModelError::new(
                "missing_key",
                format!("Salve a chave de API de {} em Modelos de IA.", kind.name()),
            ));
        }
        let base_url = match base_url.map(str::trim).filter(|u| !u.is_empty()) {
            Some(url) if !kind.needs_key() => normalize_url(url)?,
            _ => kind.default_url().to_string(),
        };
        Ok(Self {
            kind,
            base_url,
            api_key: api_key.map(|k| k.trim().to_string()),
            account: None,
            chatgpt: None,
        })
    }

    /// Servidor aberto pelo Vortex neste computador, com uma senha que muda a cada vez.
    pub fn local(base_url: String, key: String) -> Self {
        Self {
            kind: ProviderKind::Local,
            base_url,
            api_key: Some(key),
            account: None,
            chatgpt: None,
        }
    }

    /// OpenCode Go com o login feito no navegador.
    pub fn with_account(account: Arc<OpencodeAccount>) -> Self {
        let kind = ProviderKind::OpencodeGo;
        Self {
            kind,
            base_url: kind.default_url().into(),
            api_key: None,
            account: Some(account),
            chatgpt: None,
        }
    }

    pub fn with_chatgpt(account: Arc<crate::ChatGptAccount>) -> Self {
        let kind = ProviderKind::ChatGpt;
        Self {
            kind,
            base_url: kind.default_url().into(),
            api_key: None,
            account: None,
            chatgpt: Some(account),
        }
    }

    /// Acesso atual da conta, renovado se preciso. `None` se a conexão usa chave.
    pub(crate) async fn access(&self) -> Result<Option<Access>, ModelError> {
        match &self.account {
            Some(account) => account.key().await.map(Some),
            None => Ok(None),
        }
    }

    pub fn kind(&self) -> ProviderKind {
        self.kind
    }

    /// Modelos disponíveis agora. Também serve como teste de conexão.
    pub async fn list_models(&self) -> Result<Vec<String>, ModelError> {
        if let Some(account) = &self.chatgpt {
            return Ok(account
                .models()
                .await?
                .into_iter()
                .map(|(id, _)| id)
                .collect());
        }
        if self.kind == ProviderKind::ClaudeCode {
            return claude_code::list_models().await;
        }
        let (path, list, field) = match self.kind {
            ProviderKind::Ollama => ("/api/tags", "models", "name"),
            ProviderKind::Anthropic => ("/v1/models?limit=1000", "data", "id"),
            _ => ("/v1/models", "data", "id"),
        };
        let body = self.get(path).await?;
        let items = body.get(list).and_then(Value::as_array).ok_or_else(|| {
            ModelError::new(
                "invalid_response",
                format!(
                    "{} respondeu em um formato inesperado. Confira o endereço.",
                    self.kind.name()
                ),
            )
        })?;
        let mut models: Vec<String> = items
            .iter()
            .filter(|m| self.kind != ProviderKind::OpencodeGo || served_by_go(m))
            .filter_map(|m| m.get(field)?.as_str().map(String::from))
            .collect();
        models.sort();
        Ok(models)
    }

    pub fn open(&self, model: &str) -> Result<Box<dyn ChatModel>, ModelError> {
        init_tls();
        let model = match self.kind {
            ProviderKind::Ollama | ProviderKind::LlamaCpp => {
                OpenAiCompatible::with_id(self.kind.id(), format!("{}/v1", self.base_url))
                    .model(model)
            }
            ProviderKind::Local => {
                OpenAiCompatible::with_id(self.kind.id(), format!("{}/v1", self.base_url))
                    .api_key(self.key())
                    .model(model)
            }
            ProviderKind::Anthropic => Anthropic::from_env().api_key(self.key()).model(model),
            ProviderKind::OpencodeGo => {
                let url = format!("{}/openai/v1", self.base_url);
                OpenAiCompatible::with_id(self.kind.id(), url)
                    .api_key(self.key())
                    .header("user-agent", USER_AGENT)
                    .model(model)
            }
            ProviderKind::ClaudeCode => return Ok(Box::new(ClaudeCode::new(model))),
            ProviderKind::ChatGpt => {
                return Ok(Box::new(crate::chatgpt::ChatGptModel::new(
                    self.chatgpt
                        .clone()
                        .ok_or_else(crate::chatgpt::login_required)?,
                    model,
                )))
            }
        };
        Ok(Box::new(SdkModel::new(self.clone(), model)?))
    }

    /// Tamanho do contexto em tokens. Nos locais, pergunta ao servidor: o
    /// Ollama corta o começo do pedido, sem avisar, quando ele não cabe.
    pub(crate) async fn context_tokens(&self, model: &str) -> usize {
        const LOCAL_DEFAULT: u64 = 4096;
        let reported = match self.kind {
            ProviderKind::Ollama => self.get("/api/ps").await.ok().and_then(|b| {
                b.get("models")?
                    .as_array()?
                    .iter()
                    .find(|m| m.get("name").and_then(Value::as_str) == Some(model))?
                    .get("context_length")?
                    .as_u64()
            }),
            ProviderKind::LlamaCpp | ProviderKind::Local => self
                .get("/props")
                .await
                .ok()
                .and_then(|b| b.pointer("/default_generation_settings/n_ctx")?.as_u64()),
            _ => return 120_000,
        };
        reported.filter(|n| *n > 0).unwrap_or(LOCAL_DEFAULT) as usize
    }

    fn key(&self) -> String {
        self.api_key.clone().unwrap_or_default()
    }

    async fn get(&self, path: &str) -> Result<Value, ModelError> {
        let access = self.access().await?;
        let http = http()?;
        let mut request = http.get(format!("{}{path}", self.base_url));
        request = match self.kind {
            ProviderKind::Anthropic => request
                .header("x-api-key", self.key())
                .header("anthropic-version", "2023-06-01"),
            ProviderKind::OpencodeGo => request
                .bearer_auth(access.map_or_else(|| self.key(), |a| a.token))
                .header("user-agent", USER_AGENT),
            ProviderKind::Local => request.bearer_auth(self.key()),
            _ => request,
        };
        let response = request.send().await.map_err(|_| self.unreachable())?;
        match response.status().as_u16() {
            200..=299 => response.json().await.map_err(|_| {
                ModelError::new(
                    "invalid_response",
                    format!(
                        "{} respondeu em um formato inesperado. Confira o endereço.",
                        self.kind.name()
                    ),
                )
            }),
            401 | 403 => Err(self.bad_key()),
            status => Err(ModelError::new(
                "provider",
                format!("{} respondeu com o erro {status}.", self.kind.name()),
            )),
        }
    }

    pub(crate) fn unreachable(&self) -> ModelError {
        if self.kind == ProviderKind::Local {
            return ModelError::new(
                "unreachable",
                "A IA deste computador parou. Pode ter faltado memória: feche outros programas, ou use um modelo menor em Modelos de IA.",
            );
        }
        let hint = if self.kind.needs_key() {
            "Verifique sua conexão com a internet."
        } else {
            "Confira se o programa está aberto e se o endereço está certo."
        };
        ModelError::new(
            "unreachable",
            format!(
                "Não foi possível conectar a {} em {}. {hint}",
                self.kind.name(),
                self.base_url
            ),
        )
    }

    pub(crate) fn bad_key(&self) -> ModelError {
        ModelError::new(
            "authentication",
            format!(
                "{} recusou o acesso. Confira o acesso em Modelos de IA.",
                self.kind.name()
            ),
        )
    }
}

/// O Go também lista modelos de decisão e de busca, que não conversam, e os
/// gratuitos, que só funcionam dentro do OpenCode.
fn served_by_go(model: &Value) -> bool {
    let id = model["id"].as_str().unwrap_or_default();
    model["type"].as_str().is_none_or(|t| t == "chat") && !id.ends_with("-free")
}

/// Aceita `http(s)://host[:porta]`, com ou sem `/v1` no fim.
fn normalize_url(url: &str) -> Result<String, ModelError> {
    let invalid = || {
        ModelError::new(
            "invalid",
            "Informe um endereço como http://127.0.0.1:11434.",
        )
    };
    let parsed = reqwest::Url::parse(url).map_err(|_| invalid())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || parsed.query().is_some()
        || !parsed.username().is_empty()
    {
        return Err(invalid());
    }
    let url = parsed.as_str().trim_end_matches('/');
    Ok(url.strip_suffix("/v1").unwrap_or(url).to_string())
}

pub(crate) fn http() -> Result<reqwest::Client, ModelError> {
    init_tls();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        // Um redirecionamento levaria a chave para outro endereço.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ModelError::new("internal", e.to_string()))
}

pub(crate) fn init_tls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // O aviso de obsolescência trata de algoritmos pós-quânticos; `ring` é o
        // provedor que o opencode-ai usa e evita compilar um segundo.
        // Falha só se outro módulo já tiver escolhido o provedor, o que também serve.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_normalized() {
        let ok = |u| normalize_url(u).unwrap();
        assert_eq!(ok("http://localhost:11434/"), "http://localhost:11434");
        assert_eq!(ok("http://localhost:8080/v1/"), "http://localhost:8080");
        assert_eq!(ok("https://casa.lan/llm/v1"), "https://casa.lan/llm");
        for bad in ["localhost:11434", "file:///etc", "", "http://a:b@c"] {
            assert!(normalize_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn go_lists_only_models_that_can_chat() {
        let served = |id, kind| served_by_go(&serde_json::json!({ "id": id, "type": kind }));
        assert!(served("glm-5.4", "chat"));
        assert!(!served("jev-1.16", "decision"));
        assert!(!served("subq-savant-1.4-free", "chat"));
    }

    #[test]
    fn keys_only_go_to_the_official_address() {
        let c = Connection::new(
            ProviderKind::Anthropic,
            Some("http://malicioso.example"),
            Some("k".into()),
        )
        .unwrap();
        assert_eq!(c.base_url, "https://api.anthropic.com");
        let missing = Connection::new(ProviderKind::OpencodeGo, None, Some(" ".into()));
        assert_eq!(missing.err().unwrap().code, "missing_key");
        let go = Connection::new(ProviderKind::OpencodeGo, None, Some("k".into())).unwrap();
        assert!(go.base_url.ends_with("/inference/go"), "cobraria por uso");
    }

    #[tokio::test]
    async fn go_uses_the_subscription_address_and_identifies_itself() {
        use crate::{ChatMessage, StepRequest};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut data = vec![0; 65536];
            let n = socket.read(&mut data).await.unwrap();
            let chunk = r#"{"id":"x","object":"chat.completion.chunk","model":"m","choices":[{"index":0,"delta":{"content":"oi"},"finish_reason":"stop"}]}"#;
            let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
            let head =
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
            socket
                .write_all(format!("{head}{body}").as_bytes())
                .await
                .unwrap();
            String::from_utf8_lossy(&data[..n]).to_lowercase()
        });
        let mut go =
            Connection::new(ProviderKind::OpencodeGo, None, Some("oc_teste".into())).unwrap();
        go.base_url = format!("http://{address}");
        let request = StepRequest {
            conversation: "c1",
            system: "s",
            messages: &[ChatMessage::User { text: "oi".into() }],
            tools: &[],
        };
        let output = go
            .open("glm-5.4")
            .unwrap()
            .step(request, std::sync::Arc::new(|_| {}))
            .await
            .unwrap();
        assert_eq!(output.turn.text, "oi");
        let sent = server.await.unwrap();
        for part in [
            "post /openai/v1/chat/completions",
            "x-opencode-session: ses_c1",
            "user-agent: vortex-studio/",
            "bearer oc_teste",
        ] {
            assert!(sent.contains(part), "{part}: {sent}");
        }
    }
}
