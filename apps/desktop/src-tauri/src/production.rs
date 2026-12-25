//! Comandos de produção, renderização, materiais e pacote de publicação.

use crate::{
    commands::{internal, with_store, CmdResult, CommandError},
    models::{self, read_secret, remove_secret, save_secret},
    video::{own_store, Jobs},
    AppState,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};
use tauri::{ipc::Channel, AppHandle, Manager, State};
use vortex_agent::{NarrateAhead, Studio};
use vortex_production::{
    self as production, Asset, Component, Engine, EngineStatus, Finding, Generator, Narrator,
    NarratorStatus, NarratorVoice, PackageDoc, PlanDoc, ProductionError, Progress, RenderOptions,
    Source, Voice, VoiceStudioStatus,
};
use vortex_storage::{Author, DocKind, DocVersion, Format, Render, Store};

const VOICE: &str = "voice";

impl From<ProductionError> for CommandError {
    fn from(e: ProductionError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

fn engine(app: &AppHandle) -> CmdResult<Engine> {
    // O teste ponta a ponta usa um motor já instalado. Não existe na versão distribuída.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("VORTEX_ENGINE_DIR") {
        let browser = std::env::var_os("VORTEX_BROWSER").map(PathBuf::from);
        return Ok(Engine::new(dir.into(), browser));
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| internal(format!("Pasta de dados do aplicativo indisponível: {e}")))?;
    Ok(Engine::new(dir.join("engine"), None))
}

pub(crate) fn narrator(app: &AppHandle) -> CmdResult<Narrator> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("VORTEX_NARRATOR_DIR") {
        let narrator = Narrator::new(dir.into());
        return Ok(match std::env::var("VORTEX_VOICESTUDIO") {
            Ok(url) => narrator.with_voicestudio(&url),
            Err(_) => narrator,
        });
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| internal(format!("Pasta de dados do aplicativo indisponível: {e}")))?;
    Ok(Narrator::new(dir.join("narrator")))
}

/// Voz geral ou, com `channel`, a que o canal definiu.
fn stored_voice(store: &Store, channel: Option<&str>) -> CmdResult<Option<Voice>> {
    let key = voice_key(channel);
    Ok(store
        .setting(&key)?
        .and_then(|json| serde_json::from_str(&json).ok()))
}

fn voice_key(channel: Option<&str>) -> String {
    channel.map_or(VOICE.into(), |id| format!("{VOICE}:{id}"))
}

/// A voz do canal ou, se ele não tiver uma, a geral.
fn voice(store: &Store, channel: &str) -> CmdResult<Voice> {
    Ok(match stored_voice(store, Some(channel))? {
        Some(voice) => voice,
        None => stored_voice(store, None)?.unwrap_or_default(),
    })
}

pub(crate) fn studio(app: &AppHandle, state: &AppState, channel: &str) -> CmdResult<Studio> {
    let (voice, idiom) = with_store(state, "voice", |s| {
        Ok((
            voice(s, channel)?,
            s.get_channel(channel)?.identity.language,
        ))
    })?;
    let narrator = narrator(app)?.with_language(&idiom);
    let (app_, voice_, narrator_) = (app.clone(), voice.clone(), narrator.clone());
    let ahead: NarrateAhead = Arc::new(move |channel, project| {
        let (app, voice, narrator) = (app_.clone(), voice_.clone(), narrator_.clone());
        Box::pin(async move {
            let Ok(store) = own_store(&app) else { return };
            // A renderização tenta de novo e mostra o motivo, se este erro continuar.
            if let Err(e) =
                production::narrate_all(&store, &narrator, &channel, &project, &voice).await
            {
                tracing::warn!("narração adiantada: {e}");
            }
        })
    });
    Ok(Studio {
        engine: engine(app)?,
        voice,
        narrator,
        ahead: Some(ahead),
        generator: generator(state)?,
    })
}

