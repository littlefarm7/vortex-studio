//! Content Packaging: títulos, descrição, tags, capítulos e thumbnail.

use crate::{
    assets::copy_unique,
    engine::Engine,
    fail,
    plan::{
        self, Align, Area, Enter, Font, Layer, LayerKind, PlanDoc, PlanScene, Reveal, ShapeName,
    },
    render::{compose, lock},
    Progress, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{fs, path::PathBuf, sync::Mutex};
use vortex_editorial::{ScriptDoc, Section};
use vortex_native_tools::Workspace;
use vortex_storage::{folder_name, Author, DocKind, Format, Render, StorageError, Store};

pub const SCHEMA: &str = "vortex.package/1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub seconds: f64,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Thumbnail {
    pub layers: Vec<Layer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageDoc {
    pub schema: String,
    pub title: String,
    /// Outras opções de título.
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Calculados do último vídeo renderizado; os nomes podem ser editados.
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub thumbnail: Thumbnail,
}

/// Pacote atual. Se não houver, monta um a partir do roteiro, sem gravar.
pub fn load_package(
    store: &mut Store,
    channel_id: &str,
    project_id: &str,
) -> Result<(Option<u32>, PackageDoc)> {
    let saved = store.project_doc(channel_id, project_id, DocKind::Package, None)?;
    let render = store
        .list_renders(channel_id, project_id)?
        .into_iter()
        .next();
    if let Some((version, content)) = saved {
        let doc: PackageDoc = serde_json::from_value(content).map_err(StorageError::from)?;
        return Ok((Some(version), doc));
    }
    let Some(script) = store.project_script(channel_id, project_id)? else {
        return fail("no_script", "Este vídeo não tem roteiro.");
    };
    let doc = vortex_editorial::load(store, channel_id, script.id)?;
    let sources = store.list_sources(channel_id)?;
    let mut description = doc.summary.trim().to_string();
    let used: Vec<String> = sources
        .iter()
        .filter(|s| {
            doc.scenes
                .iter()
                .flat_map(|c| &c.claims)
                .any(|c| c.sources.contains(&s.id))
        })
        .map(|s| format!("- {}: {}", s.title, s.url))
        .collect();
    if !used.is_empty() {
        description.push_str(&format!("\n\nFontes:\n{}", used.join("\n")));
    }
    let (_, plan) = plan::load_or_create(store, channel_id, project_id)?;
    Ok((
        None,
        PackageDoc {
            schema: SCHEMA.into(),
            title: doc.title.clone(),
            alternatives: vec![],
            description: description.trim().into(),
            tags: vec![],
            chapters: render.map(|r| chapters(&doc, &r)).unwrap_or_default(),
            thumbnail: default_thumbnail(&plan),
        },
    ))
}

/// Um capítulo por parte do roteiro. O YouTube exige ao menos três, de 10 s ou
/// mais, começando em zero; se não der, devolve uma lista vazia.
fn chapters(doc: &ScriptDoc, render: &Render) -> Vec<Chapter> {
    let mut out: Vec<Chapter> = Vec::new();
    let mut last: Option<Section> = None;
    let times = render.report["scenes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for (scene, time) in doc.scenes.iter().zip(times) {
        let start = time["start"].as_f64().unwrap_or(0.0);
        let far = out.last().is_none_or(|c| start - c.seconds >= 10.0);
        if last != Some(scene.section) && far {
            let label = match scene.section {
                Section::Hook => "Abertura",
                Section::Intro => "Contexto",
                Section::Development => "Desenvolvimento",
                Section::Climax => "Ponto central",
                Section::Ending => "Conclusão",
            };
            out.push(Chapter {
                seconds: start,
                label: label.into(),
            });
            last = Some(scene.section);
        }
    }
    let long_end = out
        .last()
        .is_some_and(|c| render.seconds - c.seconds >= 10.0);
    if out.len() >= 3 && long_end {
        out
    } else {
        vec![]
    }
}

/// Imagem, vídeo, mapa ou desenho em código da primeira cena que tiver um, com o título
/// por cima.
fn default_thumbnail(plan: &PlanDoc) -> Thumbnail {
    let still = |mut layer: Layer| {
        layer.enter = Enter::None;
        layer.start = 0.0;
        layer.end = None;
        layer
    };
    let mut layers = vec![still(Layer::new(LayerKind::Fill {
        color: None,
        color2: None,
        angle: 0.0,
        glow: None,
    }))];
    // Um desenho pequeno, no canto da cena, não serve de fundo.
    let fills = |a: &Area| a.w * a.h >= 6_000.0;
    let picture = plan
        .scenes
        .iter()
        .flat_map(|s| &s.layers)
        .find(|l| match &l.kind {
            LayerKind::Map { .. } => true,
            LayerKind::Image { area, .. }
            | LayerKind::Video { area, .. }
            | LayerKind::Code { area, .. } => fills(area),
            _ => false,
        });
    if let Some(picture) = picture.cloned() {
        layers.push(still(picture));
        // Escurece o que está atrás do título, para ele ser legível.
        let shade = still(Layer::new(LayerKind::Fill {
            color: None,
            color2: None,
            angle: 0.0,
            glow: None,
        }));
        layers.push(Layer {
            opacity: 0.45,
            ..shade
        });
    }
    let area = |x, y, w, h| Area { x, y, w, h };
    layers.push(still(Layer::new(LayerKind::Shape {
        shape: ShapeName::Rect,
        color: None,
        color2: None,
        angle: 0.0,
        radius: 0.0,
        thickness: 0.0,
        area: area(6.0, 20.0, 1.2, 60.0),
    })));
    layers.push(still(Layer::new(LayerKind::Text {
        text: plan.title.to_uppercase(),
        size: 20.0,
        color: None,
        font: Font::Display,
        align: Align::Left,
        reveal: Reveal::Block,
        area: area(10.0, 15.0, 82.0, 70.0),
    })));
    Thumbnail { layers }
}

/// Grava uma nova versão do pacote e atualiza `final/metadata.json`.
pub fn save_package(
    store: &mut Store,
    channel_id: &str,
    project_id: &str,
    mut doc: PackageDoc,
    author: Author,
    notes: &str,
) -> Result<u32> {
    doc.schema = SCHEMA.into();
    doc.title = doc.title.trim().into();
    let mut problems = Vec::new();
    if doc.title.is_empty() || doc.title.chars().count() > 100 {
        problems.push("O título deve ter de 1 a 100 caracteres.".to_string());
    }
    if doc.description.chars().count() > 5000 {
        problems.push("A descrição pode ter até 5.000 caracteres.".into());
    }
    let clean = |items: &mut Vec<String>| {
        *items = items
            .iter()
            .map(|t| t.trim().trim_start_matches('#').to_string())
            .filter(|t| !t.is_empty())
            .collect();
    };
    clean(&mut doc.tags);
    clean(&mut doc.alternatives);
    if doc
        .tags
        .iter()
        .map(|t| t.chars().count() + 1)
        .sum::<usize>()
        > 500
    {
        problems.push("As tags somam mais de 500 caracteres.".into());
    }
    let ordered = doc.chapters.windows(2).all(|w| w[0].seconds < w[1].seconds);
    if !ordered || doc.chapters.iter().any(|c| c.label.trim().is_empty()) {
        problems.push("Os capítulos precisam de nome e de tempos em ordem.".into());
    }
    let (_, plan) = plan::load_or_create(store, channel_id, project_id)?;
    let cover = cover_plan(&plan, &doc);
    let found = plan::check(&cover, &store.channel_dir(channel_id)?)?;
    problems.extend(
        found
            .into_iter()
            .filter(|f| f.level == crate::Level::Error)
            .map(|f| format!("Thumbnail: {}", f.message)),
    );
    if !problems.is_empty() {
        return fail("package_problems", problems.join("\n"));
    }
    let content = serde_json::to_value(&doc).map_err(StorageError::from)?;
    let number = store.save_project_doc(
        channel_id,
        project_id,
        DocKind::Package,
        &content,
        author,
        notes,
    )?;
    let project = store.get_project(channel_id, project_id)?;
    if let Ok(root) = store.require_available(channel_id) {
        let text = serde_json::to_string_pretty(&metadata(&doc, project.format))
            .map_err(StorageError::from)?;
        let path = format!("Projects/{}/final/metadata.json", project.dir_name);
        Workspace::open(&root)?.sync(&path, &text)?;
    }
    Ok(number)
}

/// Descrição pronta para colar, com os capítulos no formato das plataformas.
fn metadata(doc: &PackageDoc, format: Format) -> serde_json::Value {
    let mut text = doc.description.clone();
    if !doc.chapters.is_empty() {
        text.push_str("\n\nCapítulos:");
        for c in &doc.chapters {
            let s = c.seconds.round() as u64;
            text.push_str(&format!("\n{}:{:02} {}", s / 60, s % 60, c.label));
        }
    }
    json!({
        "title": doc.title,
        "alternatives": doc.alternatives,
        "description": text.trim(),
        "tags": doc.tags,
        "chapters": doc.chapters,
        "format": format,
    })
}

/// A thumbnail é uma cena de um quadro só, no estilo do vídeo.
fn cover_plan(plan: &PlanDoc, doc: &PackageDoc) -> PlanDoc {
    PlanDoc {
        captions: false,
        music: None,
        scenes: vec![PlanScene {
            number: 1,
            duration_seconds: 4.0,
            narration: String::new(),
            narration_file: None,
            narration_take: 0,
            transition: Default::default(),
            layers: doc.thumbnail.layers.clone(),
            sound_effects: vec![],
        }],
        ..plan.clone()
    }
}

/// Desenha a thumbnail. Com `keep`, também grava `final/thumbnail.png`.
pub async fn render_thumbnail(
    store: &Mutex<Store>,
    engine: &Engine,
    channel_id: &str,
    project_id: &str,
    doc: &PackageDoc,
    keep: bool,
) -> Result<(Vec<u8>, Vec<crate::Finding>)> {
    let (plan, project, channel_dir) = {
        let mut store = lock(store);
        let (_, plan) = plan::load_or_create(&mut store, channel_id, project_id)?;
        let project = store.get_project(channel_id, project_id)?;
        (plan, project, store.require_available(channel_id)?)
    };
    let cover = cover_plan(&plan, doc);
    if let Some(problem) = plan::check(&cover, &channel_dir)?
        .into_iter()
        .find(|f| f.level == crate::Level::Error)
    {
        return fail(
            "package_problems",
            format!("Thumbnail: {}", problem.message),
        );
    }
    let mut files = engine.workspace()?;
    let (value, _) = compose(&cover, project.format, &[None], &channel_dir, &mut files)?;
    let tmp = tempfile::TempDir::new()?;
    let output = tmp.path().join("thumbnail.png");
    let job = json!({
        "action": "stills",
        "plan": value,
        // 1280x720, o tamanho pedido pelo YouTube; vertical sai em 720x1280.
        "scale": 2.0 / 3.0,
        "stills": [{ "at": 3.9, "output": output }],
    });
    let silent: Progress = std::sync::Arc::new(|_, _| {});
    let findings = engine.call(job, &silent, "").await?;
    let png = fs::read(&output)?;
    if keep {
        let last = channel_dir
            .join("Projects")
            .join(&project.dir_name)
            .join("final");
        fs::create_dir_all(&last)?;
        fs::write(last.join("thumbnail.png"), &png)?;
    }
    Ok((png, findings))
}

/// Copia vídeo, thumbnail e metadados para `Exports/`, sem sobrescrever nada.
/// Devolve os arquivos criados, relativos à pasta do canal.
pub fn export(store: &Store, channel_id: &str, project_id: &str) -> Result<Vec<String>> {
    let project = store.get_project(channel_id, project_id)?;
    let root = store.require_available(channel_id)?;
    let last: PathBuf = root.join("Projects").join(&project.dir_name).join("final");
    let stem = format!("{:03}-{}", project.number, folder_name(&project.title));
    let mut out = Vec::new();
    for (file, folder, suffix) in [
        ("video.mp4", "Exports/Videos", ""),
        ("video-16x9.mp4", "Exports/Videos", "-16x9"),
        ("video-9x16.mp4", "Exports/Videos", "-9x16"),
        ("thumbnail.png", "Exports/Thumbnails", ""),
        ("metadata.json", "Exports/Metadata", ""),
    ] {
        let path = last.join(file);
        if path.is_file() {
            let ext = file.rsplit('.').next().unwrap_or_default();
            let name = format!("{stem}{suffix}");
            out.push(copy_unique(&path, &root, folder, &name, ext)?);
        }
    }
    if !out.iter().any(|f| f.starts_with("Exports/Videos")) {
        return fail(
            "invalid",
            "Ainda não há vídeo final. Renderize e corrija os erros antes de exportar.",
        );
    }
    store.record_event(
        channel_id,
        "export",
        &format!("Vídeo {:03} exportado", project.number),
    )?;
    Ok(out)
}
