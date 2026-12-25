//! Plano de produção: o que aparece e se ouve em cada cena.

use crate::{
    assets::{self, AssetKind},
    fail,
    inspect::{Finding, Level},
    Result,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use vortex_editorial::ScriptDoc;
use vortex_native_tools::Workspace;
use vortex_storage::{folder_name, Author, DocKind, Format, StorageError, Store};

pub const SCHEMA: &str = "vortex.production/1";
const MAX_LAYERS: usize = 30;
/// Cada camada em código abre um ambiente próprio em cada aba do navegador.
const MAX_CODE_LAYERS: usize = 3;
const MAX_CODE: usize = 60_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanDoc {
    pub schema: String,
    pub title: String,
    pub format: Format,
    /// Versão do roteiro de onde vieram narração e durações.
    pub script_version: u32,
    pub style: Style,
    pub captions: bool,
    /// Ritmo da narração, em palavras por minuto. Vazio: o natural da voz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<f64>,
    pub music: Option<Music>,
    pub scenes: Vec<PlanScene>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub background: String,
    pub text: String,
    pub accent: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Music {
    /// Relativo à pasta do canal.
    pub file: String,
    /// De 0 a 1.
    pub volume: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    #[default]
    Cut,
    Fade,
    Wipe,
    Slide,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanScene {
    pub number: u32,
    /// Duração mínima: a cena cresce se a narração for maior.
    pub duration_seconds: f64,
    #[serde(default)]
    pub narration: String,
    /// Gravação própria, relativa à pasta do canal. Substitui a voz sintética.
    #[serde(default)]
    pub narration_file: Option<String>,
    /// Tentativa da voz sintética. Mudar o número gera outra interpretação.
    #[serde(default)]
    pub narration_take: u32,
    #[serde(default)]
    pub transition: Transition,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub sound_effects: Vec<SoundEffect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundEffect {
    pub file: String,
    #[serde(default)]
    pub at: f64,
    #[serde(default = "one")]
    pub volume: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Enter {
    None,
    #[default]
    Fade,
    Rise,
    Wipe,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// Segundos a partir do começo da cena.
    #[serde(default)]
    pub start: f64,
    #[serde(default)]
    pub end: Option<f64>,
    #[serde(default)]
    pub enter: Enter,
    #[serde(default = "one")]
    pub opacity: f64,
    #[serde(flatten)]
    pub kind: LayerKind,
}

/// Posição e tamanho em % do quadro.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default = "hundred")]
    pub w: f64,
    #[serde(default = "hundred")]
    pub h: f64,
}

pub(crate) const FULL: Area = Area {
    x: 0.0,
    y: 0.0,
    w: 100.0,
    h: 100.0,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    None,
    #[default]
    ZoomIn,
    ZoomOut,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    Display,
    #[default]
    Sans,
    Serif,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reveal {
    #[default]
    Block,
    Words,
    Typing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeName {
    Rect,
    Ellipse,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartName {
    Bar,
    Line,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapPoint {
    pub at: [f64; 2],
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataPoint {
    pub label: String,
    pub value: f64,
}

/// Tecnologia de uma cena em código. O código roda isolado, no navegador do motor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tech {
    /// 3D com Three.js.
    Three,
    /// Desenho 2D quadro a quadro.
    Canvas,
    /// Dados e mapas em SVG, com D3.
    D3,
    /// Coreografia de SVG, com anime.js.
    Anime,
    /// Imagem calculada ponto a ponto, em GLSL.
    Shader,
}

/// Cores ausentes usam o estilo do vídeo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LayerKind {
    Fill {
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        color2: Option<String>,
        #[serde(default)]
        angle: f64,
        /// Brilho no centro, por cima do fundo.
        #[serde(default)]
        glow: Option<String>,
    },
    Image {
        src: String,
        #[serde(default)]
        fit: Fit,
        #[serde(default)]
        motion: Motion,
        #[serde(flatten)]
        area: Area,
    },
    Video {
        src: String,
        #[serde(default)]
        fit: Fit,
        /// Segundo do arquivo em que começa.
        #[serde(default)]
        from: f64,
        /// Volume do som do próprio vídeo, de 0 a 1. Zero o deixa mudo.
        #[serde(default)]
        sound: f64,
        #[serde(flatten)]
        area: Area,
    },
    Text {
        text: String,
        /// Em % do menor lado do quadro.
        #[serde(default = "text_size")]
        size: f64,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        font: Font,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        reveal: Reveal,
        #[serde(flatten)]
        area: Area,
    },
    Shape {
        shape: ShapeName,
        #[serde(default)]
        color: Option<String>,
        /// Com ela, a forma preenchida vira degradê.
        #[serde(default)]
        color2: Option<String>,
        #[serde(default)]
        angle: f64,
        /// 0 preenche. Em linhas, é a espessura.
        #[serde(default)]
        thickness: f64,
        /// Cantos de um retângulo, em % do menor lado do quadro.
        #[serde(default)]
        radius: f64,
        #[serde(flatten)]
        area: Area,
    },
    Svg {
        markup: String,
        #[serde(flatten)]
        area: Area,
    },
    Code {
        tech: Tech,
        code: String,
        /// Imagens do canal, entregues ao código na mesma ordem.
        #[serde(default)]
        images: Vec<String>,
        #[serde(flatten)]
        area: Area,
    },
    Map {
        /// Longitude e latitude.
        center: [f64; 2],
        /// 1 mostra o mundo.
        #[serde(default = "one")]
        zoom: f64,
        #[serde(default)]
        to_center: Option<[f64; 2]>,
        #[serde(default)]
        to_zoom: Option<f64>,
        /// Códigos ISO de três letras.
        #[serde(default)]
        highlight: Vec<String>,
        #[serde(default)]
        labels: bool,
        #[serde(default)]
        routes: Vec<Vec<[f64; 2]>>,
        #[serde(default)]
        points: Vec<MapPoint>,
    },
    Chart {
        kind: ChartName,
        data: Vec<DataPoint>,
        #[serde(default)]
        unit: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(flatten)]
        area: Area,
    },
    Counter {
        #[serde(default)]
        from: f64,
        to: f64,
        #[serde(default)]
        prefix: String,
        #[serde(default)]
        suffix: String,
        #[serde(default)]
        decimals: u8,
        #[serde(default = "counter_size")]
        size: f64,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        font: Font,
        #[serde(flatten)]
        area: Area,
    },
}

fn one() -> f64 {
    1.0
}
fn hundred() -> f64 {
    100.0
}
fn text_size() -> f64 {
    7.0
}
fn counter_size() -> f64 {
    20.0
}

impl Layer {
    pub(crate) fn new(kind: LayerKind) -> Self {
        Self {
            start: 0.0,
            end: None,
            enter: Enter::Fade,
            opacity: 1.0,
            kind,
        }
    }

    /// Imagens do canal usadas por uma cena em código.
    pub(crate) fn images(&self) -> &[String] {
        match &self.kind {
            LayerKind::Code { images, .. } => images,
            _ => &[],
        }
    }

    /// Arquivo do canal usado pela camada.
    pub(crate) fn source(&self) -> Option<&str> {
        match &self.kind {
            LayerKind::Image { src, .. } | LayerKind::Video { src, .. } => Some(src),
            _ => None,
        }
    }

    fn area(&self) -> Option<&Area> {
        match &self.kind {
            LayerKind::Image { area, .. }
            | LayerKind::Video { area, .. }
            | LayerKind::Text { area, .. }
            | LayerKind::Shape { area, .. }
            | LayerKind::Svg { area, .. }
            | LayerKind::Code { area, .. }
            | LayerKind::Chart { area, .. }
            | LayerKind::Counter { area, .. } => Some(area),
            _ => None,
        }
    }

    fn colors(&self) -> Vec<&String> {
        match &self.kind {
            LayerKind::Fill {
                color,
                color2,
                glow,
                ..
            } => color.iter().chain(color2).chain(glow).collect(),
            LayerKind::Shape { color, color2, .. } => color.iter().chain(color2).collect(),
            LayerKind::Text { color, .. }
            | LayerKind::Chart { color, .. }
            | LayerKind::Counter { color, .. } => color.iter().collect(),
            _ => vec![],
        }
    }
}

fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Erros impedem gravar; avisos orientam a revisão.
pub fn check(plan: &PlanDoc, channel_dir: &Path) -> Result<Vec<Finding>> {
    let workspace = Workspace::open(channel_dir)?;
    let mut out = Vec::new();
    let file_problem = |path: &str, wanted: AssetKind| -> Option<String> {
        if assets::kind_of(path) != Some(wanted) {
            return Some(format!("\"{path}\" não é do tipo esperado."));
        }
        match workspace.resolve(path) {
            Ok(p) if p.is_file() => None,
            Ok(_) => Some(format!(
                "O arquivo \"{path}\" não existe na pasta do canal."
            )),
            Err(e) => Some(e.to_string()),
        }
    };
    let mut error = |scene: Option<u32>, message: String| {
        out.push(Finding {
            level: Level::Error,
            scene,
            message,
        })
    };
    for color in [&plan.style.background, &plan.style.text, &plan.style.accent] {
        if !is_color(color) {
            error(
                None,
                format!("Cor inválida no estilo: \"{color}\". Use #rrggbb."),
            );
        }
    }
    if let Some(music) = &plan.music {
        if let Some(problem) = file_problem(&music.file, AssetKind::Audio) {
            error(None, format!("Trilha: {problem}"));
        }
        if !(0.0..=1.0).contains(&music.volume) {
            error(None, "O volume da trilha vai de 0 a 1.".into());
        }
    }
    if plan.scenes.is_empty() {
        error(None, "O plano não tem cenas.".into());
    }
    for scene in &plan.scenes {
        let n = Some(scene.number);
        if !(0.5..=600.0).contains(&scene.duration_seconds) {
            error(n, "A duração vai de 0,5 a 600 segundos.".into());
        }
        if scene.layers.len() > MAX_LAYERS {
            error(n, format!("Use até {MAX_LAYERS} camadas por cena."));
        }
        let codes = scene.layers.iter();
        if codes
            .filter(|l| matches!(l.kind, LayerKind::Code { .. }))
            .count()
            > MAX_CODE_LAYERS
        {
            error(
                n,
                format!("Use até {MAX_CODE_LAYERS} camadas em código por cena."),
            );
        }
        if let Some(file) = &scene.narration_file {
            if let Some(problem) = file_problem(file, AssetKind::Audio) {
                error(n, format!("Narração: {problem}"));
            }
        }
        for effect in &scene.sound_effects {
            if let Some(problem) = file_problem(&effect.file, AssetKind::Audio) {
                error(n, format!("Efeito sonoro: {problem}"));
            }
            if effect.at < 0.0 || !(0.0..=2.0).contains(&effect.volume) {
                error(n, "Efeito sonoro com tempo ou volume inválido.".into());
            }
        }
        for (i, layer) in scene.layers.iter().enumerate() {
            for problem in layer_problems(layer) {
                error(n, format!("Camada {}: {problem}", i + 1));
            }
            for image in layer.images() {
                if let Some(problem) = file_problem(image, AssetKind::Image) {
                    error(n, format!("Camada {}: {problem}", i + 1));
                }
            }
            if let Some(src) = layer.source() {
                let wanted = match layer.kind {
                    LayerKind::Video { .. } => AssetKind::Video,
                    _ => AssetKind::Image,
                };
                if let Some(problem) = file_problem(src, wanted) {
                    error(n, format!("Camada {}: {problem}", i + 1));
                }
            }
        }
    }
    for scene in &plan.scenes {
        let drawn = scene
            .layers
            .iter()
            .any(|l| !matches!(l.kind, LayerKind::Fill { .. }));
        if !drawn {
            out.push(Finding {
                level: Level::Warning,
                scene: Some(scene.number),
                message: "Só tem fundo. Acrescente imagem, mapa, texto ou desenho.".into(),
            });
        }
    }
    Ok(out)
}

fn layer_problems(layer: &Layer) -> Vec<String> {
    let mut out = Vec::new();
    if layer.start < 0.0 || layer.end.is_some_and(|e| e <= layer.start) {
        out.push("tempo de início ou fim inválido.".into());
    }
    if !(0.0..=1.0).contains(&layer.opacity) {
        out.push("a opacidade vai de 0 a 1.".into());
    }
    if let Some(a) = layer.area() {
        let inside = a.w > 0.0 && a.h > 0.0 && a.x < 100.0 && a.y < 100.0;
        if !inside || a.x + a.w <= 0.0 || a.y + a.h <= 0.0 {
            out.push("a área fica fora do quadro. x, y, w e h são em % de 0 a 100.".into());
        }
    }
    for color in layer.colors() {
        if !is_color(color) {
            out.push(format!("cor inválida: \"{color}\". Use #rrggbb."));
        }
    }
    let position = |p: &[f64; 2]| p[0].abs() <= 180.0 && p[1].abs() <= 85.0;
    match &layer.kind {
        LayerKind::Text { text, size, .. } => {
            if text.trim().is_empty() || text.chars().count() > 400 {
                out.push("o texto deve ter de 1 a 400 caracteres.".into());
            }
            if !(1.0..=60.0).contains(size) {
                out.push("size vai de 1 a 60.".into());
            }
        }
        LayerKind::Counter { size, decimals, .. } => {
            if !(1.0..=60.0).contains(size) || *decimals > 4 {
                out.push("size vai de 1 a 60 e decimals, de 0 a 4.".into());
            }
        }
        LayerKind::Video { from, sound, .. } if !(0.0..=1.0).contains(sound) || *from < 0.0 => {
            out.push("from não pode ser negativo, e sound vai de 0 a 1.".into());
        }
        LayerKind::Svg { markup, .. } => {
            if !markup.contains("<svg") || markup.len() > 100_000 {
                out.push("markup deve ser um <svg> de até 100 mil caracteres.".into());
            } else if !markup.contains("http://www.w3.org/2000/svg") {
                out.push("falta xmlns=\"http://www.w3.org/2000/svg\" no <svg>.".into());
            }
        }
        LayerKind::Code {
            tech, code, images, ..
        } => {
            if code.trim().is_empty() || code.len() > MAX_CODE {
                out.push("code deve ter de 1 a 60 mil caracteres.".into());
            } else if *tech == Tech::Shader && !code.contains("mainImage") {
                out.push("o shader precisa da função mainImage.".into());
            } else if *tech != Tech::Shader && !code.contains("return") {
                out.push("o código precisa terminar com return (t) => { ... }.".into());
            }
            if images.len() > 8 {
                out.push("use até 8 imagens por camada em código.".into());
            }
        }
        LayerKind::Map {
            center,
            zoom,
            to_center,
            to_zoom,
            highlight,
            routes,
            points,
            ..
        } => {
            let positions = std::iter::once(center)
                .chain(to_center)
                .chain(routes.iter().flatten())
                .chain(points.iter().map(|p| &p.at));
            if !positions.into_iter().all(position) {
                out.push("posições são [longitude, latitude], até 180 e 85.".into());
            }
            if ![Some(*zoom), *to_zoom]
                .iter()
                .flatten()
                .all(|z| (0.5..=60.0).contains(z))
            {
                out.push("zoom vai de 0,5 a 60.".into());
            }
            if let Some(bad) = highlight
                .iter()
                .find(|c| c.len() != 3 || !c.chars().all(|c| c.is_ascii_uppercase()))
            {
                out.push(format!("\"{bad}\" não é um código de país, como BRA."));
            }
            if routes.iter().any(|r| r.len() < 2) {
                out.push("uma rota precisa de ao menos dois pontos.".into());
            }
        }
        LayerKind::Chart { data, .. }
            if !(1..=12).contains(&data.len()) || data.iter().any(|d| !d.value.is_finite()) =>
        {
            out.push("o gráfico aceita de 1 a 12 valores.".into());
        }
        _ => {}
    }
    out
}

/// Plano atual do vídeo. Se não houver, cria um simples a partir do roteiro.
pub fn load_or_create(
    store: &mut Store,
    channel_id: &str,
    project_id: &str,
) -> Result<(u32, PlanDoc)> {
    if let Some((version, content)) =
        store.project_doc(channel_id, project_id, DocKind::Plan, None)?
    {
        return Ok((version, parse(content)?));
    }
    let (version, doc) = script(store, channel_id, project_id)?;
    let style = mold_style(store, channel_id)?;
    let images = assets::list(&store.channel_dir(channel_id)?)?;
    let mut plan = from_script(&doc, version, style, &images);
    plan.pace = store.mold_pace(channel_id)?;
    let number = store_plan(
        store,
        channel_id,
        project_id,
        &plan,
        Author::App,
        "Criado do roteiro",
    )?;
    Ok((number, plan))
}

pub fn load_version(
    store: &Store,
    channel_id: &str,
    project_id: &str,
    version: u32,
) -> Result<PlanDoc> {
    match store.project_doc(channel_id, project_id, DocKind::Plan, Some(version))? {
        Some((_, content)) => parse(content),
        None => fail("not_found", "Esta versão do plano não existe."),
    }
}

fn parse(content: serde_json::Value) -> Result<PlanDoc> {
    Ok(serde_json::from_value(content).map_err(StorageError::from)?)
}

fn script(store: &Store, channel_id: &str, project_id: &str) -> Result<(u32, ScriptDoc)> {
    let Some(script) = store.project_script(channel_id, project_id)? else {
        return fail(
            "no_script",
            "Este vídeo não tem roteiro. Crie o vídeo a partir de um roteiro.",
        );
    };
    let doc = vortex_editorial::load(store, channel_id, script.id)?;
    Ok((script.version, doc))
}

/// Grava uma nova versão, se o plano não tiver erros. Devolve os avisos.
pub fn save(
    store: &mut Store,
    channel_id: &str,
    project_id: &str,
    mut plan: PlanDoc,
    author: Author,
    notes: &str,
) -> Result<(u32, Vec<Finding>)> {
    for (i, scene) in plan.scenes.iter_mut().enumerate() {
        scene.number = i as u32 + 1;
    }
    let mut findings = check(&plan, &store.channel_dir(channel_id)?)?;
    if findings.iter().any(|f| f.level == Level::Error) {
        findings.retain(|f| f.level == Level::Error);
        let text: Vec<String> = findings.iter().map(Finding::to_string).collect();
        return fail("plan_problems", text.join("\n"));
    }
    let (_, current) = load_or_create(store, channel_id, project_id)?;
    if current == plan {
        return fail("invalid", "Nada mudou em relação à versão atual.");
    }
    let number = store_plan(store, channel_id, project_id, &plan, author, notes)?;
    Ok((number, findings))
}

fn store_plan(
    store: &mut Store,
    channel_id: &str,
    project_id: &str,
    plan: &PlanDoc,
    author: Author,
    notes: &str,
) -> Result<u32> {
    let content = serde_json::to_value(plan).map_err(StorageError::from)?;
    let number = store.save_project_doc(
        channel_id,
        project_id,
        DocKind::Plan,
        &content,
        author,
        notes,
    )?;
    let project = store.get_project(channel_id, project_id)?;
    // O banco já tem o plano. A cópia em disco é refeita na próxima versão.
    if let Ok(root) = store.require_available(channel_id) {
        let text = serde_json::to_string_pretty(plan).map_err(StorageError::from)?;
        let path = format!("Projects/{}/production.json", project.dir_name);
        Workspace::open(&root)?.sync(&path, &text)?;
    }
    Ok(number)
}

/// Traz narração e durações do roteiro atual, mantendo as camadas das cenas de
/// mesmo número. Cenas novas começam com o visual simples.
pub fn refresh(store: &mut Store, channel_id: &str, project_id: &str) -> Result<(u32, PlanDoc)> {
    let (_, mut plan) = load_or_create(store, channel_id, project_id)?;
    let (version, doc) = script(store, channel_id, project_id)?;
    let images = assets::list(&store.channel_dir(channel_id)?)?;
    let fresh = from_script(&doc, version, plan.style.clone(), &images);
    let mut old: Vec<Option<PlanScene>> = plan.scenes.drain(..).map(Some).collect();
    plan.scenes = fresh
        .scenes
        .into_iter()
        .enumerate()
        .map(|(i, new)| match old.get_mut(i).and_then(Option::take) {
            Some(kept) => PlanScene {
                duration_seconds: new.duration_seconds,
                // Uma gravação feita para outro texto não serve mais.
                narration_file: kept
                    .narration_file
                    .filter(|_| kept.narration == new.narration),
                narration: new.narration,
                ..kept
            },
            None => new,
        })
        .collect();
    plan.title = fresh.title;
    plan.format = fresh.format;
    plan.script_version = version;
    let notes = format!("Atualizado com o roteiro, versão {version}");
    let number = store_plan(store, channel_id, project_id, &plan, Author::App, &notes)?;
    Ok((number, plan))
}

fn from_script(
    doc: &ScriptDoc,
    script_version: u32,
    style: Style,
    available: &[assets::Asset],
) -> PlanDoc {
    let key = |text: &str| folder_name(text).to_lowercase();
    let scenes = doc
        .scenes
        .iter()
        .map(|s| {
            let mut layers = vec![Layer {
                enter: Enter::None,
                ..Layer::new(LayerKind::Fill {
                    color: None,
                    color2: None,
                    angle: 0.0,
                    glow: None,
                })
            }];
            // Usa uma imagem do canal só se o nome dela for o pedido na cena.
            let image = s.assets.iter().find_map(|wanted| {
                available.iter().find(|a| {
                    let stem = a.path.rsplit('/').next().unwrap_or_default();
                    let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
                    a.kind == AssetKind::Image && (key(stem) == key(wanted) || a.path == *wanted)
                })
            });
            if let Some(image) = image {
                layers.push(Layer::new(LayerKind::Image {
                    src: image.path.clone(),
                    fit: Fit::Cover,
                    motion: Motion::ZoomIn,
                    area: FULL,
                }));
            }
            let text = s.on_screen_text.trim();
            if !text.is_empty() {
                layers.push(Layer::new(LayerKind::Text {
                    text: text.chars().take(400).collect(),
                    size: 11.0,
                    color: None,
                    font: Font::Display,
                    align: Align::Center,
                    reveal: Reveal::Words,
                    area: Area {
                        x: 8.0,
                        y: 25.0,
                        w: 84.0,
                        h: 45.0,
                    },
                }));
            }
            PlanScene {
                number: s.number,
                duration_seconds: s.duration_seconds,
                narration: s.narration.trim().into(),
                narration_file: None,
                narration_take: 0,
                transition: Transition::Cut,
                layers,
                sound_effects: vec![],
            }
        })
        .collect();
    PlanDoc {
        schema: SCHEMA.into(),
        title: doc.title.clone(),
        format: doc.format,
        script_version,
        style,
        captions: true,
        pace: None,
        music: None,
        scenes,
    }
}

/// Cores do molde do canal: a mais escura no fundo e a mais viva no destaque.
fn mold_style(store: &Store, channel_id: &str) -> Result<Style> {
    let mut style = Style {
        background: "#0b0c0f".into(),
        text: "#ffffff".into(),
        accent: "#d71920".into(),
    };
    let Some(mold) = store
        .list_blueprints(channel_id)?
        .into_iter()
        .find(|b| b.is_mold)
    else {
        return Ok(style);
    };
    let Ok(doc) = vortex_video_analysis::load(store, channel_id, mold.id) else {
        return Ok(style);
    };
    let colors: Vec<(String, f64, f64)> = doc
        .measured
        .palette
        .iter()
        .filter(|s| is_color(&s.hex))
        .map(|s| {
            let v = |i| f64::from(u8::from_str_radix(&s.hex[i..i + 2], 16).unwrap_or(0));
            let (r, g, b) = (v(1), v(3), v(5));
            let light = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
            let vivid = (r.max(g).max(b) - r.min(g).min(b)) / 255.0;
            (s.hex.clone(), light, vivid)
        })
        .collect();
    // Um fundo de tom médio ou de cor viva deixaria o texto difícil de ler: um azul
    // puro tem pouca luminância, mas não é escuro.
    let dark = colors
        .iter()
        .filter(|(_, light, vivid)| *light < 0.12 && *vivid < 0.3);
    if let Some((hex, ..)) = dark.min_by(|a, b| a.1.total_cmp(&b.1)) {
        style.background = hex.clone();
    }
    if let Some((hex, _, vivid)) = colors.iter().max_by(|a, b| a.2.total_cmp(&b.2)) {
        if *vivid > 0.35 && *hex != style.background {
            style.accent = hex.clone();
        }
    }
    Ok(style)
}