const GENERATOR: &str = "generator";
const MUSE_KEY: &str = "muse-api";
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GeneratorSource {
    Off,
    MuseCode,
    MuseApi,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct GeneratorChoice {
    source: GeneratorSource,
    /// Gasto máximo por pedido ao assistente, em dólares. Só vale para a API.
    limit: f64,
}

#[derive(Serialize)]
pub struct GeneratorStatus {
    #[serde(flatten)]
    choice: GeneratorChoice,
    has_key: bool,
    /// O Muse Code foi encontrado neste computador.
    installed: bool,
}

fn generator_choice(store: &Store) -> CmdResult<GeneratorChoice> {
    let saved = store.setting(GENERATOR)?;
    Ok(saved
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or(GeneratorChoice {
            source: GeneratorSource::Off,
            limit: 5.0,
        }))
}

fn generator(state: &AppState) -> CmdResult<Option<Generator>> {
    let choice = with_store(state, "generator", |s| generator_choice(s))?;
    // O teste ponta a ponta fala com um servidor de mentira, sem cofre nem chave.
    #[cfg(debug_assertions)]
    if let (Ok(base), true) = (
        std::env::var("VORTEX_TEST_MUSE"),
        choice.source == GeneratorSource::MuseApi,
    ) {
        let source = Source::MuseApi {
            key: "teste".into(),
        };
        let wait = std::time::Duration::from_millis(50);
        return Ok(Some(
            Generator::new(source, choice.limit).with_address(&base, wait),
        ));
    }
    let source = match choice.source {
        GeneratorSource::Off => return Ok(None),
        GeneratorSource::MuseCode => Source::MuseCode,
        GeneratorSource::MuseApi => match read_secret(MUSE_KEY)? {
            Some(key) => Source::MuseApi { key },
            None => return Ok(None),
        },
    };
    Ok(Some(Generator::new(source, choice.limit)))
}

#[tauri::command(async)]
pub fn get_generator(state: State<AppState>) -> CmdResult<GeneratorStatus> {
    let choice = with_store(&state, "get_generator", |s| generator_choice(s))?;
    Ok(GeneratorStatus {
        choice,
        has_key: matches!(read_secret(MUSE_KEY), Ok(Some(_))),
        installed: vortex_native_tools::find_program("muse").is_some(),
    })
}

#[tauri::command(async)]
pub fn set_generator(state: State<AppState>, choice: GeneratorChoice) -> CmdResult<()> {
    if !(0.01..=500.0).contains(&choice.limit) {
        return Err(internal("O limite vai de US$ 0,01 a US$ 500."));
    }
    let json = serde_json::to_string(&choice).map_err(|e| internal(e.to_string()))?;
    with_store(&state, "set_generator", |s| {
        Ok(s.set_setting(GENERATOR, Some(&json))?)
    })
}

/// Chave nula exclui a salva.
#[tauri::command(async)]
pub fn save_generator_key(key: Option<String>) -> CmdResult<()> {
    match key.as_deref().map(str::trim) {
        None => remove_secret(MUSE_KEY),
        Some("") => Err(internal("Digite a chave.")),
        Some(key) => save_secret(MUSE_KEY, key),
    }
}

/// Confere o login ou a chave. Não gera nem cobra nada.
#[tauri::command]
pub async fn test_generator(state: State<'_, AppState>) -> CmdResult<()> {
    match generator(&state)? {
        Some(generator) => Ok(generator.test().await?),
        None => Err(internal("Salve a chave antes de testar.")),
    }
}

#[derive(Clone, Serialize)]
pub struct Step {
    step: String,
    percent: Option<u8>,
}

pub(crate) fn reporter(channel: Channel<Step>) -> Progress {
    Arc::new(move |step, percent| {
        let _ = channel.send(Step {
            step: step.into(),
            percent,
        });
    })
}

fn data_url(kind: &str, bytes: &[u8]) -> String {
    format!("data:{kind};base64,{}", STANDARD.encode(bytes))
}

#[tauri::command(async)]
pub fn engine_status(app: AppHandle) -> CmdResult<EngineStatus> {
    Ok(engine(&app)?.status())
}

/// `license` confirma que o usuário pode usar o Remotion na licença dele.
#[tauri::command]
pub async fn install_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    license: bool,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    if !license {
        return Err(internal(
            "Confirme a licença do Remotion antes de instalar.",
        ));
    }
    let engine = engine(&app)?;
    let progress = reporter(on_step);
    state.jobs.run("engine", engine.install(&progress)).await
}

