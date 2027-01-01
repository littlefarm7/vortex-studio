//! Comandos do gerenciamento de entidades, lixeira, Skills e armazenamento.
//! A regra de dados fica em `vortex-storage`; aqui ficam só os caminhos do app
//! e a verificação de tarefas em andamento.

use crate::{
    commands::{internal, with_store, CmdResult, CommandError},
    AppState,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use vortex_storage::{
    ChannelDeleteMode, DeleteOptions, ResourceInput, StorageBreakdown, StorageItem, Store,
    TrashItem, TrashRestore, TrashRetention,
};

fn busy() -> CommandError {
    CommandError {
        code: "busy",
        message:
            "Há uma produção, renderização ou análise em andamento. Cancele a tarefa ou aguarde antes de excluir."
                .into(),
    }
}

#[tauri::command(async)]
pub fn manage_channel_summary(
    state: State<AppState>,
    channel_id: String,
) -> CmdResult<vortex_storage::ChannelSummary> {
    with_store(&state, "manage_channel_summary", |s| {
        Ok(s.channel_summary(&channel_id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_channel(
    state: State<AppState>,
    channel_id: String,
    mode: ChannelDeleteMode,
) -> CmdResult<Option<i64>> {
    if mode != ChannelDeleteMode::Archive && state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_delete_channel", |s| {
        Ok(s.delete_channel(&channel_id, mode)?)
    })
}

#[tauri::command(async)]
pub fn manage_duplicate_channel(
    state: State<AppState>,
    channel_id: String,
    parent: Option<PathBuf>,
) -> CmdResult<vortex_storage::Channel> {
    with_store(&state, "manage_duplicate_channel", |s| {
        Ok(s.duplicate_channel(&channel_id, parent.as_deref().unwrap_or(Path::new("")))?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_projects(
    state: State<AppState>,
    ids: Vec<String>,
    options: DeleteOptions,
) -> CmdResult<Vec<i64>> {
    if ids.iter().any(|id| state.jobs.running_for_project(id)) || state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_delete_projects", |s| {
        Ok(s.delete_projects(&ids, &options)?)
    })
}

#[tauri::command(async)]
pub fn manage_update_project(
    state: State<AppState>,
    channel_id: String,
    id: String,
    title: String,
    format: vortex_storage::Format,
) -> CmdResult<()> {
    with_store(&state, "manage_update_project", |s| {
        // Se a tarefa do vídeo estiver rodando, o projeto não pode mudar de identidade no meio.
        s.update_project(&channel_id, &id, &title, format)?;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn manage_duplicate_project(
    state: State<AppState>,
    channel_id: String,
    id: String,
) -> CmdResult<vortex_storage::Project> {
    with_store(&state, "manage_duplicate_project", |s| {
        Ok(s.duplicate_project(&channel_id, &id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<i64> {
    with_store(&state, "manage_delete_blueprint", |s| {
        Ok(s.delete_blueprint(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_blueprint_dependencies(
    state: State<AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<Vec<String>> {
    with_store(&state, "manage_blueprint_dependencies", |s| {
        Ok(s.blueprint_dependencies(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_duplicate_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    title: Option<String>,
) -> CmdResult<vortex_storage::Blueprint> {
    with_store(&state, "manage_duplicate_blueprint", |s| {
        Ok(s.duplicate_blueprint(&channel_id, id, title.as_deref())?)
    })
}

#[tauri::command(async)]
pub fn manage_update_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    title: String,
) -> CmdResult<()> {
    with_store(&state, "manage_update_blueprint", |s| {
        Ok(s.update_blueprint_title(&channel_id, id, &title)?)
    })
}

#[tauri::command(async)]
pub fn manage_archive_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    archived: bool,
) -> CmdResult<()> {
    with_store(&state, "manage_archive_blueprint", |s| {
        Ok(s.archive_blueprint(&channel_id, id, archived)?)
    })
}

#[tauri::command(async)]
pub fn manage_transfer_blueprint(
    state: State<AppState>,
    from_channel: String,
    id: i64,
    to_channel: String,
) -> CmdResult<()> {
    with_store(&state, "manage_transfer_blueprint", |s| {
        Ok(s.transfer_blueprint(&from_channel, id, &to_channel)?)
    })
}

#[tauri::command(async)]
pub fn manage_restore_blueprint_version(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    version: u32,
) -> CmdResult<()> {
    with_store(&state, "manage_restore_blueprint_version", |s| {
        Ok(s.restore_blueprint_version(&channel_id, id, version)?)
    })
}

#[tauri::command(async)]
pub fn manage_export_blueprint(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    destination: PathBuf,
) -> CmdResult<PathBuf> {
    let package = with_store(&state, "manage_export_blueprint", |s| {
        let blueprint = s.get_blueprint(&channel_id, id)?;
        let versions = s.list_blueprint_versions(&channel_id, id)?;
        let mut entries = Vec::new();
        for version in versions {
            entries.push(serde_json::json!({
                "number": version.number,
                "notes": version.notes,
                "content": s.blueprint_content(&channel_id, id, version.number)?,
            }));
        }
        Ok(serde_json::json!({
            "format": "vortex-mold/1",
            "title": blueprint.title,
            "versions": entries,
        }))
    })?;
    let name = format!(
        "{}.vortex-mold.json",
        vortex_storage::folder_name(package["title"].as_str().unwrap_or("molde"))
    );
    std::fs::create_dir_all(&destination)
        .map_err(|e| internal(format!("Não foi possível gravar a exportação: {e}")))?;
    let path = destination.join(name);
    std::fs::write(&path, serde_json::to_vec_pretty(&package).unwrap())
        .map_err(|e| internal(format!("Não foi possível gravar a exportação: {e}")))?;
    Ok(path)
}

#[tauri::command(async)]
pub fn manage_import_blueprint(
    state: State<AppState>,
    channel_id: String,
    path: PathBuf,
) -> CmdResult<vortex_storage::Blueprint> {
    let data =
        std::fs::read(&path).map_err(|e| internal(format!("Não foi possível ler o molde: {e}")))?;
    let package: serde_json::Value =
        serde_json::from_slice(&data).map_err(|_| internal("Arquivo de molde inválido."))?;
    if package["format"] != "vortex-mold/1" {
        return Err(internal(
            "Este arquivo não é um molde exportado pelo Vortex.",
        ));
    }
    let mut versions = package["versions"]
        .as_array()
        .cloned()
        .ok_or_else(|| internal("Molde sem versões."))?;
    versions.sort_by_key(|v| v["number"].as_i64().unwrap_or(0));
    let latest = versions
        .last()
        .ok_or_else(|| internal("Molde sem versões."))?;
    let title = package["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Molde importado");
    let content = latest["content"].clone();
    with_store(&state, "manage_import_blueprint", |s| {
        Ok(s.save_blueprint(
            &channel_id,
            None,
            title,
            &content,
            vortex_storage::Author::User,
            "Importado de arquivo",
        )?)
    })
}

#[tauri::command(async)]
pub fn manage_list_resources(
    state: State<AppState>,
    channel_id: String,
    kind: Option<String>,
) -> CmdResult<Vec<vortex_storage::ManagedResource>> {
    with_store(&state, "manage_list_resources", |s| {
        Ok(s.list_resources(&channel_id, kind.as_deref())?)
    })
}

#[tauri::command(async)]
pub fn manage_save_resource(
    state: State<AppState>,
    id: Option<String>,
    input: ResourceInput,
) -> CmdResult<vortex_storage::ManagedResource> {
    with_store(&state, "manage_save_resource", |s| {
        Ok(s.save_resource(id.as_deref(), &input)?)
    })
}

#[tauri::command(async)]
pub fn manage_duplicate_resource(
    state: State<AppState>,
    channel_id: String,
    id: String,
) -> CmdResult<vortex_storage::ManagedResource> {
    with_store(&state, "manage_duplicate_resource", |s| {
        Ok(s.duplicate_resource(&channel_id, &id)?)
    })
}

#[tauri::command(async)]
pub fn manage_archive_resource(
    state: State<AppState>,
    channel_id: String,
    id: String,
    archived: bool,
) -> CmdResult<()> {
    with_store(&state, "manage_archive_resource", |s| {
        Ok(s.archive_resource(&channel_id, &id, archived)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_resource(
    state: State<AppState>,
    channel_id: String,
    id: String,
) -> CmdResult<i64> {
    with_store(&state, "manage_delete_resource", |s| {
        Ok(s.trash_resource(&channel_id, &id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_reference(
    state: State<AppState>,
    channel_id: String,
    id: i64,
) -> CmdResult<i64> {
    if state.jobs.running(&format!("reference-{id}")) || state.jobs.running(&format!("ref-{id}")) {
        return Err(busy());
    }
    with_store(&state, "manage_delete_reference", |s| {
        Ok(s.trash_reference(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_script(state: State<AppState>, channel_id: String, id: i64) -> CmdResult<i64> {
    with_store(&state, "manage_delete_script", |s| {
        Ok(s.trash_script(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_memory(state: State<AppState>, channel_id: String, id: i64) -> CmdResult<i64> {
    with_store(&state, "manage_delete_memory", |s| {
        Ok(s.trash_memory(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_render(
    state: State<AppState>,
    channel_id: String,
    id: i64,
    project_id: String,
) -> CmdResult<i64> {
    if state.jobs.running_for_project(&project_id) {
        return Err(busy());
    }
    with_store(&state, "manage_delete_render", |s| {
        Ok(s.trash_render(&channel_id, id)?)
    })
}

#[tauri::command(async)]
pub fn manage_delete_file(
    state: State<AppState>,
    channel_id: String,
    relative: String,
    kind: String,
) -> CmdResult<i64> {
    if state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_delete_file", |s| {
        Ok(s.trash_file(&channel_id, &relative, &kind)?)
    })
}

#[tauri::command(async)]
pub fn manage_list_trash(state: State<AppState>) -> CmdResult<Vec<TrashItem>> {
    with_store(&state, "manage_list_trash", |s| Ok(s.list_trash()?))
}

#[tauri::command(async)]
pub fn manage_restore_trash(state: State<AppState>, id: i64) -> CmdResult<TrashRestore> {
    with_store(&state, "manage_restore_trash", |s| Ok(s.restore_trash(id)?))
}

#[tauri::command(async)]
pub fn manage_purge_trash(state: State<AppState>, id: i64) -> CmdResult<()> {
    if state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_purge_trash", |s| Ok(s.purge_trash(id)?))
}

#[tauri::command(async)]
pub fn manage_empty_trash(state: State<AppState>) -> CmdResult<usize> {
    if state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_empty_trash", |s| Ok(s.empty_trash()?))
}

#[tauri::command(async)]
pub fn manage_get_retention(state: State<AppState>) -> CmdResult<TrashRetention> {
    with_store(&state, "manage_get_retention", |s| Ok(s.retention()))
}

#[tauri::command(async)]
pub fn manage_set_retention(state: State<AppState>, days: i64) -> CmdResult<TrashRetention> {
    with_store(&state, "manage_set_retention", |s| {
        Ok(s.set_retention(days)?)
    })
}

#[tauri::command(async)]
pub fn manage_purge_expired(state: State<AppState>) -> CmdResult<usize> {
    if state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_purge_expired", |s| {
        Ok(s.purge_expired_trash()?)
    })
}

#[tauri::command(async)]
pub fn manage_history(state: State<AppState>) -> CmdResult<Vec<serde_json::Value>> {
    with_store(&state, "manage_history", |s| Ok(s.management_history(200)?))
}

#[tauri::command(async)]
pub fn manage_storage(app: AppHandle, state: State<AppState>) -> CmdResult<StorageBreakdown> {
    let mut report = with_store(&state, "manage_storage", |s| Ok(s.storage_breakdown()?))?;
    if let Ok(data) = app.path().app_data_dir() {
        for (label, name, category) in [
            (
                "Modelos de inteligência artificial",
                "ia-local",
                "Modelos de IA",
            ),
            (
                "Motor de vídeo e dependências",
                "engine",
                "Motores de produção",
            ),
            ("Skills globais", "skills", "Skills"),
            ("Voz e narração", "narrator", "Motores de produção"),
            ("Programas instalados", "programas", "Dependências"),
            ("Banco de dados", "vortex.db", "Banco de dados"),
        ] {
            let path = data.join(name);
            if path.exists() {
                let bytes = dir_bytes(&path);
                report.items.push(StorageItem {
                    label: label.into(),
                    path: path.to_string_lossy().into_owned(),
                    category: category.into(),
                    bytes,
                    orphan: false,
                    duplicate: None,
                });
                report.total += bytes;
            }
        }
        report.items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    }
    Ok(report)
}

fn dir_bytes(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    std::fs::read_dir(path)
        .map(|entries| entries.flatten().map(|e| dir_bytes(&e.path())).sum())
        .unwrap_or(0)
}

#[tauri::command(async)]
pub fn manage_managed_files(
    state: State<AppState>,
    channel_id: String,
) -> CmdResult<Vec<StorageItem>> {
    with_store(&state, "manage_managed_files", |s| {
        Ok(s.managed_files(&channel_id)?)
    })
}

#[tauri::command(async)]
pub fn manage_cleanup(state: State<AppState>, category: String) -> CmdResult<(usize, u64)> {
    if state.jobs.running_any() {
        return Err(busy());
    }
    with_store(&state, "manage_cleanup", |s| {
        Ok(s.cleanup_storage(&category)?)
    })
}

#[tauri::command(async)]
pub fn manage_project_summary(
    state: State<AppState>,
    channel_id: String,
    id: String,
) -> CmdResult<serde_json::Value> {
    with_store(&state, "manage_project_summary", |s| {
        Ok(s.project_summary(&channel_id, &id)?)
    })
}

#[derive(Serialize)]
pub struct SkillCatalogItem {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub version: Option<u32>,
    pub category: String,
    pub origin: String,
    pub dependencies: Vec<String>,
    pub tools: Vec<String>,
    pub channels: Vec<String>,
    pub channel_id: Option<String>,
    pub enabled: bool,
    pub updated_at: i64,
    pub protected: bool,
    pub history: usize,
    pub tests: serde_json::Value,
}

/// Lista todas as Skills com o contexto que o Skill Manager mostra.
#[tauri::command(async)]
pub fn manage_skill_catalog(app: AppHandle) -> CmdResult<Vec<SkillCatalogItem>> {
    let factory = crate::skills::factory(&app)?;
    let channels = with_store(&app.state::<AppState>(), "manage_skill_catalog", |s| {
        Ok(s.list_channels()?)
    })?;
    let channel_names: std::collections::HashMap<String, String> = channels
        .iter()
        .map(|c| (c.id.clone(), c.identity.name.clone()))
        .collect();
    let mut skills = factory.list(None).map_err(CommandError::from)?;
    for channel in &channels {
        skills.extend(
            factory
                .list(Some(&channel.id))
                .map_err(CommandError::from)?,
        );
    }
    let mut items = Vec::new();
    for skill in skills {
        let detail = factory.detail(&skill.id).map_err(CommandError::from)?;
        let app_latest = detail
            .versions
            .iter()
            .any(|v| v.author == vortex_storage::Author::App);
        let imported = detail
            .events
            .iter()
            .any(|e| e.message.to_lowercase().contains("import"));
        let experimental = detail
            .versions
            .iter()
            .any(|v| v.report.to_string().contains("test"));
        let protected = matches!(skill.slug.as_str(), "rea-video" | "video-blueprint")
            && skill.channel_id.is_none();
        let category = if protected {
            "core"
        } else if skill.channel_id.is_some() {
            "channel"
        } else if imported {
            "imported"
        } else if experimental {
            "experimental"
        } else if app_latest {
            "global"
        } else {
            "custom"
        };
        let mut dependencies = Vec::new();
        if let Some(number) = detail.versions.first().map(|v| v.number) {
            if let Ok(package) = factory.package(&skill.id, number) {
                let d = package.manifest.dependencies;
                dependencies.extend(d.programs);
                dependencies.extend(d.python.into_iter().map(|p| format!("Python: {p}")));
                dependencies.extend(d.npm.into_iter().map(|p| format!("npm: {p}")));
                if let Some(test) = package.manifest.test {
                    dependencies.push(format!("Teste: {test}"));
                }
            }
        }
        let latest = detail.versions.first();
        items.push(SkillCatalogItem {
            id: skill.id.clone(),
            slug: skill.slug.clone(),
            name: skill.name.clone(),
            description: skill.description.clone(),
            version: skill.active_version,
            category: category.into(),
            origin: if protected || app_latest {
                "Aplicativo"
            } else if imported {
                "Importada"
            } else {
                "Usuário / agente"
            }
            .into(),
            dependencies,
            tools: vec![
                "load_skill".into(),
                "read_skill_file".into(),
                "run_skill_script".into(),
            ],
            channels: skill
                .channel_id
                .as_ref()
                .and_then(|id| channel_names.get(id).cloned())
                .into_iter()
                .collect(),
            channel_id: skill.channel_id.clone(),
            enabled: skill.enabled,
            updated_at: latest.map(|v| v.created_at).unwrap_or(skill.created_at),
            protected,
            history: detail.events.len(),
            tests: latest
                .map(|v| {
                    serde_json::json!({
                        "status": v.status,
                        "report": v.report,
                    })
                })
                .unwrap_or(serde_json::Value::Null),
        });
    }
    Ok(items)
}

#[tauri::command(async)]
pub fn manage_delete_skill(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<i64> {
    let factory = crate::skills::factory(&app)?;
    let skill = with_store(&state, "manage_delete_skill", |s| Ok(s.get_skill(&id)?))?;
    if matches!(skill.slug.as_str(), "rea-video" | "video-blueprint") && skill.channel_id.is_none()
    {
        return Err(CommandError {
            code: "protected",
            message: format!(
                "“{}” é uma Skill essencial do Vortex e não pode ser excluída. Use Restaurar original para recuperar a versão distribuída.",
                skill.name
            ),
        });
    }
    let dir = factory.skill_dir(&id).ok();
    with_store(&state, "manage_delete_skill", |s| {
        Ok(s.trash_skill(&id, dir)?)
    })
}

#[tauri::command(async)]
pub async fn manage_reset_builtin_skill(app: AppHandle, slug: String) -> CmdResult<()> {
    let factory = crate::skills::factory(&app)?;
    factory
        .reinstall_builtin(&slug)
        .await
        .map_err(CommandError::from)?;
    Ok(())
}

#[tauri::command(async)]
pub fn manage_export_skill(app: AppHandle, id: String, destination: PathBuf) -> CmdResult<PathBuf> {
    let factory = crate::skills::factory(&app)?;
    let detail = factory.detail(&id).map_err(CommandError::from)?;
    let target = destination.join(format!(
        "{}-{}",
        detail.skill.slug,
        detail.skill.active_version.unwrap_or(0)
    ));
    let from = factory.skill_dir(&id).map_err(CommandError::from)?;
    std::fs::create_dir_all(&target)
        .map_err(|e| internal(format!("Não foi possível criar a pasta: {e}")))?;
    copy_dir(&from, &target)
        .map_err(|e| internal(format!("Não foi possível exportar a Skill: {e}")))?;
    Ok(target)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// Recria caminhos gerenciados ausentes sem apagar nada do usuário.
pub(crate) fn prepare_store(app: &AppHandle, store: &mut Store) {
    if let Ok(dir) = app.path().app_data_dir() {
        store.set_trash_root(&dir.join("trash"));
    }
    let _ = store.purge_expired_trash();
}
