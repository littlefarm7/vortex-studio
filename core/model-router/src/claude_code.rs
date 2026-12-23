//! Claude pela assinatura do usuário, usando o Claude Code instalado por ele.
//!
//! O login é feito no próprio Claude Code. Este módulo executa o programa
//! original e conversa com ele por entrada e saída: não lê, não guarda e não
//! repassa a credencial (docs/adr/0005).
//!
//! O Claude Code tem o próprio ciclo de ferramentas. Aqui ele recebe só as do
//! Vortex, por um servidor MCP local. Cada chamada vira um passo do nosso agente,
//! que executa, pede as autorizações e devolve o resultado. O Claude Code espera.

use crate::{
    chat::{
        AssistantTurn, ChatMessage, ChatModel, Finish, StepOutput, StepRequest, TextSink, ToolCall,
        ToolResult,
    },
    mcp::{Incoming, Server},
    ModelError,
};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::{fmt::Write as _, path::PathBuf, time::Duration};
use tokio::sync::Mutex;
use vortex_native_tools::{find_program, open_session, run, CommandSpec, Session};

/// Apelidos aceitos pelo Claude Code: sempre apontam para a versão atual. O plano
/// do usuário decide quais ele pode usar.
const MODELS: &[&str] = &["opus", "sonnet", "haiku", "fable"];
const SERVER: &str = "vortex";
const DAY: Duration = Duration::from_secs(24 * 3600);

pub(crate) struct ClaudeCode {
    model: String,
    live: Mutex<Option<Live>>,
    /// Só para testes: servidor de mentira no lugar da Anthropic.
    env: Vec<(&'static str, String)>,
}

/// Conversa em andamento, à espera do resultado de `waiting`.
struct Live {
    session: Session,
    server: Server,
    waiting: String,
    _files: tempfile::TempDir,
}

fn program() -> Result<PathBuf, ModelError> {
    find_program("claude").ok_or_else(|| {
        ModelError::new(
            "missing_program",
            "O Claude Code não está instalado. Instale-o com o comando mostrado em Modelos de IA.",
        )
    })
}

fn signed_out() -> ModelError {
    ModelError::new(
        "authentication",
        "O Claude Code está sem login. Clique em Entrar com a conta Claude, em Modelos de IA.",
    )
}

/// Abre o login do próprio Claude Code, que mostra a página da Anthropic no
/// navegador e recebe a resposta. Aqui só se espera o fim: nada do que ele
/// escreve é lido.
pub async fn sign_in() -> Result<(), ModelError> {
    if list_models().await.is_ok() {
        return Ok(());
    }
    let mut session = open_session(
        CommandSpec {
            program: program()?.display().to_string(),
            args: ["auth", "login", "--claudeai"].map(String::from).to_vec(),
            cwd: std::env::temp_dir(),
            env: vec![],
            timeout: DAY,
        },
        String::new(),
    )
    .map_err(broken)?;
    let ended = async { while session.lines.recv().await.is_some() {} };
    if tokio::time::timeout(Duration::from_secs(900), ended)
        .await
        .is_err()
    {
        return Err(ModelError::new(
            "timeout",
            "O login não foi concluído em 15 minutos. Tente de novo.",
        ));
    }
    session.leave().await;
    list_models().await.map(|_| ())
}

/// Confere a instalação e o login. Não faz pedidos ao modelo.
pub(crate) async fn list_models() -> Result<Vec<String>, ModelError> {
    let status = run(CommandSpec {
        program: program()?.display().to_string(),
        args: ["auth", "status", "--json"].map(String::from).to_vec(),
        cwd: std::env::temp_dir(),
        env: vec![],
        timeout: Duration::from_secs(30),
    })
    .await
    .map_err(broken)?;
    let status: Value = serde_json::from_str(status.stdout.trim()).unwrap_or_default();
    if status["loggedIn"] != true {
        return Err(signed_out());
    }
    Ok(MODELS.iter().map(|m| m.to_string()).collect())
}

fn broken(e: std::io::Error) -> ModelError {
    ModelError::new("provider", format!("O Claude Code não abriu: {e}"))
}

impl ClaudeCode {
    pub fn new(model: &str) -> Self {
        Self {
            model: model.into(),
            live: Mutex::new(None),
            env: vec![],
        }
    }

