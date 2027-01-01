//! Comandos de pesquisa, pautas e roteiros.

use crate::{
    commands::{with_store, CmdResult, CommandError},
    models::{read_secret, remove_secret, save_secret},
    AppState,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use vortex_agent::Research;
use vortex_editorial::{EditorialError, Issue, SavedScript, ScriptDoc};
use vortex_research::{SearchKind, SearchQuery, Web, WebError};
use vortex_storage::{
    Author, NewSource, Project, Script, ScriptVersion, Source, SourceKind, Topic, TopicInput,
};

const SEARCH_KEY: &str = "brave-search";

impl From<WebError> for CommandError {
    fn from(e: WebError) -> Self {
        Self {
            code: e.code,
            message: e.message,
        }
    }
}

impl From<EditorialError> for CommandError {
    fn from(e: EditorialError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

pub(crate) fn web() -> CmdResult<Web> {
    // O teste ponta a ponta troca os serviços por um servidor local. Não existe
    // na versão distribuída.
    #[cfg(debug_assertions)]
    if let Ok(base) = std::env::var("VORTEX_TEST_WEB") {
        return Ok(Web::for_tests(vortex_research::Endpoints {
            news: format!("{base}/news"),
            encyclopedia: format!("{base}/{{lang}}/w/api.php"),
            web: format!("{base}/brave"),
            video: Some(format!("{base}/oembed")),
        })?);
    }
    Ok(Web::new()?)
}

pub(crate) fn research() -> CmdResult<Research> {
    Ok(Research {
        web: web()?,
        // Sem cofre, a busca geral fica indisponível e o resto funciona.
        key: read_secret(SEARCH_KEY).ok().flatten(),
    })
}

#[derive(Serialize)]
pub struct FoundSource {
    #[serde(flatten)]
    source: Source,
    snippet: String,
}

#[tauri::command]
pub async fn web_search(
    state: State<'_, AppState>,
    channel_id: String,
    text: String,
    kind: SearchKind,
    language: String,
    days: u32,
) -> CmdResult<Vec<FoundSource>> {
    let key = match kind {
        SearchKind::Web => read_secret(SEARCH_KEY)?,
        _ => None,
    };
    let query = SearchQuery {
        text,
        kind,
        language,
        days,
    };
    let results = web()?
        .search(&query, key.as_deref())
        .await
        .inspect_err(|e| {
            tracing::warn!(code = e.code, "busca: {}", e.message);
        })?;
    with_store(&state, "web_search", |s| {
        results
            .into_iter()
            .map(|r| {
                let source = s.save_source(
                    &channel_id,
                    &NewSource {
                        url: r.url,
                        title: r.title,
                        publisher: r.publisher,
                        date: r.date,
                        kind: SourceKind::Result,
                        content: r.snippet.clone(),
                    },
                )?;
                Ok(FoundSource {
                    source,
                    snippet: r.snippet,
                })
            })
            .collect()
    })
}

/// Lê a página e a guarda como fonte lida.
#[tauri::command]
pub async fn read_page(
    state: State<'_, AppState>,
    channel_id: String,
    url: String,
) -> CmdResult<Source> {
    let page = web()?.read(&url).await.inspect_err(|e| {
        tracing::warn!(code = e.code, "leitura: {}", e.message);
    })?;
    with_store(&state, "read_page", |s| {
        Ok(s.save_source(
            &channel_id,
            &NewSource {
                url: page.url,
                title: page.title,
                publisher: page.publisher,
                date: page.date,
                kind: SourceKind::Page,
                content: page.text.chars().take(200_000).collect(),
            },
        )?)
    })
}

#[tauri::command(async)]
pub fn list_sources(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Source>> {
    with_store(&state, "list_sources", |s| Ok(s.list_sources(&channel_id)?))
}

#[tauri::command(async)]
pub fn source_content(state: State<AppState>, channel_id: String, id: i64) -> CmdResult<String> {
    with_store(&state, "source_content", |s| {
        Ok(s.source_content(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn list_topics(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Topic>> {
    with_store(&state, "list_topics", |s| Ok(s.list_topics(&channel_id)?))
}

#[tauri::command(async)]
pub fn save_topic(
    state: State<AppState>,
    channel_id: String,
    id: Option<i64>,
    input: TopicInput,
) -> CmdResult<Topic> {
    with_store(&state, "save_topic", |s| {
        Ok(s.save_topic(&channel_id, id, &input)?)
    })
}

#[tauri::command(async)]
pub fn list_scripts(state: State<AppState>, channel_id: String) -> CmdResult<Vec<Script>> {
    with_store(&state, "list_scripts", |s| Ok(s.list_scripts(&channel_id)?))
}

#[derive(Serialize)]
pub struct ScriptView {
    script: Script,
    /// Versão mostrada em `doc`.
    version: u32,
    doc: ScriptDoc,
    issues: Vec<Issue>,
    versions: Vec<ScriptVersion>,
}

/// Sem `version`, mostra a atual.
#[tauri::command(async)]
pub fn get_script(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    version: Option<u32>,
) -> CmdResult<ScriptView> {
    with_store(&state, "get_script", |s| {
        let script = s.get_script(&channel_id, id)?;
        let version = version.unwrap_or(script.version);
        let doc = vortex_editorial::load_version(s, &channel_id, id, version)?;
        Ok(ScriptView {
            issues: vortex_editorial::check(
                &doc,
                &s.list_sources(&channel_id)?,
                s.mold_pace(&channel_id)?,
            ),
            versions: s.list_script_versions(&channel_id, id)?,
            script,
            version,
            doc,
        })
    })
}

#[derive(Serialize)]
pub struct StoryboardView {
    script: Script,
    version: u32,
    doc: ScriptDoc,
    board: serde_json::Value,
    html: String,
}

/// Storyboard visual da versão atual ou da versão pedida do roteiro.
#[tauri::command(async)]
pub fn get_storyboard(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    version: Option<u32>,
) -> CmdResult<StoryboardView> {
    with_store(&state, "get_storyboard", |s| {
        let script = s.get_script(&channel_id, id)?;
        let version = version.unwrap_or(script.version);
        let doc = vortex_editorial::load_version(s, &channel_id, id, version)?;
        let (board, html) =
            vortex_editorial::render_storyboard(s, &channel_id, &script, &doc, version)?;
        Ok(StoryboardView {
            script,
            version,
            doc,
            board,
            html,
        })
    })
}

/// Abre a página standalone do storyboard atual no navegador padrão.
#[tauri::command(async)]
pub fn open_script_storyboard(
    app: tauri::AppHandle,
    state: State<AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<()> {
    let path = with_store(&state, "open_script_storyboard", |s| {
        let script = s.get_script(&channel_id, id)?;
        Ok(s.channel_dir(&channel_id)?
            .join("Scripts")
            .join(script.dir_name)
            .join("storyboard.html"))
    })?;
    crate::commands::open_target(&app, &path.to_string_lossy()).map_err(|e| CommandError {
        code: "io",
        message: e,
    })
}

#[derive(Deserialize)]
pub struct ScriptInput {
    id: Option<i64>,
    topic_id: Option<i64>,
    doc: ScriptDoc,
    notes: String,
}

#[tauri::command(async)]
pub fn save_script(
    state: State<AppState>,
    channel_id: String,
    input: ScriptInput,
) -> CmdResult<SavedScript> {
    with_store(&state, "save_script", |s| {
        Ok(vortex_editorial::save(
            s,
            &channel_id,
            input.id,
            input.topic_id,
            input.doc,
            Author::User,
            &input.notes,
        )?)
    })
}

#[tauri::command(async)]
pub fn create_script_video(
    state: State<AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<Project> {
    with_store(&state, "create_script_video", |s| {
        Ok(vortex_editorial::create_video(s, &channel_id, id)?)
    })
}

/// Só informa se há uma chave salva.
#[tauri::command(async)]
pub fn get_search_key() -> CmdResult<bool> {
    Ok(read_secret(SEARCH_KEY)?.is_some())
}

#[tauri::command(async)]
pub fn save_search_key(key: String) -> CmdResult<()> {
    if key.trim().is_empty() {
        return Err(CommandError {
            code: "invalid",
            message: "Informe a chave do Brave Search.".into(),
        });
    }
    save_secret(SEARCH_KEY, &key)
}

#[tauri::command(async)]
pub fn remove_search_key() -> CmdResult<()> {
    remove_secret(SEARCH_KEY)
}
