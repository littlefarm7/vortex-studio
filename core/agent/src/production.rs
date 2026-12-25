//! Ferramentas de produção, renderização e pacote de publicação.

use crate::{context::cut, tools::parse, Agent};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fmt::Write, future::Future, pin::Pin, sync::Arc};
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_production::{
    self as production, Chapter, Engine, Generator, Layer, Level, MediaKind, MediaRequest, Music,
    Narrator, PlanDoc, RenderOptions, SoundEffect, Transition, Voice,
};
use vortex_storage::{Author, Format, Project};
use vortex_video_analysis::{columns, overview, sheet};

/// Cenas em uma folha. Mais do que isso fica pequeno demais para ver.
const PER_SHEET: usize = 12;

/// Gera a narração de um vídeo do canal, com conexão própria ao banco.
pub type NarrateAhead =
    Arc<dyn Fn(String, String) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// Motor de vídeo e voz configurados pelo usuário.
pub struct Studio {
    pub engine: Engine,
    pub voice: Voice,
    pub narrator: Narrator,
    /// Adianta a narração enquanto o visual é planejado. Opcional.
    pub ahead: Option<NarrateAhead>,
    /// Gera imagens e vídeos por IA. Sem ele, as ferramentas não aparecem.
    pub generator: Option<Generator>,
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
    /// Zero volta ao ritmo natural da voz.
    narration_pace: Option<f64>,
    music: Option<Music>,
    #[serde(default)]
    scenes: Vec<SceneChange>,
    #[serde(default)]
    notes: String,
}