    #[cfg(test)]
    fn for_tests(model: &str, env: Vec<(&'static str, String)>) -> Self {
        Self {
            env,
            ..Self::new(model)
        }
    }

    /// Abre o Claude Code sem as ferramentas, regras e extensões dele: só as do Vortex.
    fn open(
        &self,
        files: &tempfile::TempDir,
        system: Option<&str>,
        server: Option<&Server>,
        content: Value,
    ) -> Result<Session, ModelError> {
        let mut args: Vec<String> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--model",
            &self.model,
            "--tools",
            "",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--strict-mcp-config",
            "--permission-mode",
            "dontAsk",
        ]
        .map(String::from)
        .to_vec();
        // Em arquivos: no Windows, textos longos e aspas não passam bem como argumentos.
        let file = |name: &str, text: &str| -> Result<String, ModelError> {
            let path = files.path().join(name);
            std::fs::write(&path, text).map_err(broken)?;
            Ok(path.display().to_string())
        };
        if let Some(system) = system {
            args.push("--system-prompt-file".into());
            args.push(file("instrucoes.txt", system)?);
        }
        if let Some(server) = server {
            let config = json!({ "mcpServers": { SERVER: {
                "type": "http",
                "url": server.url(),
                "headers": { "authorization": format!("Bearer {}", server.token()) }
            }}});
            args.push("--mcp-config".into());
            args.push(file("ferramentas.json", &config.to_string())?);
            args.push("--allowedTools".into());
            args.push(format!("mcp__{SERVER}"));
        }
        // Uma pasta vazia: nada do computador do usuário entra na conversa.
        let cwd = files.path().join("vazia");
        std::fs::create_dir_all(&cwd).map_err(broken)?;
        let mut env = vec![
            ("ENABLE_TOOL_SEARCH", "false".to_string()),
            ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1".into()),
            ("MCP_TOOL_TIMEOUT", DAY.as_millis().to_string()),
            ("MAX_MCP_OUTPUT_TOKENS", "100000".into()),
        ];
        env.extend(self.env.iter().cloned());
        let message = json!({ "type": "user", "message": { "role": "user", "content": content } });
        open_session(
            CommandSpec {
                program: program()?.display().to_string(),
                args,
                cwd,
                env,
                timeout: DAY,
            },
            format!("{message}\n"),
        )
        .map_err(broken)
    }

    async fn advance(&self, mut live: Live, on_text: TextSink) -> Result<StepOutput, ModelError> {
        let mut text = String::new();
        let mut writing = false;
        let mut called: Option<Incoming> = None;
        loop {
            // A chamada pode chegar antes do fim da mensagem: espera o texto terminar.
            if !writing {
                if let Some(call) = called.take() {
                    live.waiting = call.id.clone();
                    *self.live.lock().await = Some(live);
                    let call = ToolCall {
                        id: call.id,
                        name: call.name,
                        input: call.input,
                    };
                    return Ok(StepOutput {
                        turn: AssistantTurn::new(text, vec![call]),
                        finish: Finish::Complete,
                    });
                }
            }
            let line = tokio::select! {
                biased;
                line = live.session.lines.recv() => line,
                Some(call) = live.server.calls.recv(), if called.is_none() => {
                    called = Some(call);
                    continue;
                }
            };
            let Some(line) = line else {
                let (_, stderr) = live.session.finish().await;
                let reason = stderr.lines().rfind(|l| !l.trim().is_empty());
                return Err(failure(
                    reason.unwrap_or("o programa fechou antes do fim"),
                    None,
                ));
            };
            let Ok(event) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match event["type"].as_str() {
                Some("stream_event") => match event["event"]["type"].as_str() {
                    Some("message_start") => writing = true,
                    Some("message_stop") => writing = false,
                    Some("content_block_delta") => {
                        if let Some(delta) = event["event"]["delta"]["text"].as_str() {
                            text.push_str(delta);
                            on_text(delta);
                        }
                    }
                    _ => {}
                },
                Some("assistant") if event["error"].is_string() => {
                    let shown = event["message"]["content"][0]["text"].as_str();
                    return Err(failure(shown.unwrap_or_default(), event["error"].as_str()));
                }
                Some("result") => {
                    let result = event["result"].as_str().unwrap_or_default();
                    if event["is_error"] == true {
                        return Err(failure(result, None));
                    }
                    let finish = match event["stop_reason"].as_str() {
                        Some("max_tokens") => Finish::Truncated,
                        Some("refusal") => Finish::Refused,
                        _ => Finish::Complete,
                    };
                    if text.is_empty() && !result.is_empty() {
                        text.push_str(result);
                        on_text(result);
                    }
                    return Ok(StepOutput {
                        turn: AssistantTurn::new(text, vec![]),
                        finish,
                    });
                }
                _ => {}
            }
        }
    }
}

#[async_trait]
impl ChatModel for ClaudeCode {
    async fn step(
        &self,
        request: StepRequest<'_>,
        on_text: TextSink,
    ) -> Result<StepOutput, ModelError> {
        let waiting = self.live.lock().await.take();
        if let (Some(live), Some(ChatMessage::ToolResults { results })) =
            (waiting, request.messages.last())
        {
            if let Some(result) = results.iter().find(|r| r.call_id == live.waiting) {
                live.server.answer(result.clone());
                return self.advance(live, on_text).await;
            }
        }
        let files = tempfile::TempDir::new().map_err(broken)?;
        let server = Server::start(request.tools).await.map_err(broken)?;
        let content = json!([{ "type": "text", "text": prompt(request.messages) }]);
        let session = self.open(&files, Some(request.system), Some(&server), content)?;
        let live = Live {
            session,
            server,
            waiting: String::new(),
            _files: files,
        };
        self.advance(live, on_text).await
    }

