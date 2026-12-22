use crate::{
    chat::{ChatModel, SdkModel},
    ModelError,
};
use opencode_ai::providers::{
    anthropic::Anthropic, openai_compatible::OpenAiCompatible, opencode::OpenCode,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{sync::Once, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    Ollama,
    #[serde(rename = "llama.cpp")]
    LlamaCpp,
    Anthropic,
    OpencodeGo,
}

impl ProviderKind {
    pub const ALL: [Self; 4] = [
        Self::Ollama,
        Self::LlamaCpp,
        Self::Anthropic,
        Self::OpencodeGo,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::Anthropic => "anthropic",
            Self::OpencodeGo => "opencode-go",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::Anthropic => "Claude",
            Self::OpencodeGo => "OpenCode Go",
        }
    }

    /// Provedores na nuvem usam chave e endereço fixo; os locais, o contrário.
    /// Assim uma chave nunca é enviada a um endereço digitado.
    pub fn needs_key(self) -> bool {
        matches!(self, Self::Anthropic | Self::OpencodeGo)
    }

    pub fn default_url(self) -> &'static str {
        match self {
            Self::Ollama => "http://127.0.0.1:11434",
            Self::LlamaCpp => "http://127.0.0.1:8080",
            Self::Anthropic => "https://api.anthropic.com",
            Self::OpencodeGo => "https://opencode.ai/inference/openai",
        }
    }
}

/// Dados para conectar a um provedor. Não implementa `Debug` para que a chave
/// não chegue aos registros por engano.
#[derive(Clone)]
pub struct Connection {
    kind: ProviderKind,
    base_url: String,
    api_key: Option<String>,
}

impl Connection {
    /// `base_url` só vale para provedores locais; vazio usa o endereço padrão.
    pub fn new(
        kind: ProviderKind,
        base_url: Option<&str>,
        api_key: Option<String>,
    ) -> Result<Self, ModelError> {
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
        })
    }

    pub fn kind(&self) -> ProviderKind {
        self.kind
    }

    /// Modelos disponíveis agora. Também serve como teste de conexão.
    pub async fn list_models(&self) -> Result<Vec<String>, ModelError> {
        let (path, list, field) = match self.kind {
            ProviderKind::Ollama => ("/api/tags", "models", "name"),
            ProviderKind::Anthropic => ("/v1/models?limit=1000", "data", "id"),
            ProviderKind::LlamaCpp | ProviderKind::OpencodeGo => ("/v1/models", "data", "id"),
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
            ProviderKind::Anthropic => Anthropic::from_env().api_key(self.key()).model(model),
            ProviderKind::OpencodeGo => OpenCode::from_env().api_key(self.key()).model(model),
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
            ProviderKind::LlamaCpp => self
                .get("/props")
                .await
                .ok()
                .and_then(|b| b.pointer("/default_generation_settings/n_ctx")?.as_u64()),
            ProviderKind::Anthropic | ProviderKind::OpencodeGo => return 120_000,
        };
        reported.filter(|n| *n > 0).unwrap_or(LOCAL_DEFAULT) as usize
    }

    fn key(&self) -> String {
        self.api_key.clone().unwrap_or_default()
    }

    async fn get(&self, path: &str) -> Result<Value, ModelError> {
        init_tls();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            // Um redirecionamento levaria a chave para outro endereço.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| ModelError::new("internal", e.to_string()))?;
        let mut request = http.get(format!("{}{path}", self.base_url));
        request = match self.kind {
            ProviderKind::Anthropic => request
                .header("x-api-key", self.key())
                .header("anthropic-version", "2023-06-01"),
            ProviderKind::OpencodeGo => request.bearer_auth(self.key()),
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
                "{} recusou o acesso. Confira a chave de API em Modelos de IA.",
                self.kind.name()
            ),
        )
    }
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
    }
}
