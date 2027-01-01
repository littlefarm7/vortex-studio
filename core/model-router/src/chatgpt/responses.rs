use super::{http, invalid, login_required, network, resource, ChatGptAccount, Result};
use crate::{
    AssistantTurn, ChatMessage, ChatModel, Finish, ModelError, StepOutput, StepRequest, TextSink,
    ToolCall,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::{sync::Arc, time::Duration};

fn failure(status: u16, code: &str) -> ModelError {
    match (status, code) {
        (401, _) => login_required(),
        (429, _) | (_, "subscription_sharing_usage_limit_exceeded") => ModelError::new(
            "rate_limit",
            "Limite do ChatGPT atingido. Confira o uso no ChatGPT ou aguarde a renovação.",
        ),
        (403, _) | (_, "subscription_sharing_usage_unavailable") => ModelError::new(
            "authentication",
            "Uso do plano indisponível. Confira as permissões e os limites do Vortex no ChatGPT.",
        ),
        _ => ModelError::new(
            "provider",
            "A OpenAI não concluiu o pedido. Confira o modelo escolhido e tente novamente.",
        ),
    }
}

async fn check(response: reqwest::Response) -> Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.json::<Value>().await.unwrap_or_default();
    Err(failure(
        status.as_u16(),
        body["error"]["code"].as_str().unwrap_or_default(),
    ))
}

impl ChatGptAccount {
    pub async fn models(&self) -> Result<Vec<(String, String)>> {
        let response = http()?
            .get(format!("{}/models", resource()))
            .bearer_auth(self.token(self.generation.load(Ordering::SeqCst)).await?)
            .send()
            .await
            .map_err(network)?;
        let body = check(response)
            .await?
            .json::<Value>()
            .await
            .map_err(|_| invalid())?;
        Ok(body["models"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .filter(|m| m["visibility"] == "list")
            .filter_map(|m| {
                let slug = m["slug"].as_str()?;
                Some((
                    slug.into(),
                    m["display_name"].as_str().unwrap_or(slug).into(),
                ))
            })
            .collect())
    }
}

pub(crate) struct ChatGptModel {
    generation: usize,
    account: Arc<ChatGptAccount>,
    model: String,
}

fn request_body(request: StepRequest<'_>) -> Value {
    let mut input = Vec::new();
    for message in request.messages {
        match message {
            ChatMessage::User { text } => input.push(json!({"role":"user","content":text})),
            ChatMessage::Assistant(turn) => {
                if !turn.text.is_empty() {
                    input.push(json!({"role":"assistant","content":turn.text}));
                }
                for call in &turn.tool_calls {
                    input.push(
                        json!({"type":"function_call","namespace":"vortex","name":call.name,
                        "call_id":call.id,"arguments":call.input.to_string()}),
                    );
                }
            }
            ChatMessage::ToolResults { results } => {
                for result in results {
                    input.push(json!({"type":"function_call_output","call_id":result.call_id,"output":result.content}));
                }
            }
        }
    }
    let mut body = json!({"input":input,"instructions":request.system});
    if !request.tools.is_empty() {
        let tools: Vec<_> = request.tools.iter().map(|t| json!({
            "type":"function","name":t.name,"description":t.description,"parameters":t.schema,"strict":false
        })).collect();
        body["tools"] = json!([{"type":"namespace","name":"vortex","description":"Ferramentas do Vortex Studio","tools":tools}]);
    }
    body
}

fn completed(response: &Value) -> Result<StepOutput> {
    let mut turn = AssistantTurn::default();
    let mut finish = Finish::Complete;
    for item in response["output"].as_array().ok_or_else(invalid)? {
        match item["type"].as_str() {
            Some("message") => {
                for part in item["content"].as_array().ok_or_else(invalid)? {
                    if let Some(text) = part["text"].as_str() {
                        turn.text.push_str(text);
                    }
                    if let Some(reason) = part["refusal"].as_str() {
                        finish = Finish::Refused;
                        turn.text.push_str(reason);
                    }
                }
            }
            Some("function_call") => turn.tool_calls.push(ToolCall {
                id: item["call_id"].as_str().ok_or_else(invalid)?.into(),
                name: item["name"].as_str().ok_or_else(invalid)?.into(),
                input: serde_json::from_str(item["arguments"].as_str().ok_or_else(invalid)?)
                    .map_err(|_| invalid())?,
            }),
            _ => {}
        }
    }
    if turn.text.is_empty() && turn.tool_calls.is_empty() {
        return Err(invalid());
    }
    Ok(StepOutput { turn, finish })
}

impl ChatGptModel {
    pub(crate) fn new(account: Arc<ChatGptAccount>, model: &str) -> Self {
        Self {
            generation: account.generation.load(Ordering::SeqCst),
            account,
            model: model.into(),
        }
    }

