//! Sign in with ChatGPT para aplicativos locais. Só o refresh token precisa
//! sobreviver ao encerramento; o token de acesso fica na memória do processo.
mod responses;
use crate::{provider::http, ModelError, ProviderKind};
use axum::{extract::Query, routing::get, Router};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
pub(crate) use responses::ChatGptModel;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{oneshot, Mutex},
    time::timeout,
};
use uuid::Uuid;

const AUTH: &str = "https://auth.openai.com";
const DYNAMIC: &str = "dynamic_agent_client";
const PLAN: &str = "chatgpt.tokens.use.direct";
const REGISTRY: &str = "chatgpt.accounts";
type Result<T> = std::result::Result<T, ModelError>;

pub trait ChatGptStore: Send + Sync {
    fn read(&self, name: &str) -> Result<Option<String>>;
    fn write(&self, name: &str, value: Option<&str>) -> Result<()>;
}

#[derive(Serialize, Deserialize, Clone)]
struct Registration {
    client: String,
    sub: String,
    email: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    host: String,
    accounts: Vec<Registration>,
    active: Option<usize>,
}

#[derive(Serialize)]
pub struct ChatGptProfile {
    pub labels: Vec<String>,
    pub active: Option<usize>,
}

struct Access {
    token: String,
    until: Instant,
}

pub struct ChatGptAccount {
    store: Box<dyn ChatGptStore>,
    access: Mutex<Option<Access>>,
    generation: AtomicUsize,
}

fn auth(message: &str) -> ModelError {
    ModelError::new("authentication", message)
}
pub(crate) fn login_required() -> ModelError {
    auth("Entre com o ChatGPT em Modelos de IA para usar o seu plano.")
}
fn network(_: reqwest::Error) -> ModelError {
    ModelError::new(
        "unreachable",
        "Não foi possível consultar a OpenAI. Confira a conexão e tente novamente.",
    )
}
fn invalid() -> ModelError {
    ModelError::new("invalid_response", "Resposta inesperada da OpenAI.")
}
fn resource() -> &'static str {
    ProviderKind::ChatGpt.default_url()
}

#[derive(Deserialize)]
struct Callback {
    state: String,
    code: Option<String>,
    client_id: Option<String>,
    error: Option<String>,
}

impl Callback {
    fn exchange(self, previous: Option<&Registration>) -> Result<(String, String)> {
        if self.error.is_some() {
            return Err(auth("O acesso ao plano ChatGPT não foi autorizado."));
        }
        let client = match (previous, self.client_id) {
            (Some(saved), id) if id.as_ref().is_none_or(|id| *id == saved.client) => {
                saved.client.clone()
            }
            (None, Some(id)) if !id.is_empty() && id != DYNAMIC => id,
            _ => {
                return Err(auth(
                    "Registro do ChatGPT ausente ou diferente da conta selecionada.",
                ))
            }
        };
        Ok((
            client,
            self.code.filter(|s| !s.is_empty()).ok_or_else(invalid)?,
        ))
    }
}

async fn callback(listener: TcpListener, state: String) -> Result<Callback> {
    let (tx, rx) = oneshot::channel();
    let tx = Arc::new(Mutex::new(Some(tx)));
    let router = Router::new().route(
        "/auth/callback",
        get(move |Query(q): Query<Callback>| async move {
            if q.state != state {
                return (axum::http::StatusCode::BAD_REQUEST, "Login inválido.");
            }
            if let Some(tx) = tx.lock().await.take() {
                let _ = tx.send(q);
            }
            (
                axum::http::StatusCode::OK,
                "Volte ao Vortex Studio para conferir o login. Pode fechar esta página.",
            )
        }),
    );
    // Cancelar o futuro também fecha a porta local.
    tokio::select! {
        _ = axum::serve(listener, router) => Err(invalid()),
        result = timeout(Duration::from_secs(300), rx) => result
            .map_err(|_| auth("Tempo de login esgotado. Tente novamente."))?
            .map_err(|_| invalid()),
    }
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
    scope: Option<String>,
    id_token: Option<String>,
}

