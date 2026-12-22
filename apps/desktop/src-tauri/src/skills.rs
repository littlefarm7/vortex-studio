//! Comandos das bibliotecas de Skills. As regras ficam em `vortex-skill-factory`.

use crate::commands::{database_path, internal, open_folder, CmdResult, CommandError};
use serde::Deserialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use vortex_skill_factory::{
    Dependencies, Package, Saved, SkillDetail, SkillError, Skills, VersionView,
};
use vortex_storage::{Author, Skill, Store};

impl From<SkillError> for CommandError {
    fn from(e: SkillError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

/// Usa uma conexão própria: validar uma Skill pode demorar.
pub(crate) fn factory(app: &AppHandle) -> CmdResult<Skills> {
    let global = app
        .path()
        .app_data_dir()
        .map_err(|e| internal(format!("Pasta de dados do aplicativo indisponível: {e}")))?
        .join("skills");
    Ok(Skills::new(Store::open(&database_path(app)?)?, global))
}

/// Registra a falha antes de devolvê-la à interface.
fn logged<T>(result: Result<T, SkillError>) -> CmdResult<T> {
    result.map_err(|e| {
        tracing::warn!(code = e.code(), "skill: {e}");
        e.into()
    })
}

/// O que a interface edita. Os arquivos vêm da versão anterior ou de uma importação.
#[derive(Deserialize)]
pub struct Draft {
    name: String,
    description: String,
    instructions: String,
    quality: Vec<String>,
    dependencies: Dependencies,
}

impl Draft {
    fn apply(self, package: &mut Package) {
        package.manifest.name = self.name;
        package.manifest.description = self.description;
        package.manifest.quality = self.quality;
        package.manifest.dependencies = self.dependencies;
        package.instructions = self.instructions;
    }
}

/// `channel_id` nulo lista as globais.
#[tauri::command(async)]
pub fn list_skills(app: AppHandle, channel_id: Option<String>) -> CmdResult<Vec<Skill>> {
    logged(factory(&app)?.list(channel_id.as_deref()))
}

#[tauri::command(async)]
pub fn get_skill(app: AppHandle, id: String) -> CmdResult<SkillDetail> {
    logged(factory(&app)?.detail(&id))
}

#[tauri::command(async)]
pub fn view_skill_version(app: AppHandle, id: String, version: u32) -> CmdResult<VersionView> {
    logged(factory(&app)?.view(&id, version))
}

#[tauri::command(async)]
pub fn read_skill_file(
    app: AppHandle,
    id: String,
    version: u32,
    path: String,
) -> CmdResult<String> {
    logged(factory(&app)?.read_file(&id, version, &path))
}

#[tauri::command]
pub async fn create_skill(
    app: AppHandle,
    channel_id: Option<String>,
    draft: Draft,
) -> CmdResult<Saved> {
    let mut package = Package::default();
    draft.apply(&mut package);
    logged(
        factory(&app)?
            .create(channel_id.as_deref(), package, Author::User, "", false)
            .await,
    )
}

/// Parte dos arquivos de `base_version` e aplica os campos editados.
#[tauri::command]
pub async fn update_skill(
    app: AppHandle,
    id: String,
    base_version: u32,
    draft: Draft,
    notes: String,
) -> CmdResult<Saved> {
    let skills = factory(&app)?;
    let mut package = logged(skills.package(&id, base_version))?;
    draft.apply(&mut package);
    logged(
        skills
            .update(&id, package, Author::User, &notes, false)
            .await,
    )
}

/// Com `id`, a pasta vira uma nova versão daquela Skill.
#[tauri::command]
pub async fn import_skill(
    app: AppHandle,
    channel_id: Option<String>,
    id: Option<String>,
    dir: PathBuf,
) -> CmdResult<Saved> {
    let skills = factory(&app)?;
    let package = logged(Package::import(&dir))?;
    let notes = "Importada de uma pasta";
    logged(match id {
        Some(id) => {
            skills
                .update(&id, package, Author::User, notes, false)
                .await
        }
        None => {
            skills
                .create(channel_id.as_deref(), package, Author::User, notes, false)
                .await
        }
    })
}

/// `run_test` executa código da Skill. A interface só o envia depois que o
/// usuário escolhe "Executar teste".
#[tauri::command]
pub async fn validate_skill(
    app: AppHandle,
    id: String,
    version: u32,
    run_test: bool,
) -> CmdResult<Saved> {
    logged(factory(&app)?.validate(&id, version, run_test).await)
}

#[tauri::command(async)]
pub fn restore_skill(app: AppHandle, id: String, version: u32) -> CmdResult<()> {
    logged(factory(&app)?.restore(&id, version))
}

#[tauri::command(async)]
pub fn set_skill_enabled(app: AppHandle, id: String, enabled: bool) -> CmdResult<()> {
    logged(factory(&app)?.set_enabled(&id, enabled))
}

/// `channel_id` nulo copia para as globais.
#[tauri::command]
pub async fn copy_skill(
    app: AppHandle,
    id: String,
    channel_id: Option<String>,
) -> CmdResult<Saved> {
    logged(factory(&app)?.copy(&id, channel_id.as_deref(), false).await)
}

#[tauri::command(async)]
pub fn open_skill_folder(app: AppHandle, id: String) -> CmdResult<()> {
    let dir = logged(factory(&app)?.skill_dir(&id))?;
    open_folder(&app, dir)
}
