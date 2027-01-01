//! O agente do Vortex Studio.
//!
//! Uma chamada a [`Agent::run`] atende uma mensagem do usuário: monta o contexto
//! do canal, chama o modelo, executa as ferramentas pedidas e repete até haver
//! uma resposta final. Para cancelar, basta descartar o futuro; o que já foi
//! concluído fica gravado.

mod context;
mod editorial;
mod management;
mod production;
mod study;
mod tools;
mod video;

pub use production::{NarrateAhead, Studio};

use async_trait::async_trait;
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};
use vortex_model_router::{
    AssistantTurn, ChatMessage, ChatModel, Finish, ModelError, StepRequest, ToolCall, ToolResult,
};
use vortex_skill_factory::{SkillError, Skills};
use vortex_storage::{StorageError, Store};

/// Vezes em que a mesma ação pode falhar seguida. Modelos pequenos insistem sem fim.
const SAME_FAILURE: usize = 4;
/// Limite de chamadas ao modelo por mensagem, contra repetição sem fim.
const MAX_STEPS: usize = 50;
/// Um vídeo inteiro, da pesquisa ao pacote, sem parar para o usuário pedir que continue.
const MAX_STEPS_ALONE: usize = 150;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    Started {
        conversation_id: String,
    },
    Text {
        delta: String,
    },
    /// Uma ferramenta foi pedida. `summary` descreve a operação em português.
    ToolStarted {
        id: String,
        name: String,
        summary: String,
    },
    PermissionNeeded(PermissionRequest),
    ToolFinished {
        id: String,
        ok: bool,
        output: String,
    },
    /// Aviso ao usuário que não faz parte da resposta do modelo.
    Notice {
        text: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct PermissionRequest {
    pub id: String,
    pub title: String,
    /// O que será feito, por extenso: o comando exato ou o arquivo.
    pub detail: String,
}

/// Quem responde aos pedidos de autorização. No aplicativo, o usuário.
#[async_trait]
pub trait Permissions: Send + Sync {
    async fn ask(&self, request: &PermissionRequest) -> bool;
}

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Skill(#[from] SkillError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("{0}")]
    Invalid(String),
}

impl AgentError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(e) => e.code(),
            Self::Skill(e) => e.code(),
            Self::Model(e) => e.code,
            Self::Invalid(_) => "invalid",
        }
    }
}

/// Acesso à internet. `key` é a chave da busca geral, se o usuário tiver uma.
pub struct Research {
    pub web: vortex_research::Web,
    pub key: Option<String>,
}

pub type EventSink = Arc<dyn Fn(AgentEvent) + Send + Sync>;

pub struct Agent {
    store: Mutex<Store>,
    skills: Skills,
    research: Research,
    /// O que o usuário escreveu na conversa atual.
    user_text: Mutex<String>,
    model: Box<dyn ChatModel>,
    /// Descreve quadros. Sem ele, usa `model`.
    vision: Option<Box<dyn ChatModel>>,
    /// Sem ele, o agente planeja, mas não renderiza.
    studio: Option<Studio>,
    permissions: Arc<dyn Permissions>,
    /// O usuário autorizou tudo de antemão: não pergunta nada.
    autonomous: bool,
    /// Narração adiantada enquanto o agente planeja o visual.
    ahead: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Quantas vezes cada referência foi olhada de novo neste pedido.
    looks: Mutex<std::collections::HashMap<i64, u32>>,
    /// Referências estudadas neste pedido. Todas entram no molde.
    studied: Mutex<std::collections::BTreeSet<i64>>,
    emit: EventSink,
}

impl Drop for Agent {
    fn drop(&mut self) {
        if let Some(task) = self.ahead().take() {
            task.abort();
        }
    }
}

impl Agent {
    pub fn new(
        store: Store,
        skills: Skills,
        research: Research,
        model: Box<dyn ChatModel>,
        permissions: Arc<dyn Permissions>,
        emit: EventSink,
    ) -> Self {
        Self {
            store: Mutex::new(store),
            skills,
            research,
            user_text: Mutex::default(),
            model,
            vision: None,
            studio: None,
            permissions,
            autonomous: false,
            ahead: Mutex::default(),
            looks: Mutex::default(),
            studied: Mutex::default(),
            emit,
        }
    }

    /// Com `true`, o agente faz tudo sem pedir autorização. O que foi feito assim
    /// fica no histórico do canal.
    pub fn with_autonomy(mut self, autonomous: bool) -> Self {
        self.autonomous = autonomous;
        self
    }

    fn ahead(&self) -> MutexGuard<'_, Option<tokio::task::JoinHandle<()>>> {
        self.ahead.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Usa outro modelo para ver imagens.
    pub fn with_vision(mut self, model: Option<Box<dyn ChatModel>>) -> Self {
        self.vision = model;
        self
    }

    pub fn with_studio(mut self, studio: Studio) -> Self {
        self.studio = Some(studio);
        self
    }

