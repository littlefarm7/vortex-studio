use crate::{
    audio::{self, scene_seconds, Speech, Voice},
    engine::{Engine, JobFiles},
    fail,
    inspect::{self, Expected, Finding, Level},
    narrator::Narrator,
    parts,
    plan::{self, Layer, LayerKind, PlanDoc, PlanScene, Style},
    Progress, Result,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use vortex_storage::{Format, NewRender, Project, Render, StorageError, Store};

pub(crate) const FPS: u32 = 30;

#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Sem valor, usa a proporção do roteiro.
    pub format: Option<Format>,
    /// Linhas do lado menor: 540, 720, 1080, 1440 ou 2160.
    pub lines: u32,
    pub voice: Voice,
    pub narrator: Narrator,
}

struct Context {
    project: Project,
    channel_dir: PathBuf,
    dir: PathBuf,
}

pub(crate) fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(|e| e.into_inner())
}

fn context(store: &Mutex<Store>, channel_id: &str, project_id: &str) -> Result<Context> {
    let store = lock(store);
    let project = store.get_project(channel_id, project_id)?;
    let channel_dir = store.require_available(channel_id)?;
    let dir = channel_dir.join("Projects").join(&project.dir_name);
    if !dir.is_dir() {
        return Err(StorageError::FolderMissing(dir).into());
    }
    Ok(Context {
        project,
        channel_dir,
        dir,
    })
}

pub(crate) fn size(format: Format) -> (u32, u32) {
    match format {
        Format::Landscape => (1920, 1080),
        Format::Portrait => (1080, 1920),
    }
}

/// Plano no formato do motor, com cores, arquivos, durações e legendas resolvidos.
pub(crate) fn compose(
    plan: &PlanDoc,
    format: Format,
    speeches: &[Option<Speech>],
    channel_dir: &Path,
    files: &mut JobFiles,
) -> Result<(Value, Vec<f64>)> {
    let (width, height) = size(format);
    let mut lengths = Vec::new();
    let mut scenes = Vec::new();
    for (scene, speech) in plan.scenes.iter().zip(speeches) {
        // Um número inteiro de quadros mantém imagem e som alinhados até o fim.
        let frames = (scene_seconds(scene.duration_seconds, speech.as_ref()) * f64::from(FPS))
            .round()
            .max(1.0);
        let seconds = frames / f64::from(FPS);
        let captions = match speech {
            Some(speech) if plan.captions => {
                let limit = if height > width { 26 } else { 44 };
                audio::captions(&scene.narration, speech.seconds, limit)
            }
            _ => vec![],
        };
        let captions: Vec<Value> = captions
            .into_iter()
            .map(|(start, end, text)| json!({ "start": start, "end": end, "text": text }))
            .collect();
        scenes.push(json!({
            "number": scene.number,
            "duration": seconds,
            "transition": scene.transition,
            "layers": layers(&scene.layers, &plan.style, channel_dir, files)?,
            "captions": captions,
        }));
        lengths.push(seconds);
    }
    let value = json!({
        "width": width,
        "height": height,
        "fps": FPS,
        "background": plan.style.background,
        "caption_color": "#ffffff",
        "caption_background": "#000000",
        "scenes": scenes,
    });
    Ok((value, lengths))
}

fn layers(
    layers: &[Layer],
    style: &Style,
    channel_dir: &Path,
    files: &mut JobFiles,
) -> Result<Vec<Value>> {
    layers
        .iter()
        .map(|layer| {
            let mut value = serde_json::to_value(layer).map_err(StorageError::from)?;
            if let Some(src) = layer.source() {
                value["src"] = files.add(&channel_dir.join(src))?.into();
            }
            if let LayerKind::Code { images, .. } = &layer.kind {
                let copies = images
                    .iter()
                    .map(|image| files.add(&channel_dir.join(image)));
                value["images"] = json!(copies.collect::<Result<Vec<_>>>()?);
                value["colors"] = json!({
                    "background": style.background,
                    "text": style.text,
                    "accent": style.accent,
                });
            }
            let default = match layer.kind {
                LayerKind::Fill { .. } => &style.background,
                LayerKind::Shape { .. } | LayerKind::Chart { .. } => &style.accent,
                _ => &style.text,
            };
            if value.get("color").is_some_and(Value::is_null) {
                value["color"] = default.clone().into();
            }
            match layer.kind {
                LayerKind::Chart { .. } => value["text"] = style.text.clone().into(),
                LayerKind::Map { .. } => {
                    value["water"] = style.background.clone().into();
                    value["land"] = blend(&style.background, &style.text, 0.2).into();
                    value["accent"] = style.accent.clone().into();
                    value["text"] = style.text.clone().into();
                }
                _ => {}
            }
            Ok(value)
        })
        .collect()
}

