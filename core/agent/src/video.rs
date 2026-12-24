//! Ferramentas de referências em vídeo e Blueprints.

use crate::{context::cut, tools::parse, Agent};
use serde::Deserialize;
use serde_json::json;
use std::fmt::Write;
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_storage::{Author, VersionStatus, VideoRef};
use vortex_video_analysis::{self as video, Interpretation, Measurements, Transcript};

const MAX_FRAMES: usize = 6;

#[derive(Deserialize)]
struct RefId {
    id: i64,
}

#[derive(Deserialize)]
struct OptionalId {
    id: Option<i64>,
}

#[derive(Deserialize)]
struct ViewFrames {
    id: i64,
    /// Sem quadros nem trecho, mostra a visão geral.
    #[serde(default)]
    frames: Vec<u32>,
    /// Segundos para ver em quadros grandes.
    #[serde(default)]
    seconds: Vec<f64>,
    motion_at: Option<f64>,
    motion_seconds: Option<f64>,
    question: String,
}

#[derive(Deserialize)]
struct SaveBlueprint {
    id: Option<i64>,
    title: Option<String>,
    references: Option<Vec<i64>>,
    interpretation: serde_json::Value,
    #[serde(default)]
    notes: String,
}

pub(crate) fn specs() -> Vec<ToolSpec> {
    let object = |properties: serde_json::Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    };
    let id = json!({ "type": "integer" });
    let texts = |names: &[&str]| {
        let fields: serde_json::Map<_, _> = names
            .iter()
            .map(|n| (n.to_string(), json!({ "type": "string" })))
            .collect();
        object(fields.into(), &[])
    };
    let list = json!({ "type": "array", "items": { "type": "string" } });
    vec![
        ToolSpec {
            name: "get_reference",
            description: "Sem id, lista os vídeos de referência do canal. Com id, devolve medidas, planos e transcrição.",
            schema: object(json!({ "id": id }), &[]),
        },
        ToolSpec {
            name: "analyze_reference",
            description: "Mede cortes, cores, movimento e som de uma referência e extrai quadros. Pode demorar.",
            schema: object(json!({ "id": id }), &["id"]),
        },
        ToolSpec {
            name: "view_frames",
            description: "Pergunta a um modelo com visão sobre uma referência. Só com id, mostra até 20 quadros do vídeo inteiro de uma vez. \
Com motion_at, mostra 8 instantes seguidos, para ver animação e transição. Com frames ou seconds, até 6 quadros grandes.",
            schema: object(
                json!({
                    "id": id,
                    "frames": { "type": "array", "items": { "type": "integer" }, "description": "Números dos quadros." },
                    "seconds": { "type": "array", "items": { "type": "number" }, "description": "Segundos do vídeo." },
                    "motion_at": { "type": "number", "description": "Segundo em que o trecho começa." },
                    "motion_seconds": { "type": "number", "description": "Duração do trecho. Padrão: 1,5." },
                    "question": { "type": "string" }
                }),
                &["id", "question"],
            ),
        },
        ToolSpec {
            name: "get_blueprint",
            description: "Sem id, lista os Blueprints e indica o molde do canal. Com id, devolve o documento.",
            schema: object(json!({ "id": id }), &[]),
        },
        ToolSpec {
            name: "save_blueprint",
            description: "Cria um Video Blueprint ou, com id, uma nova versão. As medidas são preenchidas pelo aplicativo. \
Em uma nova versão, campos ausentes de interpretation mantêm o valor.",
            schema: object(
                json!({
                    "id": id,
                    "title": { "type": "string" },
                    "references": { "type": "array", "items": { "type": "integer" } },
                    "interpretation": object(
                        json!({
                            "summary": { "type": "string" },
                            "signature": list,
                            "feasibility": { "type": "string" },
                            "elements": {
                                "type": "array",
                                "items": object(
                                    json!({
                                        "name": { "type": "string" },
                                        "place": { "type": "string", "description": "Posição e tamanho em % do quadro." },
                                        "look": { "type": "string" },
                                        "motion": { "type": "string" }
                                    }),
                                    &["name", "place", "look"]
                                )
                            },
                            "visual": texts(&["composition", "typography", "colors", "lighting", "camera", "animation", "transitions", "effects", "graphics", "aesthetic"]),
                            "rhythm": { "type": "string" },
                            "narrative": texts(&["hook", "introduction", "development", "climax", "ending", "narration_and_image"]),
                            "sound": texts(&["narration", "sync"]),
                            "techniques": {
                                "type": "array",
                                "items": object(
                                    json!({
                                        "name": { "type": "string" },
                                        "when": { "type": "string" },
                                        "how": { "type": "string", "description": "Como reproduzir, com parâmetros." },
                                        "tools": list
                                    }),
                                    &["name", "how"]
                                )
                            },
                            "do_not_copy": list,
                            "unknowns": list
                        }),
                        &[]
                    ),
                    "notes": { "type": "string" }
                }),
                &["interpretation"],
            ),
        },
        ToolSpec {
            name: "create_production_skill",
            description: "Gera ou atualiza a Skill de produção de um Blueprint. O usuário precisa autorizar.",
            schema: object(json!({ "id": id }), &["id"]),
        },
    ]
}