    async fn context_tokens(&self) -> usize {
        120_000
    }

    async fn look(&self, prompt: &str, images: Vec<Vec<u8>>) -> Result<String, ModelError> {
        let mut content: Vec<Value> = images
            .iter()
            .map(|jpeg| {
                json!({ "type": "image", "source": {
                    "type": "base64", "media_type": "image/jpeg", "data": STANDARD.encode(jpeg)
                }})
            })
            .collect();
        content.push(json!({ "type": "text", "text": prompt }));
        let files = tempfile::TempDir::new().map_err(broken)?;
        let system = "Você descreve imagens com precisão, sem supor o que não aparece.";
        let session = self.open(&files, Some(system), None, content.into())?;
        let live = Live {
            session,
            server: Server::start(&[]).await.map_err(broken)?,
            waiting: String::new(),
            _files: files,
        };
        let silent: TextSink = std::sync::Arc::new(|_| {});
        Ok(self.advance(live, silent).await?.turn.text)
    }
}

/// O Claude Code recebe uma mensagem só. As anteriores vão como histórico.
fn prompt(messages: &[ChatMessage]) -> String {
    let (past, now) = match messages.split_last() {
        Some((ChatMessage::User { text }, [])) => return text.clone(),
        Some((ChatMessage::User { text }, past)) => (past, text.as_str()),
        _ => (messages, "Continue de onde parou."),
    };
    let mut out = String::from("<historico_da_conversa>\n");
    for message in past {
        let _ = match message {
            ChatMessage::User { text } => writeln!(out, "[Usuário]\n{text}\n"),
            ChatMessage::Assistant(turn) => {
                if !turn.text.is_empty() {
                    let _ = writeln!(out, "[Você]\n{}\n", turn.text);
                }
                for call in &turn.tool_calls {
                    let _ = writeln!(out, "[Você usou {}]\n{}\n", call.name, call.input);
                }
                Ok(())
            }
            ChatMessage::ToolResults { results } => {
                for ToolResult { name, content, .. } in results {
                    let _ = writeln!(out, "[Resultado de {name}]\n{content}\n");
                }
                Ok(())
            }
        };
    }
    let _ = write!(out, "</historico_da_conversa>\n\n{now}");
    out
}

fn failure(text: &str, kind: Option<&str>) -> ModelError {
    let text: String = text.trim().chars().take(400).collect();
    let has = |words: &[&str]| words.iter().any(|w| text.to_lowercase().contains(w));
    match kind {
        Some("authentication_failed" | "oauth_org_not_allowed") => signed_out(),
        _ if has(&["not logged in", "/login", "invalid api key", "oauth token"]) => signed_out(),
        Some("rate_limit" | "billing_error") => quota(&text),
        _ if has(&["hit your", "usage limit", "limit reached"]) => quota(&text),
        _ if has(&["prompt is too long"]) => ModelError::new(
            "context_overflow",
            "A conversa não cabe no contexto do modelo. Comece uma nova conversa.",
        ),
        _ => ModelError::new("provider", format!("Claude Code: {text}")),
    }
}

fn quota(text: &str) -> ModelError {
    ModelError::new(
        "quota",
        format!("Sua assinatura do Claude atingiu um limite de uso. Aviso do Claude: {text}"),
    )
}

#[cfg(test)]
mod tests;
