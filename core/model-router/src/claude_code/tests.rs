use super::*;
use crate::ToolSpec;
use std::sync::{Arc, Mutex as Shared};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[test]
fn earlier_messages_become_history() {
    let user = |t: &str| ChatMessage::User { text: t.into() };
    assert_eq!(prompt(&[user("oi")]), "oi");
    let call = ToolCall {
        id: "1".into(),
        name: "eco".into(),
        input: json!({"t": 1}),
    };
    let result = ToolResult {
        call_id: "1".into(),
        name: "eco".into(),
        content: "um".into(),
        is_error: false,
    };
    let text = prompt(&[
        user("primeira"),
        ChatMessage::Assistant(AssistantTurn::new("vejo", vec![call])),
        ChatMessage::ToolResults {
            results: vec![result],
        },
        user("segunda"),
    ]);
    for part in ["primeira", "vejo", r#"{"t":1}"#, "[Resultado de eco]\num"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(text.ends_with("</historico_da_conversa>\n\nsegunda"));
}

#[test]
fn failures_are_explained() {
    let code = |text, kind| failure(text, kind).code;
    assert_eq!(
        code("Not logged in · Please run /login", None),
        "authentication"
    );
    assert_eq!(code("", Some("authentication_failed")), "authentication");
    assert_eq!(
        code("You've hit your session limit · resets 3pm", None),
        "quota"
    );
    assert_eq!(code("Prompt is too long", None), "context_overflow");
    assert_eq!(code("qualquer outra", None), "provider");
}

/// Faz o papel da Anthropic: na primeira resposta pede duas ferramentas; depois conclui.
async fn fake_anthropic(seen: Arc<Shared<Vec<Value>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut chunk = [0u8; 65536];
                let (head, body) = loop {
                    let n = socket.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&chunk[..n]);
                    let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&data[..i]).to_lowercase();
                    let length: usize = head
                        .split("content-length: ")
                        .nth(1)
                        .and_then(|l| l.split("\r\n").next()?.parse().ok())
                        .unwrap_or(0);
                    if data.len() >= i + 4 + length {
                        break (head, data[i + 4..].to_vec());
                    }
                };
                if !head.starts_with("post /v1/messages") || head.contains("count_tokens") {
                    let _ = socket
                        .write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                        .await;
                    return;
                }
                let request: Value = serde_json::from_slice(&body).unwrap();
                let first = !request["messages"].to_string().contains("tool_result");
                let tools = request["tools"].as_array().is_some_and(|t| !t.is_empty());
                seen.lock().unwrap().push(request);
                let mut out = String::from("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n");
                let mut event = |mut body: Value, kind: &str| {
                    body["type"] = kind.into();
                    let _ = write!(out, "event: {kind}\ndata: {body}\n\n");
                };
                event(
                    json!({"message": {"id": "msg", "type": "message", "role": "assistant", "model": "m", "content": [], "stop_reason": null, "usage": {"input_tokens": 1, "output_tokens": 1}}}),
                    "message_start",
                );
                let mut block = |i: u8, start: Value, delta: Value| {
                    event(
                        json!({"index": i, "content_block": start}),
                        "content_block_start",
                    );
                    event(json!({"index": i, "delta": delta}), "content_block_delta");
                    event(json!({"index": i}), "content_block_stop");
                };
                let say = if first && tools {
                    "Vou ver."
                } else {
                    "Pronto."
                };
                block(
                    0,
                    json!({"type": "text", "text": ""}),
                    json!({"type": "text_delta", "text": say}),
                );
                if first && tools {
                    for i in [1, 2] {
                        block(
                            i,
                            json!({"type": "tool_use", "id": format!("toolu_{i}"), "name": "mcp__vortex__eco", "input": {}}),
                            json!({"type": "input_json_delta", "partial_json": format!("{{\"t\":{i}}}")}),
                        );
                    }
                }
                let reason = if first && tools {
                    "tool_use"
                } else {
                    "end_turn"
                };
                event(
                    json!({"delta": {"stop_reason": reason}, "usage": {"output_tokens": 5}}),
                    "message_delta",
                );
                event(json!({}), "message_stop");
                let _ = socket.write_all(out.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    url
}