/// Nulo se o canal usa a voz geral. Sem canal, devolve a geral.
#[tauri::command(async)]
pub fn get_voice(state: State<AppState>, channel_id: Option<String>) -> CmdResult<Option<Voice>> {
    with_store(&state, "get_voice", |s| {
        let saved = stored_voice(s, channel_id.as_deref())?;
        Ok(match channel_id {
            Some(_) => saved,
            None => Some(saved.unwrap_or_default()),
        })
    })
}

#[tauri::command(async)]
pub fn set_voice(
    state: State<AppState>,
    channel_id: Option<String>,
    voice: Option<Voice>,
) -> CmdResult<()> {
    let json = voice
        .map(|v| serde_json::to_string(&v))
        .transpose()
        .map_err(|e| internal(e.to_string()))?;
    with_store(&state, "set_voice", |s| {
        if let Some(id) = &channel_id {
            s.channel_dir(id)?;
        }
        Ok(s.set_setting(&voice_key(channel_id.as_deref()), json.as_deref())?)
    })
}

/// Áudio de amostra, como endereço `data:`.
#[tauri::command]
pub async fn speak_sample(
    app: AppHandle,
    state: State<'_, AppState>,
    voice: Voice,
    on_step: Channel<Step>,
) -> CmdResult<String> {
    let narrator = narrator(&app)?;
    let progress = reporter(on_step);
    let job = production::speak_sample(&voice, &narrator, &progress);
    Ok(data_url("audio/wav", &state.jobs.run("voice", job).await?))
}

/// Gera a fala de uma cena, para ouvir antes de renderizar.
#[tauri::command]
pub async fn speak_scene(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    plan: Option<PlanDoc>,
    scene: u32,
    on_step: Channel<Step>,
) -> CmdResult<String> {
    let studio = studio(&app, &state, &channel_id)?;
    let store = own_store(&app)?;
    let progress = reporter(on_step);
    let job = production::narrate(
        &store,
        &studio.narrator,
        &channel_id,
        &project_id,
        plan,
        scene,
        &studio.voice,
        &progress,
    );
    // O mesmo nome da renderização: as duas gravam na mesma pasta de áudio.
    Ok(data_url(
        "audio/wav",
        &state.jobs.run(&project_id, job).await?,
    ))
}

#[tauri::command(async)]
pub fn narrator_status(app: AppHandle) -> CmdResult<NarratorStatus> {
    Ok(narrator(&app)?.status())
}

#[tauri::command]
pub async fn voicestudio_status(app: AppHandle) -> CmdResult<VoiceStudioStatus> {
    Ok(narrator(&app)?.voicestudio_status().await?)
}

/// Abre o VoiceStudio em segundo plano e espera ele ficar pronto.
#[tauri::command]
pub async fn open_voicestudio(
    app: AppHandle,
    state: State<'_, AppState>,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    let narrator = narrator(&app)?;
    let progress = reporter(on_step);
    let job = narrator.open_voicestudio(&progress);
    state.jobs.run("voicestudio", job).await?;
    Ok(())
}

