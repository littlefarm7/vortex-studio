//! Login na conta do OpenCode pelo navegador, para usar a assinatura Go.
//!
//! Segue o fluxo de dispositivo do OAuth que o Console do OpenCode oferece a
//! outros programas. O Vortex se identifica com o próprio nome e nunca vê a senha.

use crate::{provider, provider::USER_AGENT, ModelError};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const CLIENT: &str = "vortex-studio";
const SERVER: &str = "https://opencode.ai";

/// Guarda o login entre uma abertura e outra do aplicativo.
pub trait LoginStore: Send + Sync {
    fn load(&self) -> Option<String>;
    /// `None` apaga. Devolve `false` se não foi possível gravar.
    fn save(&self, value: Option<&str>) -> bool;
}

/// Chave que muda com o tempo.
#[async_trait]
pub(crate) trait KeySource: Send + Sync {
    async fn key(&self) -> Result<Access, ModelError>;
}

#[derive(Clone)]
pub(crate) struct Access {
    pub token: String,
    /// Área de trabalho escolhida no navegador.
    pub workspace: Option<String>,
}

/// O que o usuário precisa confirmar no navegador.
#[derive(Debug, Clone, Serialize)]
pub struct LoginRequest {
    pub url: String,
    pub code: String,
}

/// Só isto é gravado. O acesso, que dura pouco, fica na memória.
#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    refresh: String,
    workspace: Option<String>,
}

#[derive(Default)]
enum State {
    #[default]
    Unread,
    SignedOut,
    SignedIn {
        saved: Saved,
        access: Option<(String, Instant)>,
    },
}

pub struct OpencodeAccount {
    server: String,
    store: Box<dyn LoginStore>,
    /// A renovação só funciona uma vez por código: a trava impede duas ao mesmo tempo.
    state: Mutex<State>,
}

impl OpencodeAccount {
    pub fn new(store: Box<dyn LoginStore>) -> Self {
        Self {
            server: SERVER.into(),
            store,
            state: Mutex::default(),
        }
    }

    pub async fn signed_in(&self) -> bool {
        let mut state = self.state.lock().await;
        self.read(&mut state);
        matches!(*state, State::SignedIn { .. })
    }

    fn read(&self, state: &mut State) {
        if matches!(state, State::Unread) {
            let saved = self
                .store
                .load()
                .and_then(|s| serde_json::from_str(&s).ok());
            *state = match saved {
                Some(saved) => State::SignedIn {
                    saved,
                    access: None,
                },
                None => State::SignedOut,
            };
        }
    }

    /// Pede o login, entrega o endereço e o código a `show` e espera a confirmação.
    /// Devolve `false` se o login vale só até o aplicativo fechar.
    pub async fn sign_in(&self, show: impl FnOnce(LoginRequest)) -> Result<bool, ModelError> {
        let device = self
            .post("device/code", json!({ "supports_org_scope": true }))
            .await?;
        let text = |name: &str| device[name].as_str().unwrap_or_default().to_string();
        let (secret, code) = (text("device_code"), text("user_code"));
        let link = device["verification_uri_complete"]
            .as_str()
            .or(device["verification_uri"].as_str())
            .unwrap_or_default();
        // O usuário vai confirmar um acesso nesta página: ela tem de ser do OpenCode.
        let url = reqwest::Url::parse(&self.server)
            .and_then(|base| Ok((base.join(link)?, base)))
            .ok()
            .filter(|(url, base)| url.origin() == base.origin())
            .map(|(url, _)| url.to_string());
        let (Some(url), false, false) = (url, secret.is_empty(), code.is_empty()) else {
            return Err(refused("resposta inesperada"));
        };
        show(LoginRequest { url, code });

        let seconds = |name: &str, default| device[name].as_u64().unwrap_or(default);
        let limit = Instant::now() + Duration::from_secs(seconds("expires_in", 600));
        let mut pause = Duration::from_secs(seconds("interval", 5));
        while Instant::now() < limit {
            tokio::time::sleep(pause).await;
            let body = json!({
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
                "device_code": secret,
            });
            let token = self.post("device/token", body).await?;
            match token["error"].as_str() {
                None => {
                    let mut state = self.state.lock().await;
                    return self.keep(&mut state, &token, None);
                }
                Some("authorization_pending") => {}
                Some("slow_down") => pause += Duration::from_secs(5),
                Some("access_denied") => {
                    return Err(ModelError::new(
                        "authentication",
                        "O acesso foi negado no navegador.",
                    ))
                }
                Some("expired_token") => break,
                Some(other) => return Err(refused(other)),
            }
        }
        Err(ModelError::new(
            "authentication",
            "O código venceu antes da confirmação. Tente entrar de novo.",
        ))
    }