/// O Claude Code de verdade, sem usar nenhuma conta: fala com o servidor acima.
/// `VORTEX_TOOL_DELAY` simula uma ferramenta demorada, em segundos.
#[tokio::test]
#[ignore = "exige o Claude Code instalado"]
async fn real_claude_code_uses_our_tools() {
    let seen = Arc::new(Shared::new(vec![]));
    let url = fake_anthropic(seen.clone()).await;
    let home = tempfile::TempDir::new().unwrap();
    let home = home.path().display().to_string();
    let claude = ClaudeCode::for_tests(
        "sonnet",
        vec![
            ("ANTHROPIC_BASE_URL", url),
            ("ANTHROPIC_API_KEY", "falsa".into()),
            ("HOME", home.clone()),
            ("USERPROFILE", home),
        ],
    );
    let tools = [ToolSpec {
        name: "eco",
        description: "Repete",
        schema: json!({"type": "object", "properties": {"t": {"type": "integer"}}, "required": ["t"]}),
    }];
    let heard = Arc::new(Shared::new(String::new()));
    let sink = heard.clone();
    let on_text: TextSink = Arc::new(move |t| sink.lock().unwrap().push_str(t));
    let mut messages = vec![ChatMessage::User {
        text: "Olá, \"mundo\"\nção".into(),
    }];
    let mut inputs = vec![];
    let last = loop {
        let request = StepRequest {
            conversation: "c",
            system: "Instruções do Vortex,\ncom \"aspas\".",
            messages: &messages,
            tools: &tools,
        };
        let output = claude.step(request, on_text.clone()).await.unwrap();
        assert_eq!(output.finish, Finish::Complete);
        let Some(call) = output.turn.tool_calls.first().cloned() else {
            break output.turn.text;
        };
        assert_eq!(call.name, "eco");
        inputs.push(call.input["t"].as_u64().unwrap());
        if let Some(delay) = std::env::var("VORTEX_TOOL_DELAY")
            .ok()
            .filter(|_| inputs.len() == 1)
        {
            tokio::time::sleep(Duration::from_secs(delay.parse().unwrap())).await;
        }
        messages.push(ChatMessage::Assistant(output.turn));
        messages.push(ChatMessage::ToolResults {
            results: vec![ToolResult {
                call_id: call.id,
                name: call.name,
                content: format!("resultado {}", call.input["t"]),
                is_error: inputs.len() == 2,
            }],
        });
    };
    assert_eq!((inputs, last.as_str()), (vec![1, 2], "Pronto."));
    assert_eq!(*heard.lock().unwrap(), "Vou ver.Pronto.");
    {
        let seen = seen.lock().unwrap();
        let names: Vec<_> = seen[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| &t["name"])
            .collect();
        assert_eq!(
            names,
            ["mcp__vortex__eco"],
            "nenhuma ferramenta do Claude Code"
        );
        assert!(seen[0]["system"]
            .to_string()
            .contains("Instruções do Vortex"));
        assert!(seen[0]["messages"].to_string().contains("mundo"));
        let results = seen.last().unwrap()["messages"].to_string();
        assert!(
            results.contains("resultado 1") && results.contains("resultado 2"),
            "{results}"
        );
        assert!(results.contains(r#""is_error":true"#));
    }

    let answer = claude
        .look("O que aparece?", vec![include_bytes!("pixel.jpg").to_vec()])
        .await;
    assert_eq!(answer.unwrap(), "Pronto.");
    let seen = seen.lock().unwrap();
    assert!(seen.last().unwrap()["messages"]
        .to_string()
        .contains("image/jpeg"));
}
