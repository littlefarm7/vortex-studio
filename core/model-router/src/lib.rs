//! Acesso aos modelos de IA.
//!
//! O resto do Vortex só conhece os tipos deste módulo. A biblioteca usada por
//! baixo (`opencode-ai`) não aparece em nenhuma assinatura pública.

mod account;
mod chat;
mod chatgpt;
mod claude_code;
mod mcp;
mod provider;

pub use account::{LoginRequest, LoginStore, OpencodeAccount};
pub use chat::{
    AssistantTurn, ChatMessage, ChatModel, Finish, StepOutput, StepRequest, TextSink, ToolCall,
    ToolResult, ToolSpec,
};
pub use chatgpt::{ChatGptAccount, ChatGptProfile, ChatGptStore};
pub use claude_code::sign_in as claude_code_sign_in;
pub use provider::{Connection, ProviderKind};

/// Falha ao falar com um provedor. A mensagem é exibida ao usuário.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct ModelError {
    pub code: &'static str,
    pub message: String,
}

impl ModelError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