/// Mistura duas cores `#rrggbb`.
fn blend(a: &str, b: &str, amount: f64) -> String {
    let channel = |hex: &str, i: usize| {
        f64::from(u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0))
    };
    let mix = |i| (channel(a, i) * (1.0 - amount) + channel(b, i) * amount).round() as u8;
    format!("#{:02x}{:02x}{:02x}", mix(1), mix(3), mix(5))
}

/// Produz o vídeo completo: narração, imagem, som e inspeção. Se não houver
/// erros, ele também vira o vídeo final do projeto.
pub async fn render(
    store: &Mutex<Store>,
    engine: &Engine,
    channel_id: &str,
    project_id: &str,
    options: &RenderOptions,
    progress: &Progress,
) -> Result<Render> {
    if ![540, 720, 1080, 1440, 2160].contains(&options.lines) {
        return fail("invalid", "Escolha 540, 720, 1080, 1440 ou 2160 linhas.");
    }
    let ctx = context(store, channel_id, project_id)?;
    let mut files = engine.workspace()?;
    let (version, plan) = plan::load_or_create(&mut lock(store), channel_id, project_id)?;
    // Um arquivo pode ter sumido desde que o plano foi gravado.
    let problems: Vec<String> = plan::check(&plan, &ctx.channel_dir)?
        .into_iter()
        .filter(|f| f.level == Level::Error)
        .map(|f| f.to_string())
        .collect();
    if !problems.is_empty() {
        return fail("plan_problems", problems.join("\n"));
    }

    let speeches = audio::speeches(
        &plan,
        &ctx.channel_dir,
        &ctx.dir.join("audio"),
        &options.voice,
        Some(&options.narrator),
        progress,
    )
    .await?;
    let format = options.format.unwrap_or(plan.format);
    let (value, lengths) = compose(&plan, format, &speeches, &ctx.channel_dir, &mut files)?;

    let tmp = tempfile::TempDir::new()?;
    let silent = tmp.path().join("mudo.mp4");
    let cache = ctx.dir.join("renders").join(".partes");
    let mut findings = parts::draw(
        engine,
        &plan,
        value,
        &ctx.channel_dir,
        &cache,
        options.lines,
        &silent,
        progress,
    )
    .await?;

    progress("Juntando o som", None);
    let mixed = tmp.path().join("pronto.mp4");
    let has_sound = audio::mix(
        &plan,
        &ctx.channel_dir,
        &speeches,
        &lengths,
        &silent,
        &mixed,
    )
    .await?;

    progress("Inspecionando o resultado", None);
    let mut at = 0.0;
    let scenes: Vec<(u32, f64, f64)> = plan
        .scenes
        .iter()
        .zip(&lengths)
        .map(|(s, length)| {
            let start = at;
            at += length;
            (s.number, start, at)
        })
        .collect();
    let (w, h) = size(format);
    let expected = Expected {
        width: w * options.lines / 1080,
        height: h * options.lines / 1080,
        scenes: &scenes,
        has_sound,
    };
    findings.extend(inspect::inspect(&mixed, &expected).await?);
    for (scene, speech) in plan.scenes.iter().zip(&speeches) {
        if !scene.narration.trim().is_empty() && speech.is_none() {
            findings.push(Finding {
                level: Level::Warning,
                scene: Some(scene.number),
                message: "A narração não foi gravada: nenhuma voz está configurada.".into(),
            });
        }
    }
    findings.sort_by_key(|f| std::cmp::Reverse(f.level as u8));

    let ratio = if format == Format::Portrait {
        "9x16"
    } else {
        "16x9"
    };
    let renders = ctx.dir.join("renders");
    fs::create_dir_all(&renders)?;
    let name = (1..)
        .map(|n| format!("render-{n:03}-{ratio}-{}p.mp4", options.lines))
        .find(|name| {
            // O número não se repete, mesmo com outra proporção ou resolução.
            let prefix = &name[..11];
            !fs::read_dir(&renders).is_ok_and(|mut d| {
                d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with(prefix)))
            })
        })
        .unwrap_or_default();
    fs::copy(&mixed, renders.join(&name))?;
    // Capa do player. Sem ela, só a imagem parada faz falta.
    if let Ok(jpeg) = inspect::frame(&mixed, (at * 0.3).min(5.0)).await {
        fs::write(renders.join(&name).with_extension("jpg"), jpeg)?;
    }
    let approved = !findings.iter().any(|f| f.level == Level::Error);
    if approved {
        let last = ctx.dir.join("final");
        fs::create_dir_all(&last)?;
        let target = if format == ctx.project.format {
            "video.mp4".to_string()
        } else {
            format!("video-{ratio}.mp4")
        };
        // Copia ao lado e renomeia: quem estiver assistindo não vê um arquivo pela metade.
        fs::copy(&mixed, last.join(".novo.mp4"))?;
        fs::rename(last.join(".novo.mp4"), last.join(target))?;
    }
    // Todo vídeo pronto sai com thumbnail. A que o usuário ou o agente fizeram fica como está.
    if approved && !ctx.dir.join("final/thumbnail.png").is_file() {
        progress("Desenhando a thumbnail", None);
        let doc = crate::load_package(&mut lock(store), channel_id, project_id);
        let drawn = match doc {
            Ok((_, doc)) => {
                crate::render_thumbnail(store, engine, channel_id, project_id, &doc, true).await
            }
            Err(e) => Err(e),
        };
        // O vídeo está pronto: a falta da thumbnail não o reprova.
        if let Err(e) = drawn {
            findings.push(Finding {
                level: Level::Warning,
                scene: None,
                message: format!("A thumbnail não foi desenhada: {e}"),
            });
        }
    }
    let scenes: Vec<Value> = scenes
        .iter()
        .map(|(number, start, end)| json!({ "number": number, "start": start, "end": end }))
        .collect();
    let new = NewRender {
        plan_version: version,
        format,
        height: options.lines,
        file: format!("renders/{name}"),
        seconds: at,
        report: json!({ "approved": approved, "findings": findings, "scenes": scenes }),
    };
    Ok(lock(store).add_render(channel_id, project_id, &new)?)
}