    /// Atende `text` na conversa indicada, ou em uma nova.
    pub async fn run(
        &self,
        channel_id: &str,
        conversation_id: Option<&str>,
        text: &str,
    ) -> Result<(), AgentError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AgentError::Invalid("Escreva uma mensagem.".into()));
        }
        let conversation = match conversation_id {
            Some(id) => id.to_string(),
            None => {
                self.store()
                    .create_conversation(channel_id, &title_from(text))?
                    .id
            }
        };
        let conversation = conversation.as_str();
        self.save(
            channel_id,
            conversation,
            &ChatMessage::User { text: text.into() },
        )?;
        self.emit(AgentEvent::Started {
            conversation_id: conversation.into(),
        });

        // O começo do pedido fica igual durante toda a rodada.
        let skills = self.skills.available(channel_id)?;
        let system = context::system_prompt(&self.store(), channel_id, &skills, self.autonomous)?;
        let tools = self.tools();
        let fixed = system.len()
            + tools
                .iter()
                .map(|t| t.name.len() + t.description.len() + t.schema.to_string().len())
                .sum::<usize>();
        let budget = context::Budget::new(self.model.context_tokens().await, fixed);
        let stored = self.store().list_messages(channel_id, conversation)?;
        let (mut messages, trimmed) = context::prepare(stored, budget.history_chars)?;
        *self.user_text.lock().unwrap_or_else(|e| e.into_inner()) = messages
            .iter()
            .filter_map(|m| match m {
                ChatMessage::User { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        if trimmed {
            self.notice(
                "Esta conversa ficou maior que o contexto do modelo. As mensagens mais antigas não foram enviadas.",
            );
        }

        let steps = if self.autonomous {
            MAX_STEPS_ALONE
        } else {
            MAX_STEPS
        };
        let mut failing: (Vec<(String, serde_json::Value)>, usize) = (vec![], 0);
        for _ in 0..steps {
            let emit = self.emit.clone();
            let output = self
                .model
                .step(
                    StepRequest {
                        conversation,
                        system: &system,
                        messages: &messages,
                        tools: &tools,
                    },
                    Arc::new(move |delta| {
                        emit(AgentEvent::Text {
                            delta: delta.into(),
                        })
                    }),
                )
                .await?;

            let problem = match output.finish {
                Finish::Complete => None,
                Finish::Truncated => {
                    Some("A resposta foi cortada porque atingiu o limite de tamanho do modelo.")
                }
                Finish::Refused => {
                    Some("O provedor recusou este pedido pela política de uso dele.")
                }
                Finish::Failed => Some("O modelo encerrou a resposta com um erro."),
            };
            if let Some(problem) = problem {
                // Chamadas de uma resposta incompleta podem estar cortadas: não executa.
                if !output.turn.text.is_empty() {
                    let partial = AssistantTurn::new(output.turn.text, vec![]);
                    self.save(channel_id, conversation, &ChatMessage::Assistant(partial))?;
                }
                self.notice(problem);
                return Ok(());
            }

            let calls = output.turn.tool_calls.clone();
            if calls.is_empty() && output.turn.text.trim().is_empty() {
                self.notice("O modelo terminou sem escrever uma resposta. Tente de novo ou use outro modelo.");
                return Ok(());
            }
            let turn = ChatMessage::Assistant(output.turn);
            self.save(channel_id, conversation, &turn)?;
            messages.push(turn);
            if calls.is_empty() {
                return Ok(());
            }

            let mut results = Vec::with_capacity(calls.len());
            for call in &calls {
                results.push(
                    self.execute(channel_id, call, budget.tool_output_chars)
                        .await,
                );
            }
            let failed = results.iter().all(|r| r.is_error);
            let results = ChatMessage::ToolResults { results };
            // Excluir o próprio canal apaga também esta conversa.
            if self.store().get_channel(channel_id).is_err() {
                self.notice("O canal foi excluído. As ferramentas concluíram o pedido e esta conversa não pode mais ser gravada nele.");
                return Ok(());
            }
            self.save(channel_id, conversation, &results)?;
            messages.push(results);
            let tried = calls.into_iter().map(|c| (c.name, c.input)).collect();
            failing = match failed {
                true if failing.0 == tried => (tried, failing.1 + 1),
                true => (tried, 1),
                false => (vec![], 0),
            };
            if failing.1 == SAME_FAILURE {
                self.notice("O modelo repetiu a mesma ação com erro e foi interrompido. Explique o pedido de outro jeito ou use um modelo mais capaz.");
                return Ok(());
            }
        }
        self.notice(&format!(
            "O agente parou depois de {steps} etapas. Envie uma mensagem para continuar."
        ));
        Ok(())
    }

    async fn execute(&self, channel_id: &str, call: &ToolCall, limit: usize) -> ToolResult {
        self.emit(AgentEvent::ToolStarted {
            id: call.id.clone(),
            name: call.name.clone(),
            summary: tools::summary(call),
        });
        let (content, is_error) = match self.run_tool(channel_id, call, limit).await {
            Ok(content) => (content, false),
            Err(message) => (message, true),
        };
        self.emit(AgentEvent::ToolFinished {
            id: call.id.clone(),
            ok: !is_error,
            output: context::cut(&content, 4_000),
        });
        ToolResult {
            call_id: call.id.clone(),
            name: call.name.clone(),
            content,
            is_error,
        }
    }

    async fn authorize(&self, channel_id: &str, title: String, detail: String) -> bool {
        if self.autonomous {
            let detail = context::cut(&detail, 300);
            self.record(channel_id, "auto_approved", &format!("{title}: {detail}"));
            return true;
        }
        let request = PermissionRequest {
            id: uuid::Uuid::new_v4().to_string(),
            title,
            detail,
        };
        self.emit(AgentEvent::PermissionNeeded(request.clone()));
        self.permissions.ask(&request).await
    }

    fn save(
        &self,
        channel_id: &str,
        conversation: &str,
        message: &ChatMessage,
    ) -> Result<(), AgentError> {
        let value = serde_json::to_value(message).map_err(StorageError::from)?;
        Ok(self
            .store()
            .append_message(channel_id, conversation, &value)?)
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, event: AgentEvent) {
        (self.emit)(event);
    }

    fn notice(&self, text: &str) {
        self.emit(AgentEvent::Notice { text: text.into() });
    }
}

fn title_from(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    let mut title: String = line.chars().take(60).collect();
    if line.chars().count() > 60 {
        title.push('…');
    }
    title
}
