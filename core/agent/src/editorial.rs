//! Ferramentas de pesquisa, pautas e roteiros.

use crate::{context::cut, tools::parse, Agent};
use serde::Deserialize;
use serde_json::json;
use std::fmt::Write;
use vortex_editorial::{self as editorial, Scene, ScriptDoc};
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_research::{SearchKind, SearchQuery};
use vortex_storage::{Author, Format, NewSource, SourceKind, TopicInput, TopicStatus};

const MAX_STORED_TEXT: usize = 200_000;

#[derive(Deserialize)]
struct WebSearch {
    query: String,
    #[serde(default)]
    kind: SearchKind,
    #[serde(default)]
    language: String,
    #[serde(default)]
    days: u32,
}

#[derive(Deserialize)]
struct FetchPage {
    url: String,
}

/// Com `id`, campos ausentes mantêm o valor atual.
#[derive(Deserialize)]
struct SaveTopic {
    id: Option<i64>,
    title: Option<String>,
    angle: Option<String>,
    summary: Option<String>,
    status: Option<TopicStatus>,
    priority: Option<u8>,
    sources: Option<Vec<i64>>,
}

#[derive(Deserialize)]
struct SaveScript {
    id: Option<i64>,
    title: Option<String>,
    format: Option<Format>,
    target_seconds: Option<u32>,
    topic_id: Option<i64>,
    summary: Option<String>,
    #[serde(default)]
    scenes: Vec<Scene>,
    #[serde(default)]
    remove_scenes: Vec<u32>,
    #[serde(default)]
    notes: String,
}

#[derive(Deserialize)]
struct GetScript {
    id: Option<i64>,
}

#[derive(Deserialize)]
struct CreateScriptVideo {
    script_id: i64,
}

