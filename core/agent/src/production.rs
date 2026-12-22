//! Ferramentas de produção, renderização e pacote de publicação.

use crate::{context::cut, tools::parse, Agent};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fmt::Write, sync::Arc};
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_production::{
    self as production, Chapter, Engine, Layer, Level, Music, Narrator, PlanDoc, RenderOptions,
    SoundEffect, Transition, Voice,
};
use vortex_storage::{Author, Format, Project};

const MAX_IMAGES: usize = 4;

/// Motor de vídeo e voz configurados pelo usuário.
pub struct Studio {
    pub engine: Engine,
    pub voice: Voice,
    pub narrator: Narrator,
}

#[derive(Deserialize)]
struct Video {
    video: u32,
}

#[derive(Deserialize)]
struct SceneChange {
    number: u32,
    duration_seconds: Option<f64>,
    transition: Option<Transition>,
    layers: Option<Vec<Layer>>,
    sound_effects: Option<Vec<SoundEffect>>,
}

#[derive(Deserialize)]
struct SaveProduction {
    video: u32,
    style: Option<Value>,
    captions: Option<bool>,
    music: Option<Music>,
    #[serde(default)]
    scenes: Vec<SceneChange>,
    #[serde(default)]
    notes: String,
}

#[derive(Deserialize)]
struct LookAtScenes {
    video: u32,
    scenes: Vec<u32>,
    #[serde(default)]
    question: String,
}

#[derive(Deserialize)]
struct RenderVideo {
    video: u32,
    format: Option<Format>,
}

#[derive(Deserialize)]
struct SavePackage {
    video: u32,
    title: Option<String>,
    alternatives: Option<Vec<String>>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    chapters: Option<Vec<Chapter>>,
    thumbnail_layers: Option<Vec<Layer>>,
}

pub(crate) fn specs() -> Vec<ToolSpec> {
    let object = |properties: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    };
    let video = json!({ "type": "integer", "description": "Número do vídeo." });
    let numbers = json!({ "type": "array", "items": { "type": "integer" } });
    let texts = json!({ "type": "array", "items": { "type": "string" } });
    // O formato das camadas está na Skill video-production: aqui ocuparia
    // contexto em toda conversa.
    let layers = json!({
        "type": "array",
        "items": { "type": "object", "properties": { "type": { "type": "string" } }, "required": ["type"] },
        "description": "Camadas, de trás para a frente. Formato na Skill video-production."
    });
    vec![
        ToolSpec {
            name: "get_production",
            description: "Devolve o plano de produção de um vídeo, os materiais do canal e o último relatório.",
            schema: object(json!({ "video": video }), &["video"]),
        },
        ToolSpec {
            name: "save_production",
            description: "Grava uma nova versão do plano com as mudanças enviadas. A narração vem do roteiro e só muda por save_script.",
            schema: object(
                json!({
                    "video": video,
                    "style": object(
                        json!({
                            "background": { "type": "string" },
                            "text": { "type": "string" },
                            "accent": { "type": "string" }
                        }),
                        &[]
                    ),
                    "captions": { "type": "boolean" },
                    "music": object(
                        json!({ "file": { "type": "string" }, "volume": { "type": "number" } }),
                        &["file", "volume"]
                    ),
                    "scenes": {
                        "type": "array",
                        "items": object(
                            json!({
                                "number": { "type": "integer" },
                                "duration_seconds": { "type": "number" },
                                "transition": { "type": "string", "enum": ["cut", "fade", "wipe", "slide"] },
                                "layers": layers,
                                "sound_effects": {
                                    "type": "array",
                                    "items": object(
                                        json!({
                                            "file": { "type": "string" },
                                            "at": { "type": "number" },
                                            "volume": { "type": "number" }
                                        }),
                                        &["file"]
                                    )
                                }
                            }),
                            &["number"]
                        )
                    },
                    "notes": { "type": "string" }
                }),
                &["video"],
            ),
        },
        ToolSpec {
            name: "preview_scenes",
            description: "Desenha até 4 cenas e pergunta a um modelo com visão sobre elas. Também aponta textos cortados.",
            schema: object(
                json!({ "video": video, "scenes": numbers, "question": { "type": "string" } }),
                &["video", "scenes"],
            ),
        },
        ToolSpec {
            name: "render_video",
            description: "Gera a narração, renderiza em 1080p, inspeciona e devolve o relatório. Demora.",
            schema: object(
                json!({ "video": video, "format": { "type": "string", "enum": ["16:9", "9:16"] } }),
                &["video"],
            ),
        },
        ToolSpec {
            name: "inspect_render",
            description: "Mostra a um modelo com visão quadros de até 4 cenas do último vídeo renderizado.",
            schema: object(
                json!({ "video": video, "scenes": numbers, "question": { "type": "string" } }),
                &["video", "scenes"],
            ),
        },
        ToolSpec {
            name: "get_package",
            description: "Devolve título, descrição, tags, capítulos e thumbnail de um vídeo.",
            schema: object(json!({ "video": video }), &["video"]),
        },
        ToolSpec {
            name: "save_package",
            description: "Grava o pacote de publicação com as mudanças enviadas e desenha a thumbnail.",
            schema: object(
                json!({
                    "video": video,
                    "title": { "type": "string" },
                    "alternatives": texts,
                    "description": { "type": "string" },
                    "tags": texts,
                    "chapters": {
                        "type": "array",
                        "items": object(
                            json!({ "seconds": { "type": "number" }, "label": { "type": "string" } }),
                            &["seconds", "label"]
                        )
                    },
                    "thumbnail_layers": layers
                }),
                &["video"],
            ),
        },
    ]
}