pub(crate) fn summary(call: &ToolCall) -> Option<String> {
    let id = call.input.get("id").and_then(|v| v.as_i64());
    Some(match (call.name.as_str(), id) {
        ("get_reference", Some(id)) => format!("Consultar a referência {id}"),
        ("get_reference", None) => "Listar as referências".into(),
        ("analyze_reference", id) => format!("Analisar a referência {}", id.unwrap_or_default()),
        ("view_frames", id) => format!("Ver quadros da referência {}", id.unwrap_or_default()),
        ("get_blueprint", _) => "Consultar Blueprints".into(),
        ("save_blueprint", Some(_)) => "Gravar nova versão do Blueprint".into(),
        ("save_blueprint", None) => "Gravar Blueprint".into(),
        ("create_production_skill", _) => "Gerar Skill de produção".into(),
        _ => return None,
    })
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn measurements(reference: &VideoRef) -> Option<Measurements> {
    serde_json::from_value(reference.measurements.clone()?).ok()
}

/// Acrescenta `changes` a `base`: objetos se juntam, o resto é substituído.
pub(crate) fn merge(base: &mut serde_json::Value, changes: serde_json::Value) {
    match (base, changes) {
        (serde_json::Value::Object(base), serde_json::Value::Object(changes)) => {
            for (key, value) in changes {
                merge(base.entry(key).or_insert(serde_json::Value::Null), value);
            }
        }
        (base, changes) => *base = changes,
    }
}

impl Agent {
    /// `None` se a ferramenta não é deste módulo.
    pub(crate) async fn run_video_tool(
        &self,
        channel_id: &str,
        call: &ToolCall,
        limit: usize,
    ) -> Option<Result<String, String>> {
        Some(match call.name.as_str() {
            "get_reference" => parse(call).and_then(|a| self.get_reference(channel_id, a, limit)),
            "analyze_reference" => match parse::<RefId>(call) {
                Ok(args) => match video::analyze(&self.store, channel_id, args.id, &|_| {}).await {
                    Ok(_) => {
                        self.get_reference(channel_id, OptionalId { id: Some(args.id) }, limit)
                    }
                    Err(e) => Err(text(e)),
                },
                Err(e) => Err(e),
            },
            "view_frames" => match parse(call) {
                Ok(args) => self.view_frames(channel_id, args).await,
                Err(e) => Err(e),
            },
            "get_blueprint" => parse(call).and_then(|a| self.get_blueprint(channel_id, a, limit)),
            "save_blueprint" => parse(call).and_then(|a| self.save_blueprint(channel_id, a)),
            "create_production_skill" => match parse(call) {
                Ok(args) => self.create_production_skill(channel_id, args).await,
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    fn get_reference(
        &self,
        channel_id: &str,
        args: OptionalId,
        limit: usize,
    ) -> Result<String, String> {
        let store = self.store();
        let Some(id) = args.id else {
            let refs = store.list_video_refs(channel_id).map_err(text)?;
            if refs.is_empty() {
                return Ok(
                    "O canal não tem referências. O usuário pode adicionar vídeos em Referências."
                        .into(),
                );
            }
            return Ok(refs
                .iter()
                .map(|r| {
                    let state = match (&r.file, &r.measurements) {
                        (None, _) => "falta o arquivo de vídeo",
                        (_, None) => "não analisada",
                        _ => "analisada",
                    };
                    format!("[{}] {} ({state})\n", r.id, r.title)
                })
                .collect());
        };
        let r = store.get_video_ref(channel_id, id).map_err(text)?;
        let Some(m) = measurements(&r) else {
            return Ok(format!(
                "[{}] {}. Ainda não foi analisada.{}",
                r.id,
                r.title,
                if r.file.is_none() {
                    " Falta o arquivo de vídeo, que o usuário precisa adicionar."
                } else {
                    " Use analyze_reference."
                }
            ));
        };
        let transcript: Option<Transcript> = r
            .transcript
            .clone()
            .and_then(|t| serde_json::from_value(t).ok());
        let palette: Vec<String> = m
            .palette
            .iter()
            .map(|s| format!("{} {:.0}%", s.hex, s.share * 100.0))
            .collect();
        let mut out = format!(
            "[{}] {}\n{:.0} s, {}x{}, {} quadros por segundo.\n\
{} planos, {:.1} cortes por minuto. Movimento {}.\n\
Paleta: {}. Brilho {}, contraste {}, saturação {}.\n",
            r.id,
            r.title,
            m.duration,
            m.width,
            m.height,
            m.fps,
            m.shots.len(),
            m.cuts_per_minute(),
            m.motion_label(),
            palette.join(", "),
            m.brightness,
            m.contrast,
            m.saturation
        );
        if let (Some(still), Some(longest)) = (m.still_share, m.longest_still) {
            let _ = writeln!(
                out,
                "Imagem parada: {:.0}% do tempo; maior trecho, {longest} s.",
                still * 100.0
            );
        }
        if let Some(first) = m.first_change {
            let _ = writeln!(out, "Primeira mudança forte: {first} s.");
        }
        match m.loudness {
            Some(l) => {
                let _ = writeln!(
                    out,
                    "Som: {l} LUFS, {:.0}% em silêncio.",
                    m.silence_share * 100.0
                );
            }
            None => out.push_str("Sem áudio.\n"),
        }
        match &transcript {
            Some(t) => {
                let _ = writeln!(
                    out,
                    "Fala: {} palavras, {:.0} por minuto.",
                    t.words(),
                    t.words_per_minute()
                );
            }
            None => out.push_str("Sem transcrição.\n"),
        }
        out.push_str("\nPlanos (início-fim, quadro, fala que começa nele):\n");
        for shot in &m.shots {
            let frame = shot.frame.map_or("-".into(), |f| f.to_string());
            let speech = transcript
                .as_ref()
                .map(|t| t.between(shot.start, shot.end))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{:.1}-{:.1} s, {frame}, {}",
                shot.start,
                shot.end,
                cut(&speech, 300)
            );
        }
        Ok(cut(&out, limit))
    }

    async fn view_frames(&self, channel_id: &str, args: ViewFrames) -> Result<String, String> {
        if args.frames.len().max(args.seconds.len()) > MAX_FRAMES {
            return Err(format!("Peça até {MAX_FRAMES} quadros por vez."));
        }
        let list = |items: Vec<String>| items.join(", ");
        let (images, what) = if let Some(at) = args.motion_at {
            let seconds = args.motion_seconds.unwrap_or(1.5);
            let (strip, times) = video::motion(&self.store, channel_id, args.id, at, seconds)
                .await
                .map_err(text)?;
            let times = list(times.iter().map(|t| format!("{t:.2}")).collect());
            (vec![strip], format!("A imagem é uma tira com 8 instantes seguidos de um vídeo, da esquerda para a direita e de cima para baixo, nos segundos {times}. Compare um com o outro para descrever o movimento."))
        } else if !args.seconds.is_empty() {
            let images = video::moments(&self.store, channel_id, args.id, &args.seconds)
                .await
                .map_err(text)?;
            let times = list(args.seconds.iter().map(|t| format!("{t:.1}")).collect());
            (
                images,
                format!("As imagens são quadros de um vídeo nos segundos {times}, nesta ordem."),
            )
        } else if args.frames.is_empty() {
            let (sheet, labels) = video::overview(&self.store, channel_id, args.id, 20)
                .await
                .map_err(text)?;
            let numbers = labels.join("; ");
            (vec![sheet], format!("A imagem é uma folha com quadros do vídeo inteiro, da esquerda para a direita e de cima para baixo. Na ordem: {numbers}."))
        } else {
            let store = self.store();
            let images = args
                .frames
                .iter()
                .map(|n| video::frame(&store, channel_id, args.id, *n).map_err(text))
                .collect::<Result<Vec<_>, _>>()?;
            let numbers = list(args.frames.iter().map(u32::to_string).collect());
            (
                images,
                format!("As imagens são os quadros {numbers} de um vídeo, nesta ordem."),
            )
        };
        let prompt = format!(
            "{what} Descreva só o que está visível. Se algo não puder ser visto, diga isso. \
Responda em português, citando o número ou o segundo.\n\n{}",
            args.question
        );
        let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
        let answer = model
            .look(&prompt, images)
            .await
            .map_err(|e| format!("Não foi possível ver os quadros. {e} O usuário pode escolher um modelo com visão em Modelos de IA."))?;
        if answer.trim().is_empty() {
            return Err("O modelo com visão não respondeu.".into());
        }
        self.store()
            .mark_frames_viewed(channel_id, args.id)
            .map_err(text)?;
        Ok(answer)
    }

    fn get_blueprint(
        &self,
        channel_id: &str,
        args: OptionalId,
        limit: usize,
    ) -> Result<String, String> {
        let store = self.store();
        let Some(id) = args.id else {
            let all = store.list_blueprints(channel_id).map_err(text)?;
            if all.is_empty() {
                return Ok("O canal ainda não tem Blueprints.".into());
            }
            return Ok(all
                .iter()
                .map(|b| {
                    let mold = if b.is_mold { ", molde do canal" } else { "" };
                    format!("[{}] {} (versão {}{mold})\n", b.id, b.title, b.version)
                })
                .collect());
        };
        let doc = video::load(&store, channel_id, id).map_err(text)?;
        Ok(cut(&doc.markdown(), limit))
    }

    fn save_blueprint(&self, channel_id: &str, args: SaveBlueprint) -> Result<String, String> {
        let mut store = self.store();
        let current = match args.id {
            Some(id) => Some(video::load(&store, channel_id, id).map_err(|_| {
                format!(
                    "O Blueprint {id} não existe. Para criar, envie title e references, sem id."
                )
            })?),
            None => None,
        };
        let mut value = json!(current
            .as_ref()
            .map(|d| d.interpretation.clone())
            .unwrap_or_default());
        merge(&mut value, args.interpretation);
        let interpretation: Interpretation = serde_json::from_value(value)
            .map_err(|e| format!("Argumentos inválidos em interpretation: {e}"))?;
        let title = args
            .title
            .or(current.as_ref().map(|d| d.title.clone()))
            .ok_or("Informe title.")?;
        let references = args
            .references
            .or(current.map(|d| d.measured.references.iter().map(|r| r.id).collect()))
            .ok_or("Informe references, com os números das referências analisadas.")?;
        let saved = video::save(
            &mut store,
            channel_id,
            args.id,
            &title,
            &references,
            interpretation,
            Author::Agent,
            &args.notes,
        )
        .map_err(text)?;
        Ok(format!(
            "Blueprint {} gravado, versão {}: {}",
            saved.id, saved.version, saved.title
        ))
    }

    async fn create_production_skill(
        &self,
        channel_id: &str,
        args: RefId,
    ) -> Result<String, String> {
        let doc = video::load(&self.store(), channel_id, args.id).map_err(text)?;
        let title = format!("Gerar a Skill de produção de {}", doc.title);
        if !self
            .authorize(channel_id, title, cut(&doc.markdown(), 6_000))
            .await
        {
            self.record(channel_id, "denied", "Skill de produção negada");
            return Err(crate::tools::DENIED.into());
        }
        let saved = video::create_skill(
            &self.store,
            &self.skills,
            channel_id,
            args.id,
            Author::Agent,
        )
        .await
        .map_err(text)?;
        if saved.status == VersionStatus::Valid {
            Ok(format!(
                "Skill de produção criada, versão {}, em uso.",
                saved.version
            ))
        } else {
            let problems: Vec<String> = saved.report.into_iter().map(|c| c.message).collect();
            Err(format!(
                "A Skill não passou na validação: {}",
                problems.join(" ")
            ))
        }
    }
}