async fn tokens(client: &str, params: &[(&str, &str)]) -> Result<Tokens> {
    let mut form = params.to_vec();
    form.extend([("client_id", client), ("resource", resource())]);
    let response = http()?
        .post(format!("{AUTH}/api/accounts/oauth/token"))
        .form(&form)
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        if response.status().is_client_error() {
            let body = response
                .json::<serde_json::Value>()
                .await
                .unwrap_or_default();
            let code = body["error"].as_str().or(body["error"]["code"].as_str());
            if matches!(
                code,
                Some(
                    "invalid_grant"
                        | "invalid_refresh_token"
                        | "token_expired"
                        | "refresh_token_expired"
                        | "refresh_token_invalidated"
                        | "refresh_token_reused"
                )
            ) {
                return Err(ModelError::new(
                    "expired",
                    "Entre novamente com sua conta ChatGPT.",
                ));
            }
            return Err(login_required());
        }
        return Err(if response.status().is_server_error() {
            ModelError::new("provider", "OpenAI indisponível. Tente de novo mais tarde.")
        } else {
            login_required()
        });
    }
    let data: Tokens = response.json().await.map_err(|_| invalid())?;
    if data.access_token.is_empty() || data.expires_in == 0 {
        return Err(invalid());
    }
    if data
        .scope
        .as_ref()
        .is_some_and(|s| !s.split_whitespace().any(|item| item == PLAN))
    {
        return Err(auth(
            "Autorize o uso do plano ChatGPT em uma conta elegível.",
        ));
    }
    Ok(data)
}

#[derive(Deserialize)]
struct Identity {
    sub: String,
    email: String,
    nonce: String,
}

async fn verify(jwt: &str, client: &str, nonce: &str) -> Result<Identity> {
    let bad = || auth("Não foi possível confirmar a identidade da conta ChatGPT.");
    let header = decode_header(jwt).map_err(|_| bad())?;
    let keys: JwkSet = http()?
        .get(format!("{AUTH}/.well-known/jwks.json"))
        .send()
        .await
        .map_err(network)?
        .json()
        .await
        .map_err(|_| bad())?;
    let jwk = keys.find(&header.kid.ok_or_else(bad)?).ok_or_else(bad)?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| bad())?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[AUTH]);
    validation.set_audience(&[client]);
    validation.set_required_spec_claims(&["iss", "aud", "exp", "sub"]);
    validation.leeway = 0;
    let identity = decode::<Identity>(jwt, &key, &validation)
        .map_err(|_| bad())?
        .claims;
    if identity.nonce != nonce || identity.sub.is_empty() {
        return Err(bad());
    }
    Ok(identity)
}

impl ChatGptAccount {
    pub fn new(store: Box<dyn ChatGptStore>) -> Self {
        Self {
            store,
            access: Mutex::new(None),
            generation: AtomicUsize::new(0),
        }
    }

    fn registry(&self) -> Result<Registry> {
        match self.store.read(REGISTRY)? {
            Some(json) => serde_json::from_str(&json)
                .map_err(|_| auth("Registro de contas ChatGPT inválido.")),
            None => Ok(Registry::default()),
        }
    }

    fn save(&self, registry: &Registry) -> Result<()> {
        self.store.write(
            REGISTRY,
            Some(&serde_json::to_string(registry).map_err(|_| invalid())?),
        )
    }

    pub fn profile(&self) -> Result<ChatGptProfile> {
        let registry = self.registry()?;
        Ok(ChatGptProfile {
            labels: registry
                .accounts
                .iter()
                .enumerate()
                .map(|(i, r)| format!("{} · {}", r.email, i + 1))
                .collect(),
            active: registry.active,
        })
    }

