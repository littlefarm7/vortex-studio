//! Servidor MCP mínimo, só para o Claude Code aberto por este aplicativo.
//!
//! Atende em 127.0.0.1, com um segredo por conversa. Não executa nada: entrega a
//! chamada ao agente e espera o resultado.

use crate::chat::{ToolResult, ToolSpec};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};

const LIMIT: usize = 16 * 1024 * 1024;
/// Mantém a conexão viva: uma autorização ou renderização pode demorar.
const BEAT: Duration = Duration::from_secs(10);

pub(crate) struct Incoming {
    pub id: String,
    pub name: String,
    pub input: Value,
}

type Waiting = Arc<Mutex<HashMap<String, oneshot::Sender<ToolResult>>>>;

struct Shared {
    token: String,
    tools: Value,
    calls: mpsc::UnboundedSender<Incoming>,
    waiting: Waiting,
}

pub(crate) struct Server {
    url: String,
    token: String,
    pub calls: mpsc::UnboundedReceiver<Incoming>,
    waiting: Waiting,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    pub async fn start(tools: &[ToolSpec]) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/mcp", listener.local_addr()?);
        let token = uuid::Uuid::new_v4().simple().to_string();
        let (sender, calls) = mpsc::unbounded_channel();
        let waiting = Waiting::default();
        let shared = Arc::new(Shared {
            token: token.clone(),
            tools: tools
                .iter()
                .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.schema }))
                .collect(),
            calls: sender,
            waiting: waiting.clone(),
        });
        let task = tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let shared = shared.clone();
                tokio::spawn(async move {
                    let _ = serve(socket, &shared).await;
                });
            }
        });
        Ok(Self {
            url,
            token,
            calls,
            waiting,
            task,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn answer(&self, result: ToolResult) {
        let sender = lock(&self.waiting).remove(&result.call_id);
        if let Some(sender) = sender {
            let _ = sender.send(result);
        }
    }
}

fn lock(
    waiting: &Waiting,
) -> std::sync::MutexGuard<'_, HashMap<String, oneshot::Sender<ToolResult>>> {
    waiting.lock().unwrap_or_else(|e| e.into_inner())
}

async fn serve(mut socket: TcpStream, shared: &Shared) -> std::io::Result<()> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = socket.read(&mut chunk).await?;
        if n == 0 || data.len() > 64 * 1024 {
            return Ok(());
        }
        data.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let header = |name: &str| {
        head.lines().skip(1).find_map(|l| {
            let (key, value) = l.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    };
    if header("authorization") != Some(format!("Bearer {}", shared.token).as_str()) {
        return reply(&mut socket, "401 Unauthorized", None).await;
    }
    if !head.starts_with("POST ") {
        return reply(&mut socket, "405 Method Not Allowed", None).await;
    }
    let length: usize = header("content-length")
        .and_then(|l| l.parse().ok())
        .unwrap_or(0);
    if length > LIMIT {
        return reply(&mut socket, "413 Content Too Large", None).await;
    }
    while data.len() < head_end + length {
        let n = socket.read(&mut chunk).await?;
        if n == 0 {
            return Ok(());
        }
        data.extend_from_slice(&chunk[..n]);
    }
    let Ok(request) = serde_json::from_slice::<Value>(&data[head_end..head_end + length]) else {
        return reply(&mut socket, "400 Bad Request", None).await;
    };
    let Some(id) = request.get("id").cloned() else {
        return reply(&mut socket, "202 Accepted", None).await;
    };
    let params = &request["params"];
    let answer = match request["method"].as_str() {
        Some("initialize") => json!({ "result": {
            "protocolVersion": params["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "vortex", "version": env!("CARGO_PKG_VERSION") }
        }}),
        Some("ping") => json!({ "result": {} }),
        Some("tools/list") => json!({ "result": { "tools": shared.tools } }),
        Some("tools/call") => return call(&mut socket, shared, id, params).await,
        _ => json!({ "error": { "code": -32601, "message": "método desconhecido" } }),
    };
    reply(&mut socket, "200 OK", Some(message(id, answer))).await
}

fn message(id: Value, mut body: Value) -> Value {
    body["jsonrpc"] = "2.0".into();
    body["id"] = id;
    body
}

async fn reply(socket: &mut TcpStream, status: &str, body: Option<Value>) -> std::io::Result<()> {
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(body.as_bytes()).await?;
    socket.shutdown().await
}

/// Responde em partes: avisa que continua trabalhando até o resultado chegar.
async fn call(
    socket: &mut TcpStream,
    shared: &Shared,
    id: Value,
    params: &Value,
) -> std::io::Result<()> {
    let call_id = params["_meta"]["claudecode/toolUseId"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let (sender, mut result) = oneshot::channel();
    lock(&shared.waiting).insert(call_id.clone(), sender);
    let _ = shared.calls.send(Incoming {
        id: call_id,
        name: params["name"].as_str().unwrap_or_default().into(),
        input: params["arguments"].clone(),
    });
    socket
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\nconnection: close\r\n\r\n")
        .await?;
    let mut beats = 0u64;
    let result = loop {
        tokio::select! {
            result = &mut result => break result,
            () = tokio::time::sleep(BEAT) => {
                beats += 1;
                let progress = json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/progress",
                    "params": { "progressToken": params["_meta"]["progressToken"], "progress": beats }
                });
                event(socket, &progress).await?;
            }
        }
    };
    let body = match result {
        Ok(r) => {
            json!({ "content": [{ "type": "text", "text": r.content }], "isError": r.is_error })
        }
        Err(_) => {
            json!({ "content": [{ "type": "text", "text": "A chamada foi cancelada." }], "isError": true })
        }
    };
    event(socket, &message(id, json!({ "result": body }))).await?;
    socket.shutdown().await
}

async fn event(socket: &mut TcpStream, body: &Value) -> std::io::Result<()> {
    socket
        .write_all(format!("event: message\ndata: {body}\n\n").as_bytes())
        .await
}