#[derive(Deserialize)]
struct LookAtScenes {
    video: u32,
    /// Vazio: todas.
    #[serde(default)]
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

/// Ferramentas que só existem quando o usuário ligou a geração por IA.
const GENERATORS: [&str; 2] = ["generate_image", "generate_video"];

#[derive(Deserialize)]
struct Generate {
    name: String,
    prompt: String,
    format: Format,
    #[serde(default)]
    seconds: Option<u32>,
    #[serde(default)]
    references: Vec<String>,
    continue_from: Option<String>,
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
                    "narration_pace": { "type": "number", "description": "Ritmo da fala, em palavras por minuto. Já vem do molde quando as referências falam rápido. Mude só a pedido; 0 volta ao natural." },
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
            description: "Desenha as cenas e pergunta a um modelo com visão sobre elas. Sem scenes, mostra todas de uma vez, que é o mais rápido. Também aponta textos cortados.",
            schema: object(
                json!({ "video": video, "scenes": numbers, "question": { "type": "string" } }),
                &["video"],
            ),
        },
        ToolSpec {
            name: "render_video",
            description: "Gera a narração, renderiza em 1080p, inspeciona, olha as cenas prontas e devolve o relatório. Cenas que não mudaram são reaproveitadas.",
            schema: object(
                json!({ "video": video, "format": { "type": "string", "enum": ["16:9", "9:16"] } }),
                &["video"],
            ),
        },
        ToolSpec {
            name: "inspect_render",
            description: "Faz uma pergunta a um modelo com visão sobre as cenas do último vídeo renderizado. render_video já olha todas: use só para uma dúvida.",
            schema: object(
                json!({ "video": video, "scenes": numbers, "question": { "type": "string" } }),
                &["video"],
            ),
        },
        ToolSpec {
            name: "generate_image",
            description: "Gera uma imagem com o Muse Image e a guarda em Assets/Images. Antes, carregue a Skill generated-media.",
            schema: object(
                json!({
                    "name": { "type": "string", "description": "Nome do arquivo, em poucas palavras." },
                    "prompt": { "type": "string", "description": "Em inglês. Chame as referências de @Image1, @Image2..." },
                    "format": { "type": "string", "enum": ["16:9", "9:16"] },
                    "references": { "type": "array", "items": { "type": "string" }, "description": "Imagens do canal, até 10." }
                }),
                &["name", "prompt", "format"],
            ),
        },
        ToolSpec {
            name: "generate_video",
            description: "Gera um vídeo com som no Muse Video e o guarda em Assets/Graphics. Leva alguns minutos. Antes, carregue a Skill generated-media.",
            schema: object(
                json!({
                    "name": { "type": "string", "description": "Nome do arquivo, em poucas palavras." },
                    "prompt": { "type": "string", "description": "Em inglês, uma tomada só. Chame as referências de @Image1, @Image2..." },
                    "format": { "type": "string", "enum": ["16:9", "9:16"] },
                    "seconds": { "type": "integer", "description": "De 4 a 30." },
                    "references": { "type": "array", "items": { "type": "string" }, "description": "Imagens do canal, até 20: personagens, lugares ou o primeiro quadro." },
                    "continue_from": { "type": "string", "description": "Vídeo do canal que este continua, do último quadro." }
                }),
                &["name", "prompt", "format", "seconds"],
            ),
        },
        ToolSpec {
            name: "compare_style",
            description: "Compara as cenas de um vídeo com as referências do molde do canal, como um diretor de arte, e lista o que corrigir.",
            schema: object(json!({ "video": video }), &["video"]),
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

fn name(call: &ToolCall) -> String {
    let name = call.input.get("name").and_then(Value::as_str);
    crate::context::cut(name.unwrap_or_default(), 80).to_string()
}

pub(crate) fn summary(call: &ToolCall) -> Option<String> {
    let video = call.input.get("video").and_then(Value::as_u64).unwrap_or(0);
    Some(match call.name.as_str() {
        "get_production" => format!("Consultar a produção do vídeo {video:03}"),
        "save_production" => format!("Gravar o plano do vídeo {video:03}"),
        "preview_scenes" => format!("Conferir cenas do vídeo {video:03}"),
        "render_video" => format!("Renderizar o vídeo {video:03}"),
        "inspect_render" => format!("Inspecionar o vídeo {video:03}"),
        "generate_image" => format!("Gerar imagem: {}", name(call)),
        "generate_video" => format!("Gerar vídeo: {}", name(call)),
        "compare_style" => format!("Comparar o vídeo {video:03} com o molde"),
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
            "generate_image" => run!(generate_image),
            "generate_video" => run!(generate_video),
            "compare_style" => run!(compare_style),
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
        // A narração não depende do visual: fica pronta enquanto o agente planeja.
        if let Some(ahead) = self.studio.as_ref().and_then(|s| s.ahead.as_ref()) {
            let mut running = self.ahead();
            if running.is_none() {
                *running = Some(tokio::spawn(ahead(channel_id.into(), video.id.clone())));
            }
        }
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
        if let Some(pace) = args.narration_pace {
            plan.pace = (pace > 0.0).then_some(pace);
        }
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

    /// Descreve as cenas, em folhas. Sem um modelo com visão, devolve o motivo como
    /// texto: os avisos do motor continuam úteis.
    async fn describe(
        &self,
        images: Vec<(u32, Vec<u8>)>,
        format: Format,
        question: &str,
    ) -> String {
        let portrait = format == Format::Portrait;
        let mut sheets = vec![];
        let mut legend = String::new();
        for (i, group) in images.chunks(PER_SHEET).enumerate() {
            let numbers: Vec<String> = group.iter().map(|(n, _)| n.to_string()).collect();
            let _ = write!(legend, "Imagem {}: cenas {}. ", i + 1, numbers.join(", "));
            let group: Vec<Vec<u8>> = group.iter().map(|(_, jpeg)| jpeg.clone()).collect();
            let columns = columns(group.len(), portrait);
            match sheet(&group, columns).await {
                Ok(image) => sheets.push(image),
                Err(e) => return format!("As imagens não foram vistas: {e}"),
            }
        }
        let prompt = format!(
            "Cada imagem é uma folha com cenas de um vídeo, da esquerda para a direita e de cima para baixo. {legend}\n{LOOK}\n\n{question}"
        );
        let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
        match model.look(&prompt, sheets).await {
            Ok(answer) if !answer.trim().is_empty() => answer,
            Ok(_) => "O modelo com visão não respondeu.".into(),
            Err(e) => format!("As imagens não foram vistas: {e}"),
        }
    }

    /// Números das cenas pedidas ou, sem pedido, de todas.
    fn scenes(
        &self,
        channel_id: &str,
        video: &Project,
        wanted: Vec<u32>,
    ) -> Result<Vec<u32>, String> {
        if !wanted.is_empty() {
            return Ok(wanted);
        }
        let plan =
            production::load_or_create(&mut self.store(), channel_id, &video.id).map_err(text)?;
        Ok(plan.1.scenes.iter().map(|s| s.number).collect())
    }

    async fn draw(
        &self,
        channel_id: &str,
        video: &Project,
        scenes: &[u32],
    ) -> Result<(Vec<(u32, Vec<u8>)>, Vec<production::Finding>), String> {
        let studio = self.studio()?;
        production::preview(
            &self.store,
            &studio.engine,
            channel_id,
            &video.id,
            None,
            scenes,
            None,
            &studio.voice,
        )
        .await
        .map_err(text)
    }

    async fn preview_scenes(&self, channel_id: &str, args: LookAtScenes) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let scenes = self.scenes(channel_id, &video, args.scenes)?;
        let (images, findings) = self.draw(channel_id, &video, &scenes).await?;
        let mut out = String::new();
        for finding in &findings {
            let _ = writeln!(out, "- Problema. {finding}");
        }
        if findings.is_empty() {
            out.push_str("O motor não encontrou problemas.\n");
        }
        out.push_str(&self.describe(images, video.format, &args.question).await);
        Ok(out)
    }

    /// Duas folhas, a do estilo e a nossa, para um diretor de arte comparar. O
    /// método vem do REV (docs/REFERENCIAS.md).
    async fn compare_style(&self, channel_id: &str, args: Video) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let (title, signature, references) = {
            let store = self.store();
            let mold = store
                .list_blueprints(channel_id)
                .map_err(text)?
                .into_iter()
                .find(|b| b.is_mold)
                .ok_or(
                    "O canal não tem molde. O usuário escolhe um Blueprint em Molde do canal.",
                )?;
            let doc = vortex_video_analysis::load(&store, channel_id, mold.id).map_err(text)?;
            let references: Vec<i64> = doc.measured.references.iter().map(|r| r.id).collect();
            (doc.title, doc.interpretation.signature, references)
        };
        let mut images = vec![];
        for id in references.iter().take(2) {
            // Uma referência removida não impede a comparação com a outra.
            if let Ok((sheet, _)) = overview(&self.store, channel_id, *id, 12).await {
                images.push(sheet);
            }
        }
        if images.is_empty() {
            return Err("Os quadros das referências do molde não estão mais disponíveis.".into());
        }
        let count = images.len();
        let scenes = self.scenes(channel_id, &video, vec![])?;
        let (ours, findings) = self.draw(channel_id, &video, &scenes).await?;
        let ours: Vec<Vec<u8>> = ours
            .into_iter()
            .map(|(_, jpeg)| jpeg)
            .take(PER_SHEET)
            .collect();
        let columns = columns(ours.len(), video.format == Format::Portrait);
        images.push(sheet(&ours, columns).await.map_err(text)?);
        let prompt = format!(
            "Você é um diretor de arte exigente. As {count} primeiras imagens mostram quadros do estilo \"{title}\". \
A última mostra as cenas do nosso vídeo, na ordem, da esquerda para a direita e de cima para baixo. \
O assunto é outro de propósito: não julgue tema, texto nem história, só o acabamento. Não elogie.\n\
Traços que o nosso precisa ter: {}.\n\n\
1. Defeitos, primeiro: texto sobreposto ou cortado, cena vazia, elemento cortado pela borda, falta de contraste. Cite a cena.\n\
2. Nota de 0 a 10 em cores, formas, tipografia, luz e textura, composição. 10 é indistinguível; 6 lembra o estilo; 4 é outro estilo. \
Se um elemento não aparece nas amostras, diga \"não visível nas amostras\".\n\
3. Até 5 correções, da mais importante para a menos. Cada uma concreta: em qual cena, o quê, com posição, tamanho em % do quadro ou cor em hexadecimal.\n\
Responda em português.",
            if signature.is_empty() { "não registrados".into() } else { signature.join("; ") }
        );
        let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
        let mut out = model.look(&prompt, images).await.map_err(|e| {
            format!("Não foi possível comparar. {e} O usuário pode escolher um modelo com visão em Modelos de IA.")
        })?;
        for finding in findings {
            let _ = write!(out, "\n- Problema visto pelo motor. {finding}");
        }
        out.push_str("\n\nO avaliador vê imagens paradas e pode errar: confira cada correção com o Blueprint antes de aplicar. Faça no máximo duas rodadas.");
        Ok(out)
    }

    /// Todas as ferramentas, menos as que o usuário não ligou.
    pub(crate) fn tools(&self) -> Vec<ToolSpec> {
        let on = self.studio.as_ref().is_some_and(|s| s.generator.is_some());
        let mut specs = crate::tools::specs();
        specs.retain(|t| on || !GENERATORS.contains(&t.name));
        specs
    }

    async fn generate_image(&self, channel_id: &str, args: Generate) -> Result<String, String> {
        self.generate(channel_id, args, MediaKind::Image).await
    }

    async fn generate_video(&self, channel_id: &str, args: Generate) -> Result<String, String> {
        self.generate(channel_id, args, MediaKind::Video).await
    }

    async fn generate(
        &self,
        channel_id: &str,
        args: Generate,
        kind: MediaKind,
    ) -> Result<String, String> {
        let studio = self.studio()?;
        let Some(generator) = &studio.generator else {
            return Err("A geração por IA está desligada. O usuário liga em Modelos de IA.".into());
        };
        let portrait = args.format == Format::Portrait;
        let request = MediaRequest {
            kind,
            name: args.name,
            prompt: args.prompt,
            format: args.format,
            seconds: args.seconds.unwrap_or(8),
            references: args.references,
            continues: args.continue_from,
        };
        let what = match kind {
            MediaKind::Image => "Gerar uma imagem".to_string(),
            MediaKind::Video => format!("Gerar um vídeo de {} s", request.seconds),
        };
        let title = match generator.estimate(&request) {
            Some(cost) => format!("{what} por US$ {}", format!("{cost:.2}").replace('.', ",")),
            None => format!("{what}, da cota da sua assinatura"),
        };
        if !self
            .authorize(channel_id, title, request.prompt.clone())
            .await
        {
            self.record(channel_id, "denied", "Geração por IA negada");
            return Err(crate::tools::DENIED.into());
        }
        let dir = self.store().channel_dir(channel_id).map_err(text)?;
        let quiet: production::Progress = Arc::new(|_, _| {});
        let made = generator
            .generate(&dir, &request, &quiet)
            .await
            .map_err(text)?;
        self.record(
            channel_id,
            "media_generated",
            &format!("Gerado por IA: {}", made.path),
        );
        let mut out = format!("Guardado em {}.", made.path);
        if let Some(cost) = made.cost_usd {
            let _ = write!(out, " Custo: US$ {cost:.2}.");
        }
        // Um defeito visto agora evita renderizar o vídeo inteiro com ele.
        let file = dir.join(&made.path);
        let images = match kind {
            MediaKind::Image => std::fs::read(&file).map(|b| vec![b]).map_err(text),
            MediaKind::Video => {
                let end = f64::from(request.seconds);
                let times: Vec<f64> = (0..6).map(|i| end * (f64::from(i) + 0.5) / 6.0).collect();
                match vortex_video_analysis::frames_at(&file, &times).await {
                    Ok(frames) => sheet(&frames, columns(6, portrait))
                        .await
                        .map(|s| vec![s])
                        .map_err(text),
                    Err(e) => Err(text(e)),
                }
            }
        };
        let question = format!(
            "Este material foi gerado por IA com o pedido abaixo. Descreva o que aparece e aponte defeitos: anatomia errada, \
texto ilegível, objeto que muda ou some, diferença do pedido. Responda em português, em até 6 linhas.{}\n\nPedido: {}",
            if kind == MediaKind::Video { " A imagem é uma folha com 6 instantes, na ordem." } else { "" },
            request.prompt
        );
        let seen = match images {
            Ok(images) => {
                let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
                model
                    .look(&question, images)
                    .await
                    .unwrap_or_else(|e| format!("Não foi visto: {e}"))
            }
            Err(e) => format!("Não foi visto: {e}"),
        };
        let _ = write!(out, "\n{seen}");
        Ok(out)
    }

    async fn render_video(&self, channel_id: &str, args: RenderVideo) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let studio = self.studio()?;
        // As duas gravariam os mesmos arquivos de áudio.
        let ahead = self.ahead().take();
        if let Some(task) = ahead {
            let _ = task.await;
        }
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
            out.push_str("Aprovado na inspeção automática.\n\nCenas prontas, vistas no vídeo:\n");
            let scenes = self.scenes(channel_id, &video, vec![])?;
            let seen = match production::sample_frames(&self.store, channel_id, render.id, &scenes)
                .await
            {
                Ok(images) => self.describe(images, render.format, "").await,
                Err(e) => format!("As cenas não foram vistas: {e}"),
            };
            out.push_str(&seen);
            Ok(out)
        } else {
            out.push_str("Reprovado: corrija os erros e renderize de novo.");
            Err(out)
        }
    }

    async fn inspect_render(&self, channel_id: &str, args: LookAtScenes) -> Result<String, String> {
        let video = self.video(channel_id, args.video)?;
        let scenes = self.scenes(channel_id, &video, args.scenes)?;
        let last = self
            .store()
            .list_renders(channel_id, &video.id)
            .map_err(text)?
            .first()
            .map(|r| (r.id, r.format))
            .ok_or("Este vídeo ainda não foi renderizado.")?;
        let images = production::sample_frames(&self.store, channel_id, last.0, &scenes)
            .await
            .map_err(text)?;
        Ok(self.describe(images, last.1, &args.question).await)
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