pub(crate) fn summary(call: &ToolCall) -> Option<String> {
    let video = call.input.get("video").and_then(Value::as_u64).unwrap_or(0);
    Some(match call.name.as_str() {
        "get_production" => format!("Consultar a produção do vídeo {video:03}"),
        "save_production" => format!("Gravar o plano do vídeo {video:03}"),
        "preview_scenes" => format!("Conferir cenas do vídeo {video:03}"),
        "render_video" => format!("Renderizar o vídeo {video:03}"),
        "inspect_render" => format!("Inspecionar o vídeo {video:03}"),
        "get_package" => format!("Consultar o pacote do vídeo {video:03}"),
        "save_package" => format!("Gravar o pacote do vídeo {video:03}"),
        _ => return None,
    })
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

const LOOK: &str = "Descreva só o que está visível em cada imagem, nesta ordem. Aponte texto cortado ou ilegível, \
elementos sobrepostos, áreas vazias e falta de contraste. Responda em português.";

impl Agent {
    /// `None` se a ferramenta não é deste módulo.
    pub(crate) async fn run_production_tool(
        &self,
        channel_id: &str,
        call: &ToolCall,
        limit: usize,
    ) -> Option<Result<String, String>> {
        macro_rules! run {
            ($method:ident $(, $extra:expr)*) => {
                match parse(call) {
                    Ok(args) => self.$method(channel_id, args $(, $extra)*).await,
                    Err(e) => Err(e),
                }
            };
        }
        Some(match call.name.as_str() {
            "get_production" => run!(get_production, limit),
            "save_production" => run!(save_production),
            "preview_scenes" => run!(preview_scenes),
            "render_video" => run!(render_video),
            "inspect_render" => run!(inspect_render),
            "get_package" => run!(get_package),
            "save_package" => run!(save_package),
            _ => return None,
        })
    }

    fn studio(&self) -> Result<&Studio, String> {
        self.studio
            .as_ref()
            .ok_or("O motor de vídeo não está disponível.".into())
    }

    fn video(&self, channel_id: &str, number: u32) -> Result<Project, String> {
        self.store()
            .list_projects()
            .map_err(text)?
            .into_iter()
            .find(|p| p.channel_id == channel_id && p.number == number)
            .ok_or(format!(
                "O vídeo {number} não existe. Crie-o com create_video_from_script."
            ))
    }

    async fn get_production(
        &self,
        channel_id: &str,
        args: Video,
        limit: usize,
    ) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let mut store = self.store();
        let (version, plan) =
            production::load_or_create(&mut store, channel_id, &video.id).map_err(text)?;
        let dir = store.channel_dir(channel_id).map_err(text)?;
        let mut out = format!("Plano do vídeo {:03}, versão {version}.\n", video.number);
        if let Some(script) = store.project_script(channel_id, &video.id).map_err(text)? {
            let _ = writeln!(out, "Roteiro {}, versão {}.", script.id, script.version);
            if script.version != plan.script_version {
                let _ = writeln!(
                    out,
                    "O plano usa a versão {} do roteiro. O usuário pode atualizá-lo na tela do vídeo.",
                    plan.script_version
                );
            }
        }
        let assets = production::list_assets(&dir).map_err(text)?;
        out.push_str("Materiais:");
        for asset in assets.iter().take(60) {
            let _ = write!(out, " {};", asset.path);
        }
        if assets.is_empty() {
            out.push_str(" nenhum.");
        }
        for finding in production::check(&plan, &dir).map_err(text)? {
            let _ = write!(out, "\n- {finding}");
        }
        if let Some(render) = store
            .list_renders(channel_id, &video.id)
            .map_err(text)?
            .first()
        {
            let _ = write!(
                out,
                "\nÚltima renderização, do plano {}: {}",
                render.plan_version, render.report["findings"]
            );
        }
        let json = serde_json::to_string(&plan).map_err(text)?;
        let _ = write!(out, "\n\n{json}");
        Ok(cut(&out, limit))
    }

    async fn save_production(
        &self,
        channel_id: &str,
        args: SaveProduction,
    ) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let mut store = self.store();
        let (_, plan) =
            production::load_or_create(&mut store, channel_id, &video.id).map_err(text)?;
        let mut plan: PlanDoc = plan;
        if let Some(changes) = args.style {
            let mut style = json!(plan.style);
            crate::video::merge(&mut style, changes);
            plan.style = serde_json::from_value(style).map_err(text)?;
        }
        plan.captions = args.captions.unwrap_or(plan.captions);
        plan.music = args.music.or(plan.music);
        for change in args.scenes {
            let total = plan.scenes.len();
            let Some(scene) = plan.scenes.iter_mut().find(|s| s.number == change.number) else {
                return Err(format!(
                    "A cena {} não existe. O roteiro tem {total} cenas; mude-as com save_script.",
                    change.number
                ));
            };
            scene.duration_seconds = change.duration_seconds.unwrap_or(scene.duration_seconds);
            scene.transition = change.transition.unwrap_or(scene.transition);
            if let Some(layers) = change.layers {
                scene.layers = layers;
            }
            if let Some(effects) = change.sound_effects {
                scene.sound_effects = effects;
            }
        }
        let (version, warnings) = production::save(
            &mut store,
            channel_id,
            &video.id,
            plan,
            Author::Agent,
            &args.notes,
        )
        .map_err(|e| format!("Plano não gravado.\n{e}"))?;
        let mut out = format!("Plano gravado, versão {version}.");
        for warning in warnings {
            let _ = write!(out, "\n- Aviso. {warning}");
        }
        Ok(out)
    }

    /// Descreve as imagens. Sem um modelo com visão, devolve o motivo como texto:
    /// os avisos do motor continuam úteis.
    async fn describe(&self, images: Vec<(u32, Vec<u8>)>, question: &str) -> String {
        let scenes: Vec<String> = images.iter().map(|(n, _)| n.to_string()).collect();
        let prompt = format!(
            "As imagens são as cenas {}. {LOOK}\n\n{question}",
            scenes.join(", ")
        );
        let images = images.into_iter().map(|(_, jpeg)| jpeg).collect();
        let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
        match model.look(&prompt, images).await {
            Ok(answer) if !answer.trim().is_empty() => answer,
            Ok(_) => "O modelo com visão não respondeu.".into(),
            Err(e) => format!("As imagens não foram vistas: {e}"),
        }
    }

    async fn preview_scenes(&self, channel_id: &str, args: LookAtScenes) -> Result<String, String> {
        if args.scenes.is_empty() || args.scenes.len() > MAX_IMAGES {
            return Err(format!("Peça de 1 a {MAX_IMAGES} cenas por vez."));
        }
        let video = self.video(channel_id, args.video)?;
        let studio = self.studio()?;
        let (images, findings) = production::preview(
            &self.store,
            &studio.engine,
            channel_id,
            &video.id,
            None,
            &args.scenes,
            None,
            &studio.voice,
        )
        .await
        .map_err(text)?;
        let mut out = String::new();
        for finding in &findings {
            let _ = writeln!(out, "- Problema. {finding}");
        }
        if findings.is_empty() {
            out.push_str("O motor não encontrou problemas.\n");
        }
        out.push_str(&self.describe(images, &args.question).await);
        Ok(out)
    }

    async fn render_video(&self, channel_id: &str, args: RenderVideo) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let studio = self.studio()?;
        let options = RenderOptions {
            format: args.format,
            lines: 1080,
            voice: studio.voice.clone(),
            narrator: studio.narrator.clone(),
        };
        let render = production::render(
            &self.store,
            &studio.engine,
            channel_id,
            &video.id,
            &options,
            &(Arc::new(|_: &str, _: Option<u8>| {}) as production::Progress),
        )
        .await
        .map_err(text)?;
        let findings: Vec<production::Finding> =
            serde_json::from_value(render.report["findings"].clone()).unwrap_or_default();
        let mut out = format!(
            "Renderizado em Projects/{}/{}, com {:.1} s.\n",
            video.dir_name, render.file, render.seconds
        );
        for finding in &findings {
            let label = match finding.level {
                Level::Ok => "Conferido",
                Level::Warning => "Aviso",
                Level::Error => "Erro",
            };
            let _ = writeln!(out, "- {label}. {finding}");
        }
        if render.report["approved"] == true {
            out.push_str("Aprovado na inspeção automática. Veja quadros com inspect_render.");
            Ok(out)
        } else {
            out.push_str("Reprovado: corrija os erros e renderize de novo.");
            Err(out)
        }
    }

    async fn inspect_render(&self, channel_id: &str, args: LookAtScenes) -> Result<String, String> {
        if args.scenes.is_empty() || args.scenes.len() > MAX_IMAGES {
            return Err(format!("Peça de 1 a {MAX_IMAGES} cenas por vez."));
        }
        let video = self.video(channel_id, args.video)?;
        let last = self
            .store()
            .list_renders(channel_id, &video.id)
            .map_err(text)?
            .first()
            .map(|r| r.id)
            .ok_or("Este vídeo ainda não foi renderizado.")?;
        let images = production::sample_frames(&self.store, channel_id, last, &args.scenes)
            .await
            .map_err(text)?;
        Ok(self.describe(images, &args.question).await)
    }

    async fn get_package(&self, channel_id: &str, args: Video) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let (version, doc) =
            production::load_package(&mut self.store(), channel_id, &video.id).map_err(text)?;
        let state = match version {
            Some(v) => format!("Versão {v}."),
            None => "Ainda não gravado. Esta é uma sugestão a partir do roteiro.".into(),
        };
        Ok(format!(
            "{state}\n{}",
            serde_json::to_string(&doc).map_err(text)?
        ))
    }

    async fn save_package(&self, channel_id: &str, args: SavePackage) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let doc = {
            let mut store = self.store();
            let (_, mut doc) =
                production::load_package(&mut store, channel_id, &video.id).map_err(text)?;
            doc.title = args.title.unwrap_or(doc.title);
            doc.alternatives = args.alternatives.unwrap_or(doc.alternatives);
            doc.description = args.description.unwrap_or(doc.description);
            doc.tags = args.tags.unwrap_or(doc.tags);
            doc.chapters = args.chapters.unwrap_or(doc.chapters);
            if let Some(layers) = args.thumbnail_layers {
                doc.thumbnail.layers = layers;
            }
            production::save_package(
                &mut store,
                channel_id,
                &video.id,
                doc.clone(),
                Author::Agent,
                "",
            )
            .map_err(|e| format!("Pacote não gravado.\n{e}"))?;
            doc
        };
        let mut out = "Pacote gravado.".to_string();
        let drawn = match self.studio() {
            Ok(studio) => production::render_thumbnail(
                &self.store,
                &studio.engine,
                channel_id,
                &video.id,
                &doc,
                true,
            )
            .await
            .map_err(text),
            Err(e) => Err(e),
        };
        match drawn {
            Ok((_, findings)) => {
                out.push_str(" Thumbnail desenhada.");
                for finding in findings {
                    let _ = write!(out, "\n- Problema na thumbnail. {}", finding.message);
                }
            }
            Err(e) => {
                let _ = write!(out, " A thumbnail não foi desenhada: {e}");
            }
        }
        Ok(out)
    }
}