    pub async fn sign_out(&self) {
        let mut state = self.state.lock().await;
        self.read(&mut state);
        if let State::SignedIn { saved, .. } = &*state {
            // Sem internet, o login ainda é apagado deste computador.
            let _ = self
                .post(
                    "oauth/revoke",
                    json!({ "token": saved.refresh, "token_type_hint": "refresh_token" }),
                )
                .await;
        }
        self.store.save(None);
        *state = State::SignedOut;
    }

    fn keep(
        &self,
        state: &mut State,
        token: &Value,
        workspace: Option<String>,
    ) -> Result<bool, ModelError> {
        let (Some(access), Some(refresh)) = (
            token["access_token"].as_str().filter(|t| !t.is_empty()),
            token["refresh_token"].as_str().filter(|t| !t.is_empty()),
        ) else {
            return Err(refused("login incompleto"));
        };
        let saved = Saved {
            refresh: refresh.into(),
            workspace: token["org_id"].as_str().map(String::from).or(workspace),
        };
        let life = token["expires_in"].as_u64().unwrap_or(300);
        // Renova antes de vencer, para não falhar no meio de um pedido.
        let useful = Duration::from_secs(life - (life / 2).min(300));
        let stored = serde_json::to_string(&saved).is_ok_and(|s| self.store.save(Some(&s)));
        *state = State::SignedIn {
            saved,
            access: Some((access.into(), Instant::now() + useful)),
        };
        Ok(stored)
    }

    async fn post(&self, path: &str, mut body: Value) -> Result<Value, ModelError> {
        body["client_id"] = CLIENT.into();
        let offline = |_| {
            ModelError::new(
                "unreachable",
                "Não foi possível conectar ao OpenCode. Verifique sua conexão com a internet.",
            )
        };
        let response = provider::http()?
            .post(format!("{}/console/auth/{path}", self.server))
            .header("user-agent", USER_AGENT)
            .json(&body)
            .send()
            .await
            .map_err(offline)?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_default();
        if status.is_success() || body["error"].is_string() {
            Ok(body)
        } else {
            Err(refused(&format!("erro {}", status.as_u16())))
        }
    }
}

fn refused(reason: &str) -> ModelError {
    ModelError::new(
        "provider",
        format!("O OpenCode não concluiu o login: {reason}."),
    )
}

#[async_trait]
impl KeySource for OpencodeAccount {
    async fn key(&self) -> Result<Access, ModelError> {
        let mut state = self.state.lock().await;
        self.read(&mut state);
        let again = || {
            ModelError::new(
                "authentication",
                "Entre de novo na sua conta do OpenCode, em Modelos de IA.",
            )
        };
        let State::SignedIn { saved, access } = &*state else {
            return Err(again());
        };
        if let Some((token, until)) = access {
            if Instant::now() < *until {
                return Ok(Access {
                    token: token.clone(),
                    workspace: saved.workspace.clone(),
                });
            }
        }
        let body = json!({ "grant_type": "refresh_token", "refresh_token": saved.refresh });
        let workspace = saved.workspace.clone();
        let token = self.post("device/token", body).await?;
        match token["error"].as_str() {
            None => {}
            // Login encerrado pelo usuário no site, ou vencido.
            Some("invalid_grant") => {
                self.store.save(None);
                *state = State::SignedOut;
                return Err(again());
            }
            Some(other) => return Err(refused(other)),
        }
        self.keep(&mut state, &token, workspace)?;
        match &*state {
            State::SignedIn {
                saved,
                access: Some((token, _)),
            } => Ok(Access {
                token: token.clone(),
                workspace: saved.workspace.clone(),
            }),
            _ => Err(again()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChatMessage, Connection, StepRequest};
    use std::sync::{Arc, Mutex as Shared};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[derive(Clone, Default)]
    struct Memory(Arc<Shared<Option<String>>>);

    impl LoginStore for Memory {
        fn load(&self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
        fn save(&self, value: Option<&str>) -> bool {
            *self.0.lock().unwrap() = value.map(String::from);
            true
        }
    }

    /// Responde na ordem de `answers` e guarda os pedidos recebidos.
    async fn server(answers: Vec<(u16, String)>) -> (String, Arc<Shared<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Shared::new(vec![]));
        let log = seen.clone();
        tokio::spawn(async move {
            for (status, body) in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut data = Vec::new();
                let mut chunk = [0; 8192];
                loop {
                    let n = socket.read(&mut chunk).await.unwrap();
                    data.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&data).to_lowercase();
                    let Some((head, rest)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .split("content-length: ")
                        .nth(1)
                        .and_then(|l| l.split("\r\n").next()?.parse::<usize>().ok())
                        .unwrap_or(0);
                    if n == 0 || rest.len() >= length {
                        break;
                    }
                }
                log.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&data).into_owned());
                let kind = if body.starts_with("data:") {
                    "text/event-stream"
                } else {
                    "application/json"
                };
                let head = format!("HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                socket
                    .write_all(format!("{head}{body}").as_bytes())
                    .await
                    .unwrap();
            }
        });
        (url, seen)
    }