    async fn send(&self, mut body: Value, sink: TextSink) -> Result<StepOutput> {
        body["model"] = json!(self.model);
        body["stream"] = json!(true);
        body["store"] = json!(false);
        let response = http()?
            .post(format!("{}/responses", resource()))
            .bearer_auth(self.account.token(self.generation).await?)
            .timeout(Duration::from_secs(600))
            .json(&body)
            .send()
            .await
            .map_err(network)?;
        Self::consume(check(response).await?, sink).await
    }

    async fn consume(response: reqwest::Response, sink: TextSink) -> Result<StepOutput> {
        let mut events = response.bytes_stream().eventsource();
        let interrupted = || {
            ModelError::new(
                "provider",
                "A resposta do ChatGPT foi interrompida. Tente novamente.",
            )
        };
        while let Some(event) = events.next().await {
            let event = event.map_err(|_| interrupted())?;
            let data: Value = serde_json::from_str(&event.data).map_err(|_| invalid())?;
            match data["type"].as_str() {
                Some("response.output_text.delta") => {
                    sink(data["delta"].as_str().unwrap_or_default())
                }
                Some("response.completed") => return completed(&data["response"]),
                Some("response.incomplete") => return Err(interrupted()),
                Some("error" | "response.failed") => {
                    return Err(failure(
                        0,
                        data["response"]["error"]["code"]
                            .as_str()
                            .or(data["code"].as_str())
                            .unwrap_or_default(),
                    ))
                }
                _ => {}
            }
        }
        Err(interrupted())
    }
}

#[async_trait::async_trait]
impl ChatModel for ChatGptModel {
    async fn context_tokens(&self) -> usize {
        120_000
    }

    async fn step(&self, request: StepRequest<'_>, on_text: TextSink) -> Result<StepOutput> {
        self.send(request_body(request), on_text).await
    }

    async fn look(&self, prompt: &str, images: Vec<Vec<u8>>) -> Result<String> {
        let mut content = vec![json!({"type":"input_text","text":prompt})];
        for image in images {
            content.push(json!({"type":"input_image","image_url":format!("data:image/jpeg;base64,{}",STANDARD.encode(image))}));
        }
        let result = self
            .send(
                json!({"input":[{"role":"user","content":content}]}),
                Arc::new(|_| {}),
            )
            .await?;
        if result.finish != Finish::Complete {
            return Err(failure(0, ""));
        }
        Ok(result.turn.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stream_requires_completed_even_after_text() {
        let delta = json!({"type":"response.output_text.delta","delta":"Oi"});
        let completed = json!({"type":"response.completed","response":{"output":[
            {"type":"message","content":[{"type":"output_text","text":"Oi"}]}
        ]}});
        let failed = json!({"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded"}}});
        for (last, expected) in [
            (Some(completed), None),
            (Some(failed), Some("rate_limit")),
            (None, Some("provider")),
        ] {
            let mut events = format!("data: {delta}\n\n");
            if let Some(last) = last {
                events.push_str(&format!("data: {last}\n\n"));
            }
            let response = axum::http::Response::new(events);
            let result =
                ChatGptModel::consume(response.into(), Arc::new(|s| assert_eq!(s, "Oi"))).await;
            if let Some(code) = expected {
                assert_eq!(result.unwrap_err().code, code);
            } else {
                assert_eq!(result.unwrap().turn.text, "Oi");
            }
        }
    }
    #[test]
    fn tool_call_round_trip() {
        let output = completed(&json!({"output":[{"type":"function_call","name":"read","call_id":"c1","arguments":"{\"i\":2}"}]})).unwrap();
        assert_eq!(output.turn.tool_calls[0].input["i"], 2);
        let body = request_body(StepRequest {
            conversation: "c",
            system: "s",
            messages: &[
                ChatMessage::Assistant(output.turn),
                ChatMessage::ToolResults {
                    results: vec![crate::ToolResult {
                        name: "read".into(),
                        call_id: "c1".into(),
                        content: "ok".into(),
                        is_error: false,
                    }],
                },
            ],
            tools: &[],
        });
        assert_eq!(body["input"][0]["namespace"], "vortex");
        assert_eq!(body["input"][1]["call_id"], "c1");
        assert_eq!(body["input"][1]["output"], "ok");
    }
}
