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
            name: "study_references",
            description: "Estuda referências de uma vez. Sem ids, todas as do canal. Mede o que faltar e vê o vídeo inteiro, o movimento e os detalhes. \
O resultado fica guardado. Use uma vez, antes de save_blueprint.",
            schema: object(
                json!({ "ids": { "type": "array", "items": { "type": "integer" } } }),
                &[],
            ),
        },
        ToolSpec {
            name: "analyze_reference",
            description: "Mede cortes, cores, movimento e som de uma referência e extrai quadros. Pode demorar.",
            schema: object(json!({ "id": id }), &["id"]),
        },
        ToolSpec {
            name: "view_frames",
            description: "Tira uma dúvida que study_references não respondeu, até 2 vezes por referência. Só com id, mostra até 20 quadros do vídeo inteiro de uma vez. \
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
            description: "Cria o molde (Video Blueprint) ou, com id, uma nova versão, e grava junto a Skill dele no canal. As medidas são preenchidas pelo aplicativo. \
Em uma nova versão, campos ausentes de interpretation mantêm o valor. Preencha shots (planos que definem o estilo, com base x pacote, evidência e rota de refazer) e materials (só o que o usuário precisa fornecer).",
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
                            "shots": {
                                "type": "array",
                                "items": object(
                                    json!({
                                        "time": { "type": "string", "description": "Faixa de tempo aproximada, ex.: 0:00–0:02,5; com várias referências, diga de qual veio." },
                                        "description": { "type": "string", "description": "Só o que o quadro mostra: composição, assunto, ação e câmera." },
                                        "base": { "type": "string", "description": "Como a imagem base foi feita: filmagem, vídeo por IA, avatar, 3D, animação 2D, código, captura de tela, foto com movimento, estático ou filme." },
                                        "confidence": { "type": "string", "description": "alta, média, baixa ou a confirmar." },
                                        "evidence": { "type": "string", "description": "Sinal visto ou medido que sustenta a classificação." },
                                        "overlay": { "type": "string", "description": "O que a edição pôs por cima neste plano: legenda, título, selo, sticker..." },
                                        "material": { "type": "string", "description": "Material real necessário, referência visual, banco/filme ou nenhum." },
                                        "remake": { "type": "string", "description": "Rota curta para refazer no Vortex." }
                                    }),
                                    &["time", "description", "base", "remake"]
                                )
                            },
                            "materials": list,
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
            description: "Gera a Skill de um Blueprint antigo, que ainda não tem. save_blueprint já faz isso.",
            schema: object(json!({ "id": id }), &["id"]),
        },
    ]
}

pub(crate) fn summary(call: &ToolCall) -> Option<String> {
    let id = call.input.get("id").and_then(|v| v.as_i64());
    Some(match (call.name.as_str(), id) {
        ("get_reference", Some(id)) => format!("Consultar a referência {id}"),
        ("get_reference", None) => "Listar as referências".into(),
        ("study_references", _) => {
            let ids: Vec<String> = call.input["ids"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| v.to_string())
                .collect();
            if ids.is_empty() {
                "Estudar todas as referências do canal".into()
            } else {
                format!("Estudar as referências {}", ids.join(", "))
            }
        }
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
            "study_references" => self.study_references(channel_id, call, limit).await,
            "view_frames" => match parse(call) {
                Ok(args) => self.view_frames(channel_id, args).await,
                Err(e) => Err(e),
            },
            "get_blueprint" => parse(call).and_then(|a| self.get_blueprint(channel_id, a, limit)),
            "save_blueprint" => match parse(call) {
                Ok(args) => self.save_mold(channel_id, args).await,
                Err(e) => Err(e),
            },
            "create_production_skill" => match parse(call) {
                Ok(args) => self.create_production_skill(channel_id, args).await,
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    pub(crate) fn describe_reference(
        &self,
        channel_id: &str,
        id: i64,
        limit: usize,
    ) -> Result<String, String> {
        self.get_reference(channel_id, OptionalId { id: Some(id) }, limit)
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
        // A visão geral já foi feita no estudo: a mesma pergunta teria a mesma resposta.
        let whole = args.frames.is_empty() && args.seconds.is_empty() && args.motion_at.is_none();
        if let Some(study) = whole
            .then(|| video::saved_study(&self.store, channel_id, args.id))
            .flatten()
        {
            return Ok(study);
        }
        self.count_look(args.id)?;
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
        let answer = self.look_at(&what, &args.question, images).await?;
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

    /// O molde nasce como Skill do canal. É um texto feito dos dados do Blueprint, sem
    /// programas: não há o que autorizar.
    async fn save_mold(&self, channel_id: &str, args: SaveBlueprint) -> Result<String, String> {
        let (id, saved) = self.save_blueprint(channel_id, args)?;
        let skill = video::create_skill(&self.store, &self.skills, channel_id, id, Author::Agent)
            .await
            .map_err(|e| format!("{saved} A Skill do molde não foi criada: {e}"))?;
        let state = if skill.status == VersionStatus::Valid {
            "em uso"
        } else {
            "reprovada na validação"
        };
        let store = self.store();
        let all = store.list_blueprints(channel_id).map_err(text)?;
        let mold = match all.iter().find(|b| b.is_mold) {
            Some(b) if b.id == id => "É o molde do canal.".to_string(),
            Some(b) => format!(
                "O molde do canal continua sendo \"{}\"; o usuário troca em Molde do canal.",
                b.title
            ),
            None => {
                store.set_mold(channel_id, id).map_err(text)?;
                "Agora é o molde do canal.".to_string()
            }
        };
        Ok(format!(
            "{saved}\nSkill do molde gravada, versão {}, {state}. {mold} Não é preciso criar outra Skill.",
            skill.version
        ))
    }

    fn save_blueprint(
        &self,
        channel_id: &str,
        args: SaveBlueprint,
    ) -> Result<(i64, String), String> {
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
        let mut references = args
            .references
            .or(current.map(|d| d.measured.references.iter().map(|r| r.id).collect()))
            .ok_or("Informe references, com os números das referências analisadas.")?;
        // O modelo pode esquecer alguma na lista: o que foi estudado entra.
        for id in self
            .studied
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
        {
            if !references.contains(id) {
                references.push(*id);
            }
        }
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
        Ok((
            saved.id,
            format!(
                "Blueprint {} gravado, versão {}: {}.",
                saved.id, saved.version, saved.title
            ),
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