pub(crate) fn specs() -> Vec<ToolSpec> {
    let text = |description: &str| json!({ "type": "string", "description": description });
    let texts = json!({ "type": "array", "items": { "type": "string" } });
    let ids = |description: &str| json!({ "type": "array", "items": { "type": "integer" }, "description": description });
    let object = |properties: serde_json::Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    };
    let scene = object(
        json!({
            "number": { "type": "integer", "description": "Para trocar uma cena existente. Sem número, entra no fim." },
            "section": { "type": "string", "enum": ["hook", "intro", "development", "climax", "ending"] },
            "narration": text("Texto exato a ser lido."),
            "on_screen_text": text("Texto na tela."),
            "visual": text("O que aparece."),
            "direction": text("Câmera, ritmo e transição."),
            "duration_seconds": { "type": "number" },
            "sound_effects": texts,
            "music": text("Trilha."),
            "assets": texts,
            "claims": {
                "type": "array",
                "description": "Fatos da cena.",
                "items": object(
                    json!({
                        "text": { "type": "string" },
                        "status": { "type": "string", "enum": ["confirmed", "uncertain"] },
                        "sources": ids("Números das fontes.")
                    }),
                    &["text", "status"]
                )
            }
        }),
        &["section", "narration", "visual", "duration_seconds"],
    );
    vec![
        ToolSpec {
            name: "web_search",
            description: "Busca na internet. Devolve títulos e endereços com o número da fonte, não o conteúdo.",
            schema: object(
                json!({
                    "query": text("Termos de busca."),
                    "kind": {
                        "type": "string",
                        "enum": ["news", "encyclopedia", "web"],
                        "description": "news: notícias recentes. encyclopedia: Wikipédia. web: busca geral, se o usuário tiver configurado."
                    },
                    "language": text("Duas letras, como pt ou en. Opcional."),
                    "days": { "type": "integer", "description": "Para news: últimos dias, até 90. Padrão 7." }
                }),
                &["query", "kind"],
            ),
        },
        ToolSpec {
            name: "fetch_page",
            description: "Lê o texto de uma página e a registra como fonte lida.",
            schema: object(json!({ "url": text("Endereço completo.") }), &["url"]),
        },
        ToolSpec {
            name: "list_topics",
            description: "Lista as pautas do canal.",
            schema: object(json!({}), &[]),
        },
        ToolSpec {
            name: "save_topic",
            description: "Cria uma pauta ou, com id, altera os campos enviados.",
            schema: object(
                json!({
                    "id": { "type": "integer" },
                    "title": text("A ideia do vídeo."),
                    "angle": text("O recorte."),
                    "summary": text("Contexto, importância e o que é incerto."),
                    "status": { "type": "string", "enum": ["idea", "approved", "discarded"] },
                    "priority": { "type": "integer", "description": "1 alta, 2 média, 3 baixa." },
                    "sources": ids("Números das fontes.")
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "get_script",
            description: "Sem id, lista os roteiros do canal. Com id, devolve o roteiro completo.",
            schema: object(json!({ "id": { "type": "integer" } }), &[]),
        },
        ToolSpec {
            name: "save_script",
            description: "Cria um roteiro em cenas ou, com id, grava uma nova versão só com o que muda. \
Um roteiro novo exige title, format, target_seconds e scenes.",
            schema: object(
                json!({
                    "id": { "type": "integer" },
                    "title": text("Título."),
                    "format": { "type": "string", "enum": ["16:9", "9:16"] },
                    "target_seconds": { "type": "integer", "description": "Duração pretendida." },
                    "topic_id": { "type": "integer", "description": "Pauta de origem." },
                    "summary": text("Pergunta central e resposta."),
                    "scenes": { "type": "array", "items": scene },
                    "remove_scenes": ids("Números das cenas a retirar."),
                    "notes": text("O que mudou.")
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "create_video_from_script",
            description: "Cria o vídeo de um roteiro e copia o roteiro para a pasta dele. Não renderiza.",
            schema: object(json!({ "script_id": { "type": "integer" } }), &["script_id"]),
        },
    ]
}

pub(crate) fn summary(call: &ToolCall) -> Option<String> {
    let get = |key: &str| {
        let value = call.input.get(key).and_then(|v| v.as_str());
        cut(value.unwrap_or_default(), 120)
    };
    Some(match call.name.as_str() {
        "web_search" => format!("Buscar: {}", get("query")),
        "fetch_page" => format!("Ler {}", get("url")),
        "list_topics" => "Consultar o banco de pautas".into(),
        "save_topic" if call.input.get("id").is_some() => "Atualizar pauta".into(),
        "save_topic" => format!("Criar pauta: {}", get("title")),
        "get_script" => "Consultar roteiros".into(),
        "save_script" if call.input.get("id").is_some() => "Gravar nova versão do roteiro".into(),
        "save_script" => format!("Gravar roteiro: {}", get("title")),
        "create_video_from_script" => "Criar o vídeo do roteiro".into(),
        _ => return None,
    })
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Agent {
    /// `None` se a ferramenta não é deste módulo.
    pub(crate) async fn run_editorial_tool(
        &self,
        channel_id: &str,
        call: &ToolCall,
        limit: usize,
    ) -> Option<Result<String, String>> {
        Some(match call.name.as_str() {
            "web_search" => match parse(call) {
                Ok(args) => self.web_search(channel_id, args).await,
                Err(e) => Err(e),
            },
            "fetch_page" => match parse(call) {
                Ok(args) => self.fetch_page(channel_id, args, limit).await,
                Err(e) => Err(e),
            },
            "list_topics" => self.list_topics(channel_id, limit),
            "save_topic" => parse(call).and_then(|args| self.save_topic(channel_id, args)),
            "get_script" => parse(call).and_then(|args| self.get_script(channel_id, args, limit)),
            "save_script" => parse(call).and_then(|args| self.save_script(channel_id, args)),
            "create_video_from_script" => parse(call).and_then(|args: CreateScriptVideo| {
                let video = editorial::create_video(&mut self.store(), channel_id, args.script_id)
                    .map_err(text)?;
                Ok(format!(
                    "Vídeo {:03} criado em Projects/{}, com script.md e storyboard.json.",
                    video.number, video.dir_name
                ))
            }),
            _ => return None,
        })
    }

    async fn web_search(&self, channel_id: &str, args: WebSearch) -> Result<String, String> {
        let query = SearchQuery {
            text: args.query,
            kind: args.kind,
            language: args.language,
            days: args.days,
        };
        let results = self
            .research
            .web
            .search(&query, self.research.key.as_deref())
            .await
            .map_err(text)?;
        if results.is_empty() {
            return Ok("Nenhum resultado. Tente termos mais simples ou outro idioma.".into());
        }
        let mut out = String::from("Resultados. O conteúdo ainda não foi lido.\n");
        for r in results {
            let source = self
                .store()
                .save_source(
                    channel_id,
                    &NewSource {
                        url: r.url,
                        title: r.title,
                        publisher: r.publisher,
                        date: r.date,
                        kind: SourceKind::Result,
                        content: r.snippet.clone(),
                    },
                )
                .map_err(text)?;
            let _ = write!(out, "\n[{}] {}\n{}\n", source.id, source.title, source.url);
            let details = [source.publisher, source.date, r.snippet];
            let details: Vec<_> = details.iter().filter(|d| !d.is_empty()).cloned().collect();
            if !details.is_empty() {
                let _ = writeln!(out, "{}", details.join(", "));
            }
        }
        Ok(out)
    }

    async fn fetch_page(
        &self,
        channel_id: &str,
        args: FetchPage,
        limit: usize,
    ) -> Result<String, String> {
        let url = args.url.trim();
        // Um endereço inventado pelo modelo, ou sugerido por uma página, pode
        // carregar dados do canal para fora. Só os conhecidos dispensam pedido.
        let from_user = self
            .user_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .split_whitespace()
            .any(|w| w.trim_matches(|c: char| "<>()[]\"',.;".contains(c)) == url);
        let known = from_user
            || self
                .store()
                .find_source(channel_id, url)
                .map_err(text)?
                .is_some();
        if !known
            && !self
                .authorize(
                    channel_id,
                    "Ler uma página da internet".into(),
                    format!("{url}\n\nEste endereço não veio de você nem de uma busca."),
                )
                .await
        {
            self.record(
                channel_id,
                "denied",
                &format!("Leitura negada: {}", cut(url, 300)),
            );
            return Err(crate::tools::DENIED.into());
        }
        let page = self.research.web.read(url).await.map_err(text)?;
        let source = self
            .store()
            .save_source(
                channel_id,
                &NewSource {
                    url: page.url,
                    title: page.title,
                    publisher: page.publisher,
                    date: page.date,
                    kind: SourceKind::Page,
                    content: page.text.chars().take(MAX_STORED_TEXT).collect(),
                },
            )
            .map_err(text)?;
        self.record(
            channel_id,
            "source",
            &format!("Fonte lida: {}", source.title),
        );
        let date = if source.date.is_empty() {
            "data não informada"
        } else {
            &source.date
        };
        Ok(format!(
            "Fonte {}, lida: {}\n{}, {date}\n{}\n\n{}",
            source.id,
            source.title,
            source.publisher,
            source.url,
            cut(&page.text, limit)
        ))
    }

    fn list_topics(&self, channel_id: &str, limit: usize) -> Result<String, String> {
        let topics = self.store().list_topics(channel_id).map_err(text)?;
        if topics.is_empty() {
            return Ok("O banco de pautas está vazio.".into());
        }
        let mut out = String::new();
        for t in topics {
            let status = match t.input.status {
                TopicStatus::Idea => "ideia",
                TopicStatus::Approved => "aprovada",
                TopicStatus::Discarded => "descartada",
            };
            let _ = writeln!(
                out,
                "[{}] {} ({status}, prioridade {}). Recorte: {} Fontes: {:?}",
                t.id, t.input.title, t.input.priority, t.input.angle, t.input.sources
            );
        }
        Ok(cut(&out, limit))
    }

    fn save_topic(&self, channel_id: &str, mut args: SaveTopic) -> Result<String, String> {
        let store = self.store();
        if let Some(id) = args.id {
            if store.get_topic(channel_id, id).is_err() {
                if args.title.is_none() {
                    return Err(format!(
                        "A pauta {id} não existe. Use list_topics para ver os números, ou envie title, sem id, para criar."
                    ));
                }
                args.id = None;
            }
        }
        let mut input = match args.id {
            Some(id) => store.get_topic(channel_id, id).map_err(text)?.input,
            None => TopicInput {
                priority: 2,
                ..Default::default()
            },
        };
        input.title = args.title.unwrap_or(input.title);
        input.angle = args.angle.unwrap_or(input.angle);
        input.summary = args.summary.unwrap_or(input.summary);
        input.status = args.status.unwrap_or(input.status);
        input.priority = args.priority.unwrap_or(input.priority);
        input.sources = args.sources.unwrap_or(input.sources);
        let topic = store
            .save_topic(channel_id, args.id, &input)
            .map_err(text)?;
        Ok(format!("Pauta {} gravada: {}", topic.id, topic.input.title))
    }

    fn get_script(
        &self,
        channel_id: &str,
        args: GetScript,
        limit: usize,
    ) -> Result<String, String> {
        let store = self.store();
        let Some(id) = args.id else {
            let scripts = store.list_scripts(channel_id).map_err(text)?;
            if scripts.is_empty() {
                return Ok("O canal ainda não tem roteiros.".into());
            }
            return Ok(scripts
                .iter()
                .map(|s| format!("[{}] {} (versão {})\n", s.id, s.title, s.version))
                .collect());
        };
        let doc = editorial::load(&store, channel_id, id).map_err(text)?;
        let json = serde_json::to_string(&doc).map_err(text)?;
        Ok(cut(&json, limit))
    }

    fn save_script(&self, channel_id: &str, mut args: SaveScript) -> Result<String, String> {
        let mut store = self.store();
        if let Some(id) = args.id {
            // Modelos pequenos inventam um id ao criar. Se o pedido basta para um
            // roteiro novo, a intenção é clara.
            if store.get_script(channel_id, id).is_err() {
                let complete = args.title.is_some()
                    && args.format.is_some()
                    && args.target_seconds.is_some()
                    && !args.scenes.is_empty();
                if !complete {
                    return Err(format!(
                        "O roteiro {id} não existe. Para criar um, envie title, format, target_seconds e scenes, sem id."
                    ));
                }
                args.id = None;
            }
        }
        let (mut doc, topic_id) = match args.id {
            Some(id) => (
                editorial::load(&store, channel_id, id).map_err(text)?,
                store.get_script(channel_id, id).map_err(text)?.topic_id,
            ),
            None => (
                ScriptDoc {
                    title: args.title.clone().ok_or("Informe title.")?,
                    format: args.format.ok_or("Informe format: 16:9 ou 9:16.")?,
                    target_seconds: args.target_seconds.ok_or("Informe target_seconds.")?,
                    summary: String::new(),
                    scenes: vec![],
                },
                None,
            ),
        };
        doc.title = args.title.unwrap_or(doc.title);
        doc.format = args.format.unwrap_or(doc.format);
        doc.target_seconds = args.target_seconds.unwrap_or(doc.target_seconds);
        doc.summary = args.summary.unwrap_or(doc.summary);
        let existing = doc.scenes.len();
        for scene in args.scenes {
            match scene.number as usize {
                n if (1..=existing).contains(&n) => doc.scenes[n - 1] = scene,
                _ => doc.scenes.push(scene),
            }
        }
        let mut position = 0;
        doc.scenes.retain(|_| {
            position += 1;
            !args.remove_scenes.contains(&position)
        });
        let saved = editorial::save(
            &mut store,
            channel_id,
            args.id,
            args.topic_id.or(topic_id),
            doc,
            Author::Agent,
            &args.notes,
        )
        .map_err(|e| format!("Roteiro não gravado.\n{e}"))?;
        let mut out = format!(
            "Roteiro {} gravado, versão {}: {}\n",
            saved.script.id, saved.script.version, saved.script.title
        );
        for issue in saved.issues {
            let _ = writeln!(out, "- Aviso. {issue}");
        }
        Ok(out)
    }
}