#[tauri::command]
pub async fn install_narrator(
    app: AppHandle,
    state: State<'_, AppState>,
    component: Component,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    let narrator = narrator(&app)?;
    let progress = reporter(on_step);
    state
        .jobs
        .run("narrator", narrator.install(component, &progress))
        .await?;
    // O Voicebox é o narrador principal: passa a valer para os canais sem voz própria.
    if component == Component::Voicebox {
        let voice = Voice {
            engine: production::VoiceEngine::Voicebox,
            model: "narrador".into(),
        };
        let json = serde_json::to_string(&voice).map_err(|e| internal(e.to_string()))?;
        with_store(&state, "install_narrator", |s| {
            Ok(s.set_setting(&voice_key(None), Some(&json))?)
        })?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct SetupStatus {
    ffmpeg: bool,
    node: bool,
    yt_dlp: bool,
    engine: bool,
    /// Há uma voz natural instalada, qualquer que seja.
    voice: bool,
    voicebox: bool,
    piper: bool,
    listener: bool,
    /// Um modelo de IA foi escolhido.
    model: bool,
}

/// O que falta para o Vortex funcionar neste computador.
#[tauri::command(async)]
pub fn setup_status(app: AppHandle, state: State<AppState>) -> CmdResult<SetupStatus> {
    let tools = vortex_native_tools::detect_tools();
    let version = |id: &str| tools.iter().find(|t| t.id == id)?.version.as_deref();
    // O motor precisa do Node.js 22. Um mais antigo conta como ausente.
    let node = version("node")
        .and_then(|v| {
            v.trim_start_matches('v')
                .split('.')
                .next()?
                .parse::<u32>()
                .ok()
        })
        .is_some_and(|major| major >= 22)
        && vortex_native_tools::is_installed("npm");
    let voices = narrator(&app)?.status();
    Ok(SetupStatus {
        ffmpeg: version("ffmpeg").is_some() && version("ffprobe").is_some(),
        node,
        yt_dlp: version("yt-dlp").is_some(),
        engine: engine(&app)?.status() == production::EngineStatus::Ready,
        voice: voices.voicebox || voices.kokoro || voices.qwen || voices.piper,
        voicebox: voices.voicebox,
        piper: voices.piper,
        listener: voices.listener,
        model: with_store(&state, "setup_status", |s| {
            models::chosen_model(s, models::Role::Agent)
        })?
        .is_some(),
    })
}

#[tauri::command]
pub async fn install_program(
    state: State<'_, AppState>,
    program: production::Program,
    on_step: Channel<Step>,
) -> CmdResult<()> {
    let Some(dir) = vortex_native_tools::own_programs() else {
        return Err(internal(
            "A pasta de dados do aplicativo não foi encontrada.",
        ));
    };
    let progress = reporter(on_step);
    let job = production::install_program(&dir, program, &progress);
    state.jobs.run("program", job).await
}

#[tauri::command(async)]
pub fn uninstall_narrator(app: AppHandle, component: Component) -> CmdResult<()> {
    Ok(narrator(&app)?.uninstall(component)?)
}

#[tauri::command]
pub async fn create_voice(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: String,
    on_step: Channel<Step>,
) -> CmdResult<NarratorVoice> {
    let narrator = narrator(&app)?;
    let progress = reporter(on_step);
    let job = narrator.create_voice(&name, &description, &progress);
    state.jobs.run("narrator", job).await
}

#[tauri::command(async)]
pub fn delete_voice(app: AppHandle, id: String) -> CmdResult<()> {
    Ok(narrator(&app)?.delete_voice(&id)?)
}

#[tauri::command(async)]
pub fn list_assets(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Asset>> {
    let dir = with_store(&state, "list_assets", |s| Ok(s.channel_dir(&channel_id)?))?;
    Ok(production::list_assets(&dir)?)
}

#[tauri::command(async)]
pub fn import_assets(
    state: State<AppState>,
    channel_id: String,
    paths: Vec<PathBuf>,
) -> CmdResult<Vec<String>> {
    let dir = with_store(&state, "import_assets", |s| {
        Ok(s.require_available(&channel_id)?)
    })?;
    Ok(production::import_assets(&dir, &paths)?)
}

#[derive(Serialize)]
pub struct ProductionView {
    /// Versão mostrada em `plan`.
    version: u32,
    current: u32,
    plan: PlanDoc,
    findings: Vec<Finding>,
    versions: Vec<DocVersion>,
    /// Versão atual do roteiro; diferente da do plano quando ele ficou para trás.
    script_version: Option<u32>,
    renders: Vec<Render>,
}

#[tauri::command(async)]
pub fn get_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    version: Option<u32>,
) -> CmdResult<ProductionView> {
    with_store(&state, "get_production", |s| {
        let (current, plan) = production::load_or_create(s, &channel_id, &project_id)?;
        let plan = match version.filter(|v| *v != current) {
            Some(v) => production::load_version(s, &channel_id, &project_id, v)?,
            None => plan,
        };
        Ok(ProductionView {
            version: version.unwrap_or(current),
            current,
            findings: production::check(&plan, &s.channel_dir(&channel_id)?)?,
            versions: s.list_project_doc_versions(&channel_id, &project_id, DocKind::Plan)?,
            script_version: s
                .project_script(&channel_id, &project_id)?
                .map(|s| s.version),
            renders: s.list_renders(&channel_id, &project_id)?,
            plan,
        })
    })
}

#[tauri::command(async)]
pub fn save_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    plan: PlanDoc,
    notes: String,
) -> CmdResult<u32> {
    with_store(&state, "save_production", |s| {
        let (version, _) =
            production::save(s, &channel_id, &project_id, plan, Author::User, &notes)?;
        Ok(version)
    })
}

#[tauri::command(async)]
pub fn refresh_production(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<u32> {
    with_store(&state, "refresh_production", |s| {
        Ok(production::refresh(s, &channel_id, &project_id)?.0)
    })
}

#[derive(Serialize)]
pub struct Drawn {
    images: Vec<(u32, String)>,
    findings: Vec<Finding>,
}

/// `plan` permite ver mudanças ainda não salvas.
#[tauri::command]
pub async fn preview_scenes(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    plan: Option<PlanDoc>,
    scenes: Vec<u32>,
    format: Option<Format>,
) -> CmdResult<Drawn> {
    let studio = studio(&app, &state, &channel_id)?;
    let store = own_store(&app)?;
    let job = production::preview(
        &store,
        &studio.engine,
        &channel_id,
        &project_id,
        plan,
        &scenes,
        format,
        &studio.voice,
    );
    let (images, findings) = state
        .jobs
        .run(&format!("preview-{project_id}"), job)
        .await?;
    Ok(Drawn {
        images: images
            .into_iter()
            .map(|(n, jpeg)| (n, data_url("image/jpeg", &jpeg)))
            .collect(),
        findings,
    })
}

#[tauri::command]
pub async fn render_video(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    format: Format,
    lines: u32,
    on_step: Channel<Step>,
) -> CmdResult<Render> {
    let studio = studio(&app, &state, &channel_id)?;
    let store = own_store(&app)?;
    let options = RenderOptions {
        format: Some(format),
        lines,
        voice: studio.voice,
        narrator: studio.narrator,
    };
    let progress = reporter(on_step);
    let job = production::render(
        &store,
        &studio.engine,
        &channel_id,
        &project_id,
        &options,
        &progress,
    );
    let done = state.jobs.run(&project_id, job).await;
    if !matches!(&done, Err(e) if e.code == "cancelled" || e.code == "busy") {
        let title = with_store(&state, "render_video", |s| {
            Ok(s.get_project(&channel_id, &project_id)?.title)
        })?;
        let what = format!("Renderização de {title}");
        state.runs.finish(&channel_id, &what, done.is_ok());
    }
    done
}

/// Interrompe a renderização de um vídeo ou, com `engine`, a instalação do motor.
#[tauri::command]
pub fn cancel_production(jobs: State<AppState>, id: String) {
    Jobs::cancel(&jobs.jobs, &id);
}

#[derive(Serialize)]
pub struct PackageView {
    /// Nulo enquanto é só uma sugestão.
    version: Option<u32>,
    doc: PackageDoc,
}

#[tauri::command(async)]
pub fn get_package(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<PackageView> {
    with_store(&state, "get_package", |s| {
        let (version, doc) = production::load_package(s, &channel_id, &project_id)?;
        Ok(PackageView { version, doc })
    })
}

#[tauri::command(async)]
pub fn save_package(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
    doc: PackageDoc,
) -> CmdResult<u32> {
    with_store(&state, "save_package", |s| {
        Ok(production::save_package(
            s,
            &channel_id,
            &project_id,
            doc,
            Author::User,
            "",
        )?)
    })
}

/// Com `keep`, grava `final/thumbnail.png`.
#[tauri::command]
pub async fn draw_thumbnail(
    app: AppHandle,
    state: State<'_, AppState>,
    channel_id: String,
    project_id: String,
    doc: PackageDoc,
    keep: bool,
) -> CmdResult<Drawn> {
    let engine = engine(&app)?;
    let store = own_store(&app)?;
    let job = production::render_thumbnail(&store, &engine, &channel_id, &project_id, &doc, keep);
    let (png, findings) = state
        .jobs
        .run(&format!("thumbnail-{project_id}"), job)
        .await?;
    Ok(Drawn {
        images: vec![(1, data_url("image/png", &png))],
        findings,
    })
}

#[tauri::command(async)]
pub fn export_video(
    state: State<AppState>,
    channel_id: String,
    project_id: String,
) -> CmdResult<Vec<String>> {
    with_store(&state, "export_video", |s| {
        Ok(production::export(s, &channel_id, &project_id)?)
    })
}