    pub async fn sign_in(
        &self,
        index: Option<usize>,
        open: impl FnOnce(&str) -> bool,
    ) -> Result<()> {
        let registry = {
            let _guard = self.access.lock().await;
            let mut registry = self.registry()?;
            if registry.host.is_empty() {
                registry.host = format!("urn:uuid:{}", Uuid::new_v4());
                self.save(&registry)?;
            }
            registry
        };
        let saved = index
            .map(|i| registry.accounts.get(i).ok_or_else(login_required))
            .transpose()?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| auth("Não foi possível abrir a porta local do login."))?;
        let redirect = format!(
            "http://{}/auth/callback",
            listener.local_addr().map_err(|_| invalid())?
        );
        let state = Uuid::new_v4().to_string();
        let nonce = Uuid::new_v4().to_string();
        let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = reqwest::Url::parse(&format!("{AUTH}/api/accounts/authorize"))
            .map_err(|_| invalid())?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", saved.map_or(DYNAMIC, |r| r.client.as_str())),
            ("ext_agent_host_id", &registry.host),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("resource", resource()),
            (
                "scope",
                "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
            ),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        if saved.is_none() {
            url.query_pairs_mut()
                .append_pair("agent_name_hint", "Vortex Studio");
        }
        if !open(url.as_str()) {
            return Err(auth(
                "Não foi possível abrir o navegador para entrar com o ChatGPT.",
            ));
        }
        let (client, code) = callback(listener, state).await?.exchange(saved)?;
        let data = tokens(
            &client,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("code_verifier", &verifier),
                ("redirect_uri", &redirect),
            ],
        )
        .await?;
        if data.scope.is_none() {
            return Err(auth("A OpenAI não confirmou o acesso ao plano."));
        }
        let identity = verify(
            data.id_token.as_deref().ok_or_else(invalid)?,
            &client,
            &nonce,
        )
        .await?;
        let mut access = self.access.lock().await;
        let mut registry = self.registry()?;
        let slot = registry
            .accounts
            .iter()
            .position(|r| r.client == client)
            .unwrap_or(registry.accounts.len());
        if registry
            .accounts
            .get(slot)
            .is_some_and(|r| r.sub != identity.sub)
        {
            return Err(auth("A conta ChatGPT não corresponde ao registro salvo."));
        }
        let registration = Registration {
            client,
            sub: identity.sub,
            email: identity.email,
        };
        if slot == registry.accounts.len() {
            registry.accounts.push(registration);
        } else {
            registry.accounts[slot] = registration;
        }
        registry.active = Some(slot);
        let refresh = data
            .refresh_token
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(invalid)?;
        self.store
            .write(&format!("chatgpt.refresh.{slot}"), Some(refresh))?;
        self.save(&registry)?;
        self.generation.fetch_add(1, Ordering::SeqCst);
        *access = Some(data.access()?);
        Ok(())
    }

    async fn token(&self, generation: usize) -> Result<String> {
        // Uma renovação por vez, mesmo com vários estudos de vídeo em paralelo.
        let mut cache = self.access.lock().await;
        if self.generation.load(Ordering::SeqCst) != generation {
            return Err(auth("A conta do ChatGPT mudou. Inicie o pedido novamente."));
        }
        if let Some(access) = cache.as_ref().filter(|a| a.until > Instant::now()) {
            return Ok(access.token.clone());
        }
        let mut registry = self.registry()?;
        let slot = registry.active.ok_or_else(login_required)?;
        let account = registry.accounts.get(slot).ok_or_else(login_required)?;
        let key = format!("chatgpt.refresh.{slot}");
        let refresh = self.store.read(&key)?.ok_or_else(login_required)?;
        let data = tokens(
            &account.client,
            &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
        )
        .await;
        if data.as_ref().is_err_and(|e| e.code == "expired") {
            registry.active = None;
            self.save(&registry)?;
            self.store.write(&key, None)?;
        }
        let data = data?;
        if let Some(new) = &data.refresh_token {
            self.store.write(&key, Some(new))?;
        }
        *cache = Some(data.access()?);
        Ok(data.access_token)
    }

    pub async fn sign_out(&self) -> Result<bool> {
        let mut cache = self.access.lock().await;
        let mut registry = self.registry()?;
        let Some(slot) = registry.active.take() else {
            return Ok(true);
        };
        let account = registry.accounts.get(slot).ok_or_else(login_required)?;
        let key = format!("chatgpt.refresh.{slot}");
        let refresh = self.store.read(&key)?;
        *cache = None;
        self.save(&registry)?;
        self.generation.fetch_add(1, Ordering::SeqCst);
        let mut revoked = false;
        if let Some(refresh) = refresh {
            for delay in [0, 500, 1500] {
                tokio::time::sleep(Duration::from_millis(delay)).await;
                let response = http()?
                    .post(format!("{AUTH}/api/accounts/oauth/revoke"))
                    .form(&[
                        ("client_id", &account.client[..]),
                        ("token", &refresh),
                        ("token_type_hint", "refresh_token"),
                    ])
                    .send()
                    .await;
                if let Ok(r) = response {
                    revoked = r.status().as_u16() == 200;
                    if !r.status().is_server_error() {
                        break;
                    }
                }
            }
        }
        self.store.write(&key, None)?;
        Ok(revoked)
    }
}

