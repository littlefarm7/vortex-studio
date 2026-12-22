use crate::{provider::Connection, ModelError, ProviderKind};
use async_trait::async_trait;
use futures_util::StreamExt;
use opencode_ai as sdk;
use sdk::{
    schema::{
        events::EventStream,
        finish::FinishReason,
        messages::{AssistantContentPart, AssistantMessage, Message, ToolCallPart, ToolResultPart},
        tools::{ToolDefinition, ToolResultValue},
    },
    AiError, AiErrorReason, Client, Request, StreamEvent,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
}

/// Resposta do modelo como o provedor a enviou, com o raciocínio assinado.
/// Só pode ser reenviada dentro da mesma rodada, por isso nunca é gravada:
/// o Claude recusa raciocínio antigo se o começo da conversa mudou.
#[derive(Debug, Clone, PartialEq)]
struct RawTurn(AssistantMessage);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AssistantTurn {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(skip)]
    raw: Option<RawTurn>,
}

impl AssistantTurn {
    pub fn new(text: impl Into<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            text: text.into(),
            tool_calls,
            raw: None,
        }
    }
}

/// Mensagem neutra: a mesma conversa pode continuar em outro provedor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum ChatMessage {
    User { text: String },
    Assistant(AssistantTurn),
    ToolResults { results: Vec<ToolResult> },
}

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

pub struct StepRequest<'a> {
    pub system: &'a str,
    pub messages: &'a [ChatMessage],
    pub tools: &'a [ToolSpec],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Resposta completa, com ou sem chamadas de ferramenta.
    Complete,
    /// Cortada por limite de tamanho.
    Truncated,
    /// Recusada pela política do provedor.
    Refused,
    /// Terminou de forma que não permite confiar no conteúdo.
    Failed,
}

#[derive(Debug, Clone)]
pub struct StepOutput {
    pub turn: AssistantTurn,
    pub finish: Finish,
}

pub type TextSink = Arc<dyn Fn(&str) + Send + Sync>;

#[async_trait]
pub trait ChatModel: Send + Sync {
    /// Uma chamada ao modelo. `on_text` recebe o texto conforme ele chega.
    async fn step(
        &self,
        request: StepRequest<'_>,
        on_text: TextSink,
    ) -> Result<StepOutput, ModelError>;

    async fn context_tokens(&self) -> usize;
}

pub(crate) struct SdkModel {
    connection: Connection,
    client: Client,
    model: sdk::Model,
}

impl SdkModel {
    pub fn new(connection: Connection, model: sdk::Model) -> Result<Self, ModelError> {
        Ok(Self {
            connection,
            client: Client::default_http(),
            model,
        })
    }

    fn explain(&self, e: AiError) -> ModelError {
        let name = self.connection.kind().name();
        match e.reason() {
            AiErrorReason::Network { .. } => self.connection.unreachable(),
            AiErrorReason::Authentication => self.connection.bad_key(),
            AiErrorReason::ContextOverflow | AiErrorReason::PayloadTooLarge => ModelError::new(
                "context_overflow",
                "A conversa não cabe no contexto deste modelo. Comece uma nova conversa ou use um modelo com contexto maior.",
            ),
            AiErrorReason::RateLimit { .. } => ModelError::new(
                "rate_limit",
                format!("{name} atingiu o limite de pedidos. Aguarde um pouco e tente de novo."),
            ),
            AiErrorReason::QuotaExceeded { .. } => ModelError::new(
                "quota",
                format!("Sua conta em {name} está sem crédito ou atingiu o limite do plano."),
            ),
            AiErrorReason::Timeout { .. } => ModelError::new(
                "timeout",
                format!("{name} demorou demais para responder. Tente de novo."),
            ),
            _ => ModelError::new("provider", format!("{name}: {}", e.message())),
        }
    }
}

#[async_trait]
impl ChatModel for SdkModel {
    async fn step(
        &self,
        request: StepRequest<'_>,
        on_text: TextSink,
    ) -> Result<StepOutput, ModelError> {
        let mut call = Request::messages(
            self.model.clone(),
            request.messages.iter().map(to_sdk).collect::<Vec<_>>(),
        )
        .system(request.system)
        .tools(
            request
                .tools
                .iter()
                .map(|t| ToolDefinition::new(t.name, t.description, t.schema.clone())),
        );
        if self.connection.kind() == ProviderKind::Anthropic {
            // O limite inclui o raciocínio; o padrão da biblioteca é baixo para um agente.
            call = call.max_tokens(64_000);
        }

        let events = self
            .client
            .stream(call)
            .await
            .map_err(|e| self.explain(e))?;
        let observed = EventStream::new(events.inspect(move |event| {
            if let Ok(StreamEvent::TextDelta(delta)) = event {
                on_text(&delta.text);
            }
        }));
        let response = observed
            .collect_response()
            .await
            .map_err(|e| self.explain(e))?;

        let tool_calls = response
            .message
            .tool_calls()
            .into_iter()
            .map(|c| ToolCall {
                id: c.id.clone(),
                name: c.name.clone(),
                input: c.input.clone(),
            })
            .collect();
        Ok(StepOutput {
            finish: match response.finish.reason {
                FinishReason::Stop | FinishReason::ToolCalls => Finish::Complete,
                FinishReason::Length => Finish::Truncated,
                FinishReason::ContentFilter => Finish::Refused,
                _ => Finish::Failed,
            },
            turn: AssistantTurn {
                text: response.message.text(),
                tool_calls,
                raw: Some(RawTurn(response.message)),
            },
        })
    }

    async fn context_tokens(&self) -> usize {
        self.connection
            .context_tokens(self.model.id().as_str())
            .await
    }
}

fn to_sdk(message: &ChatMessage) -> Message {
    match message {
        ChatMessage::User { text } => Message::user(text),
        ChatMessage::Assistant(turn) => match &turn.raw {
            Some(raw) => Message::assistant(raw.0.clone()),
            None => {
                let text = (!turn.text.is_empty()).then(|| {
                    AssistantContentPart::Text(sdk::schema::messages::TextPart::new(&turn.text))
                });
                let calls = turn.tool_calls.iter().map(|c| {
                    AssistantContentPart::ToolCall(ToolCallPart::new(
                        &c.id,
                        &c.name,
                        c.input.clone(),
                    ))
                });
                Message::assistant_parts(text.into_iter().chain(calls))
            }
        },
        // Todos os resultados vão juntos, como o Claude exige.
        ChatMessage::ToolResults { results } => Message::tool_results(results.iter().map(|r| {
            let value = r.content.clone();
            let value = if r.is_error {
                ToolResultValue::Error { value }
            } else {
                ToolResultValue::Text { value }
            };
            ToolResultPart::new(&r.call_id, &r.name, value)
        })),
    }
}