/// Desenha uma imagem de cada cena pedida, sem gerar o vídeo. `draft` permite
/// ver um plano que ainda não foi salvo.
#[allow(clippy::too_many_arguments)]
pub async fn preview(
    store: &Mutex<Store>,
    engine: &Engine,
    channel_id: &str,
    project_id: &str,
    draft: Option<PlanDoc>,
    scenes: &[u32],
    format: Option<Format>,
    voice: &Voice,
) -> Result<(Vec<(u32, Vec<u8>)>, Vec<Finding>)> {
    let ctx = context(store, channel_id, project_id)?;
    let mut files = engine.workspace()?;
    let plan = match draft {
        Some(plan) => plan,
        None => plan::load_or_create(&mut lock(store), channel_id, project_id)?.1,
    };
    let problems: Vec<String> = plan::check(&plan, &ctx.channel_dir)?
        .into_iter()
        .filter(|f| f.level == Level::Error)
        .map(|f| f.to_string())
        .collect();
    if !problems.is_empty() {
        return fail("plan_problems", problems.join("\n"));
    }
    // Desenha só as cenas pedidas: as outras não precisam ser carregadas.
    let chosen: Vec<PlanScene> = plan
        .scenes
        .iter()
        .filter(|s| scenes.contains(&s.number))
        .cloned()
        .collect();
    if chosen.is_empty() {
        return fail("invalid", "Nenhuma das cenas pedidas existe no plano.");
    }
    let plan = PlanDoc {
        scenes: chosen,
        ..plan
    };
    let silent: Progress = std::sync::Arc::new(|_, _| {});
    let speeches = audio::speeches(
        &plan,
        &ctx.channel_dir,
        &ctx.dir.join("audio"),
        voice,
        None,
        &silent,
    )
    .await?;
    let format = format.unwrap_or(plan.format);
    let (value, lengths) = compose(&plan, format, &speeches, &ctx.channel_dir, &mut files)?;
    let tmp = tempfile::TempDir::new()?;
    let mut start = 0.0;
    let mut stills = Vec::new();
    for (scene, length) in plan.scenes.iter().zip(&lengths) {
        // Depois das animações de entrada e antes do fim da cena.
        let at = start + (length * 0.7).max(1.6).min(length - 0.05);
        let output = tmp.path().join(format!("{}.jpg", scene.number));
        stills.push(json!({ "at": at, "output": output }));
        start += length;
    }
    let job = json!({ "action": "stills", "plan": value, "stills": stills, "scale": 0.5 });
    let findings = engine.call(job, &silent, "").await?;
    let images = plan
        .scenes
        .iter()
        .map(|s| {
            Ok((
                s.number,
                fs::read(tmp.path().join(format!("{}.jpg", s.number)))?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((images, findings))
}

/// Quadros do meio das cenas de um vídeo já renderizado.
pub async fn sample_frames(
    store: &Mutex<Store>,
    channel_id: &str,
    render_id: i64,
    scenes: &[u32],
) -> Result<Vec<(u32, Vec<u8>)>> {
    let render = lock(store).get_render(channel_id, render_id)?;
    let ctx = context(store, channel_id, &render.project_id)?;
    let video = ctx.dir.join(&render.file);
    let times = render.report["scenes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for time in times {
        let number = time["number"].as_u64().unwrap_or(0) as u32;
        if scenes.contains(&number) {
            let (start, end) = (time["start"].as_f64(), time["end"].as_f64());
            let at = (start.unwrap_or(0.0) + end.unwrap_or(0.0)) / 2.0;
            out.push((number, inspect::frame(&video, at).await?));
        }
    }
    if out.is_empty() {
        return fail("invalid", "Nenhuma das cenas pedidas existe neste vídeo.");
    }
    Ok(out)
}

/// Gera as falas que faltam em um vídeo, para adiantar a renderização.
pub async fn narrate_all(
    store: &Mutex<Store>,
    narrator: &Narrator,
    channel_id: &str,
    project_id: &str,
    voice: &Voice,
) -> Result<()> {
    let ctx = context(store, channel_id, project_id)?;
    let plan = plan::load_or_create(&mut lock(store), channel_id, project_id)?.1;
    let silent: Progress = std::sync::Arc::new(|_, _| {});
    let folder = ctx.dir.join("audio");
    audio::speeches(
        &plan,
        &ctx.channel_dir,
        &folder,
        voice,
        Some(narrator),
        &silent,
    )
    .await?;
    Ok(())
}

/// Gera a fala de uma cena para ouvir antes de renderizar. A renderização usa o
/// mesmo arquivo. `plan` permite ouvir mudanças ainda não salvas.
#[allow(clippy::too_many_arguments)]
pub async fn narrate(
    store: &Mutex<Store>,
    narrator: &Narrator,
    channel_id: &str,
    project_id: &str,
    plan: Option<PlanDoc>,
    scene: u32,
    voice: &Voice,
    progress: &Progress,
) -> Result<Vec<u8>> {
    let ctx = context(store, channel_id, project_id)?;
    let mut plan = match plan {
        Some(plan) => plan,
        None => plan::load_or_create(&mut lock(store), channel_id, project_id)?.1,
    };
    plan.scenes.retain(|s| s.number == scene);
    let problems: Vec<String> = plan::check(&plan, &ctx.channel_dir)?
        .into_iter()
        .filter(|f| f.level == Level::Error)
        .map(|f| f.to_string())
        .collect();
    if !problems.is_empty() {
        return fail("plan_problems", problems.join("\n"));
    }
    let speeches = audio::speeches(
        &plan,
        &ctx.channel_dir,
        &ctx.dir.join("audio"),
        voice,
        Some(narrator),
        progress,
    )
    .await?;
    match speeches.into_iter().flatten().next() {
        Some(speech) => Ok(fs::read(speech.file)?),
        None => fail(
            "invalid",
            "Esta cena não tem narração, ou nenhuma voz foi escolhida.",
        ),
    }
}