    fn account(url: &str, store: Memory) -> OpencodeAccount {
        OpencodeAccount {
            server: url.into(),
            ..OpencodeAccount::new(Box::new(store))
        }
    }

    fn token(n: u8, life: u64) -> String {
        json!({"access_token": format!("acesso{n}"), "refresh_token": format!("renova{n}"), "expires_in": life, "org_id": "org_1"}).to_string()
    }

    #[tokio::test]
    async fn browser_login_is_kept_renewed_and_ended() {
        let device = |link: &str| {
            json!({"device_code": "segredo", "user_code": "ABCD-EFGH", "verification_uri_complete": link, "expires_in": 60, "interval": 0}).to_string()
        };
        let chat = "data: {\"id\":\"x\",\"object\":\"chat.completion.chunk\",\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"oi\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        let (url, seen) = server(vec![
            (200, device("/console/device?user_code=ABCD-EFGH")),
            (400, r#"{"error":"authorization_pending"}"#.into()),
            (200, token(1, 0)),
            // O acesso já vencido é renovado antes do pedido.
            (200, token(2, 3600)),
            (200, chat.into()),
            (200, "{}".into()),
        ])
        .await;
        let store = Memory::default();
        let account = Arc::new(account(&url, store.clone()));
        assert!(!account.signed_in().await);
        let shown = Shared::new(None);
        let kept = account.sign_in(|r| *shown.lock().unwrap() = Some(r)).await;
        assert!(kept.unwrap() && account.signed_in().await);
        let shown = shown.lock().unwrap().take().unwrap();
        assert_eq!(shown.code, "ABCD-EFGH");
        assert!(shown.url.starts_with(&format!("{url}/console/device")));

        let mut go = Connection::with_account(account.clone());
        go.base_url = url.clone();
        let request = StepRequest {
            conversation: "c",
            system: "s",
            messages: &[ChatMessage::User { text: "oi".into() }],
            tools: &[],
        };
        let output = go
            .open("glm-5.4")
            .unwrap()
            .step(request, Arc::new(|_| {}))
            .await;
        assert_eq!(output.unwrap().turn.text, "oi");
        // Só a renovação é gravada, e a mais nova.
        let saved = store.load().unwrap();
        assert!(
            saved.contains("renova2") && !saved.contains("acesso"),
            "{saved}"
        );
        account.sign_out().await;
        assert!(store.load().is_none() && !account.signed_in().await);

        let seen = seen.lock().unwrap();
        assert!(seen[0].contains(r#""client_id":"vortex-studio""#));
        assert!(seen[3].contains("renova1"));
        let chat = seen[4].to_lowercase();
        assert!(
            chat.contains("authorization: bearer acesso2") && chat.contains("x-org-id: org_1"),
            "{chat}"
        );
        assert!(
            seen[5].starts_with("POST /console/auth/oauth/revoke") && seen[5].contains("renova2")
        );
    }

    #[tokio::test]
    async fn bad_answers_do_not_sign_in() {
        let other = json!({"device_code": "s", "user_code": "A", "verification_uri_complete": "https://outro.example/x"});
        let good = json!({"device_code": "s", "user_code": "A", "verification_uri_complete": "/d", "interval": 0});
        let (url, _) = server(vec![
            (200, other.to_string()),
            (200, good.to_string()),
            (400, r#"{"error":"access_denied"}"#.into()),
            (400, r#"{"error":"invalid_grant"}"#.into()),
        ])
        .await;
        let store = Memory::default();
        let a = account(&url, store.clone());
        assert!(a.sign_in(|_| panic!("página de outro site")).await.is_err());
        assert!(a
            .sign_in(|_| {})
            .await
            .unwrap_err()
            .message
            .contains("negado"));
        // Login gravado que foi encerrado no site.
        store.save(Some(r#"{"refresh":"velho","workspace":null}"#));
        let a = account(&url, store.clone());
        assert!(a.signed_in().await);
        assert_eq!(a.key().await.err().unwrap().code, "authentication");
        assert!(store.load().is_none());
    }

    /// Pede um código ao OpenCode de verdade, sem confirmar.
    #[tokio::test]
    #[ignore = "usa a internet"]
    async fn real_opencode_accepts_this_app() {
        let account = OpencodeAccount::new(Box::new(Memory::default()));
        let shown = Shared::new(String::new());
        let wait = account.sign_in(|r| *shown.lock().unwrap() = r.url);
        let _ = tokio::time::timeout(Duration::from_secs(12), wait).await;
        let url = shown.lock().unwrap().clone();
        assert!(
            url.starts_with("https://opencode.ai/console/device?"),
            "{url}"
        );
        assert!(url.contains("client_id=vortex-studio"));
    }
}