impl Tokens {
    fn access(&self) -> Result<Access> {
        let until = Instant::now()
            .checked_add(Duration::from_secs(self.expires_in.saturating_sub(60)))
            .ok_or_else(invalid)?;
        Ok(Access {
            token: self.access_token.clone(),
            until,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(std::sync::Mutex<HashMap<String, String>>);

    impl ChatGptStore for Memory {
        fn read(&self, name: &str) -> Result<Option<String>> {
            Ok(self.0.lock().unwrap().get(name).cloned())
        }
        fn write(&self, name: &str, value: Option<&str>) -> Result<()> {
            let mut store = self.0.lock().unwrap();
            if let Some(value) = value {
                store.insert(name.into(), value.into());
            } else {
                store.remove(name);
            }
            Ok(())
        }
    }

    #[test]
    fn callback_cannot_replace_a_registration() {
        let saved = Registration {
            client: "id1".into(),
            email: "account@example.org".into(),
            sub: "user".into(),
        };
        let callback = |id: Option<&str>| Callback {
            state: "s".into(),
            code: Some("c".into()),
            client_id: id.map(str::to_string),
            error: None,
        };
        assert!(callback(None).exchange(None).is_err());
        assert!(callback(Some(DYNAMIC)).exchange(None).is_err());
        assert!(callback(Some("id2")).exchange(Some(&saved)).is_err());
        assert_eq!(callback(None).exchange(Some(&saved)).unwrap().0, "id1");
    }

    #[tokio::test]
    async fn browser_login_checks_state_and_preserves_host_after_denial() {
        let account = ChatGptAccount::new(Box::new(Memory::default()));
        let mut host = String::new();
        for _ in 0..2 {
            let result = account.sign_in(None, |url| {
                let url = reqwest::Url::parse(url).unwrap();
                assert_eq!(url.host_str(), Some("auth.openai.com"));
                let params: HashMap<_, _> = url.query_pairs().into_owned().collect();
                assert_eq!(params["client_id"], DYNAMIC);
                assert_eq!(params["code_challenge_method"], "S256");
                assert_eq!(params["code_challenge"].len(), 43);
                assert!(!params.contains_key("code_verifier"));
                if host.is_empty() {
                    host = params["ext_agent_host_id"].clone();
                }
                assert_eq!(params["ext_agent_host_id"], host);
                let redirect = params["redirect_uri"].clone();
                assert!(redirect.starts_with("http://127.0.0.1:"));
                tokio::spawn(async move {
                    let http = http().unwrap();
                    let wrong = http
                        .get(format!("{redirect}?state=wrong&error=access_denied"))
                        .send()
                        .await
                        .unwrap();
                    assert_eq!(wrong.status(), 400);
                    let _ = http
                        .get(format!(
                            "{redirect}?state={}&error=access_denied",
                            params["state"]
                        ))
                        .send()
                        .await;
                });
                true
            });
            let error = timeout(Duration::from_secs(3), result)
                .await
                .unwrap()
                .unwrap_err();
            assert!(error.message.contains("não foi autorizado"));
            assert!(account.profile().unwrap().active.is_none());
        }
    }
}
