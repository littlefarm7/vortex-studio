//! Ferramentas nativas para o agente administrar o ciclo de vida dos conteúdos.
//! Toda ação destrutiva passa pela mesma autorização das demais ferramentas.

use crate::{context::cut, tools::parse, Agent};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fmt::Write;
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_storage::{Author, ChannelDeleteMode, DeleteOptions, VersionStatus};
use vortex_video_analysis as video;

#[derive(Deserialize)]
struct ChannelAction {
    action: String,
    name: Option<String>,
    description: Option<String>,
    niche: Option<String>,
    audience: Option<String>,
    language: Option<String>,
    visual_style: Option<String>,
    guidelines: Option<String>,
    mode: Option<ChannelDeleteMode>,
    trash_id: Option<i64>,
}

#[derive(Deserialize)]
struct VideoAction {
    action: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    numbers: Vec<u32>,
    title: Option<String>,
    format: Option<vortex_storage::Format>,
    options: Option<DeleteOptions>,
    trash_id: Option<i64>,
}

#[derive(Deserialize)]
struct TemplateAction {
    action: String,
    id: Option<i64>,
    title: Option<String>,
    content: Option<Value>,
    #[serde(default)]
    references: Vec<i64>,
    #[serde(default)]
    notes: String,
    to_channel: Option<String>,
    version: Option<u32>,
    #[serde(default)]
    archived: bool,
    trash_id: Option<i64>,
}

#[derive(Deserialize)]
struct SkillAction {
    action: String,
    id: Option<String>,
    slug: Option<String>,
    to_channel: Option<String>,
    blueprint_id: Option<i64>,
    trash_id: Option<i64>,
}

#[derive(Deserialize)]
struct AssetAction {
    action: String,
    path: Option<String>,
    kind: Option<String>,
    category: Option<String>,
}

#[derive(Deserialize)]
struct StorageAction {
    action: String,
    category: Option<String>,
}

#[derive(Deserialize)]
struct TrashAction {
    action: String,
    id: Option<i64>,
    #[serde(default)]
    ids: Vec<i64>,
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
    let text = |description: &str| json!({ "type": "string", "description": description });
    let actions = |list: &[&str]| json!({ "type": "string", "enum": list });
    vec![
        ToolSpec {
            name: "channel_manage",
            description: "Administra o canal atual: atualizar identidade, duplicar, arquivar, excluir (registro, conteúdo ou lixeira) e restaurar. Exclusões pedem autorização.",
            schema: object(json!({
                "action": actions(&["update", "duplicate", "archive", "delete", "restore"]),
                "name": text("Novo nome, se update."),
                "description": text("Nova descrição."),
                "niche": text("Novo nicho."),
                "audience": text("Novo público."),
                "language": text("Novo idioma."),
                "visual_style": text("Novo estilo visual."),
                "guidelines": text("Novas diretrizes editoriais."),
                "mode": actions(&["keep_only", "full", "trash"]),
                "trash_id": { "type": "integer", "description": "Item da lixeira, se restore." }
            }), &["action"]),
        },
        ToolSpec {
            name: "video_manage",
            description: "Cria, edita título/formato, duplica, exclui (em lote, com escolha das partes) ou restaura vídeos do canal. Para excluir por número, use numbers; por id, ids. Exclusão sempre pergunta antes.",
            schema: object(json!({
                "action": actions(&["create", "update", "duplicate", "delete", "restore"]),
                "ids": { "type": "array", "items": { "type": "string" } },
                "numbers": { "type": "array", "items": { "type": "integer" } },
                "title": text("Título para create/update."),
                "format": actions(&["16:9", "9:16"]),
                "options": object(json!({
                    "final_file": { "type": "boolean" }, "source": { "type": "boolean" },
                    "editable": { "type": "boolean" }, "scenes": { "type": "boolean" },
                    "narration": { "type": "boolean" }, "soundtrack": { "type": "boolean" },
                    "sfx": { "type": "boolean" }, "assets": { "type": "boolean" },
                    "thumbnail": { "type": "boolean" }, "script": { "type": "boolean" },
                    "description": { "type": "boolean" }, "metadata": { "type": "boolean" },
                    "cache": { "type": "boolean" }, "history": { "type": "boolean" }
                }), &[]),
                "trash_id": { "type": "integer" }
            }), &["action"]),
        },
        ToolSpec {
            name: "template_manage",
            description: "Administra moldes/Blueprints: create, update (título), duplicate, delete, archive, transfer, restore_version e regenerate (recria a Skill de produção). Exclusão e regeneração pedem autorização.",
            schema: object(json!({
                "action": actions(&["create", "update", "duplicate", "delete", "archive", "transfer", "restore_version", "regenerate"]),
                "id": { "type": "integer" },
                "title": text("Título do molde."),
                "content": { "type": "object", "description": "Conteúdo JSON do molde em create." },
                "references": { "type": "array", "items": { "type": "integer" } },
                "notes": text("Notas da versão."),
                "archived": { "type": "boolean" },
                "to_channel": text("Id do canal de destino em transfer."),
                "version": { "type": "integer" },
                "trash_id": { "type": "integer" }
            }), &["action"]),
        },
        ToolSpec {
            name: "skill_manage",
            description: "Ativa/desativa, exclui, restaura, copia ou reinstala uma Skill. A rea-video e a video-blueprint são protegidas contra exclusão; reset restaura os arquivos originais. regenerate recria a Skill de produção de um molde.",
            schema: object(json!({
                "action": actions(&["enable", "disable", "delete", "restore", "reset", "copy", "regenerate"]),
                "id": text("Id da Skill."),
                "slug": text("Identificador da Skill (para reset)."),
                "enabled": { "type": "boolean" },
                "to_channel": text("Canal de destino em copy; vazio copia como global."),
                "blueprint_id": { "type": "integer", "description": "Molde para regenerate." },
                "trash_id": { "type": "integer" },
                "notes": text("Observação da operação.")
            }), &["action"]),
        },
        ToolSpec {
            name: "asset_manage",
            description: "Exclui um arquivo gerenciado do canal ou limpa temporários/órfãos. Caminhos fora das pastas gerenciadas são recusados.",
            schema: object(json!({
                "action": actions(&["delete", "cleanup"]),
                "path": text("Caminho relativo ao canal, como Assets/Images/logo.png."),
                "kind": text("Tipo: asset, thumbnail, render ou cache."),
                "category": actions(&["temp", "cache", "orphans"])
            }), &["action"]),
        },
        ToolSpec {
            name: "storage_manage",
            description: "Inspeciona o espaço ocupado por canais, projetos, lixeira, órfãos e duplicatas. A limpeza aceita category temp, cache, orphans ou trash e pede autorização.",
            schema: object(json!({
                "action": actions(&["inspect", "cleanup"]),
                "category": actions(&["temp", "cache", "orphans", "trash"])
            }), &["action"]),
        },
        ToolSpec {
            name: "trash_manage",
            description: "Lista a lixeira, restaura itens, remove definitivamente um ou mais itens, esvazia a lixeira ou remove os expirados. Ações destrutivas pedem autorização.",
            schema: object(json!({
                "action": actions(&["list", "restore", "purge", "empty", "purge_expired"]),
                "id": { "type": "integer" },
                "ids": { "type": "array", "items": { "type": "integer" } }
            }), &["action"]),
        },
    ]
}

impl Agent {
    pub(crate) async fn run_management_tool(
        &self,
        channel_id: &str,
        call: &ToolCall,
        _limit: usize,
    ) -> Option<Result<String, String>> {
        Some(match call.name.as_str() {
            "channel_manage" => match parse(call) {
                Ok(a) => self.manage_channel(channel_id, a).await,
                Err(e) => Err(e),
            },
            "video_manage" => match parse(call) {
                Ok(a) => self.manage_video(channel_id, a).await,
                Err(e) => Err(e),
            },
            "template_manage" => match parse(call) {
                Ok(a) => self.manage_template(channel_id, a).await,
                Err(e) => Err(e),
            },
            "skill_manage" => match parse(call) {
                Ok(a) => self.manage_skill(channel_id, a).await,
                Err(e) => Err(e),
            },
            "asset_manage" => match parse(call) {
                Ok(a) => self.manage_asset(channel_id, a).await,
                Err(e) => Err(e),
            },
            "storage_manage" => match parse(call) {
                Ok(a) => self.manage_storage(channel_id, a).await,
                Err(e) => Err(e),
            },
            "trash_manage" => match parse(call) {
                Ok(a) => self.manage_trash(channel_id, a).await,
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    async fn require_permission(
        &self,
        channel_id: &str,
        title: &str,
        detail: &str,
    ) -> Result<(), String> {
        if !self
            .authorize(channel_id, title.into(), cut(detail, 4_000))
            .await
        {
            self.record(channel_id, "denied", &format!("{title} negada"));
            return Err(crate::tools::DENIED.into());
        }
        Ok(())
    }

    async fn manage_channel(
        &self,
        channel_id: &str,
        action: ChannelAction,
    ) -> Result<String, String> {
        match action.action.as_str() {
            "update" => {
                let mut identity = self
                    .store()
                    .get_channel(channel_id)
                    .map_err(|e| e.to_string())?
                    .identity;
                if let Some(v) = action.name {
                    identity.name = v;
                }
                if let Some(v) = action.description {
                    identity.description = v;
                }
                if let Some(v) = action.niche {
                    identity.niche = v;
                }
                if let Some(v) = action.audience {
                    identity.audience = v;
                }
                if let Some(v) = action.language {
                    identity.language = v;
                }
                if let Some(v) = action.visual_style {
                    identity.visual_style = v;
                }
                if let Some(v) = action.guidelines {
                    identity.guidelines = v;
                }
                self.require_permission(
                    channel_id,
                    "Atualizar o canal",
                    &format!("Novo nome: {}", identity.name),
                )
                .await?;
                self.store()
                    .update_channel(channel_id, &identity)
                    .map_err(|e| e.to_string())?;
                Ok("Canal atualizado.".into())
            }
            "duplicate" => {
                let channel = self
                    .store()
                    .get_channel(channel_id)
                    .map_err(|e| e.to_string())?;
                let parent = channel.dir_path.parent().map(|p| p.to_path_buf());
                let copy = self
                    .store()
                    .duplicate_channel(
                        channel_id,
                        parent.as_deref().unwrap_or(std::path::Path::new("")),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Canal duplicado: {} ({}).",
                    copy.identity.name, copy.id
                ))
            }
            "archive" => {
                self.store()
                    .set_archived(channel_id, true)
                    .map_err(|e| e.to_string())?;
                Ok("Canal arquivado. Os arquivos continuam guardados.".into())
            }
            "delete" => {
                let channel = self
                    .store()
                    .get_channel(channel_id)
                    .map_err(|e| e.to_string())?;
                let mode = action.mode.unwrap_or(ChannelDeleteMode::Trash);
                let detail = format!("{} — modalidade {mode:?}. Reveja o resumo de conteúdos associados antes de confirmar.", channel.identity.name);
                self.require_permission(channel_id, "Excluir o canal atual", &detail)
                    .await?;
                let trashed = self
                    .store()
                    .delete_channel(channel_id, mode)
                    .map_err(|e| e.to_string())?;
                Ok(match trashed {
                    Some(id) => {
                        format!("Canal removido. Para recuperar, restaure o item {id} da lixeira.")
                    }
                    None => "Canal arquivado.".into(),
                })
            }
            "restore" => {
                let id = action.trash_id.ok_or("Informe trash_id para restaurar.")?;
                self.require_permission(
                    channel_id,
                    "Restaurar item da lixeira",
                    &format!("Item {id}"),
                )
                .await?;
                let restored = self.store().restore_trash(id).map_err(|e| e.to_string())?;
                Ok(format!(
                    "{} restaurado: {}.",
                    restored.item.kind, restored.item.label
                ))
            }
            _ => Err("Ação de canal desconhecida.".into()),
        }
    }

    fn resolve_projects(
        &self,
        channel_id: &str,
        ids: &[String],
        numbers: &[u32],
    ) -> Result<Vec<String>, String> {
        let projects = self.store().list_projects().map_err(|e| e.to_string())?;
        let mut result: Vec<String> = ids
            .iter()
            .filter(|id| {
                projects
                    .iter()
                    .any(|p| &p.id == *id && p.channel_id == channel_id)
            })
            .cloned()
            .collect();
        for number in numbers {
            let found = projects
                .iter()
                .find(|p| p.channel_id == channel_id && p.number == *number)
                .ok_or_else(|| format!("O vídeo {number} não existe neste canal."))?;
            if !result.contains(&found.id) {
                result.push(found.id.clone());
            }
        }
        Ok(result)
    }

    async fn manage_video(&self, channel_id: &str, action: VideoAction) -> Result<String, String> {
        match action.action.as_str() {
            "create" => {
                let title = action.title.unwrap_or_default();
                let format = action.format.unwrap_or(vortex_storage::Format::Landscape);
                let created = self
                    .store()
                    .create_project(channel_id, &title, format)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Vídeo {:03} criado: {}.",
                    created.number, created.title
                ))
            }
            "update" => {
                let ids = self.resolve_projects(channel_id, &action.ids, &action.numbers)?;
                let id = ids.first().ok_or("Informe o vídeo para editar.")?;
                let old = self
                    .store()
                    .get_project(channel_id, id)
                    .map_err(|e| e.to_string())?;
                let title = action.title.unwrap_or(old.title);
                let format = action.format.unwrap_or(old.format);
                self.require_permission(
                    channel_id,
                    "Editar vídeo",
                    &format!("{title} ({})", format.as_str()),
                )
                .await?;
                self.store()
                    .update_project(channel_id, id, &title, format)
                    .map_err(|e| e.to_string())?;
                Ok("Vídeo atualizado.".into())
            }
            "duplicate" => {
                let ids = self.resolve_projects(channel_id, &action.ids, &action.numbers)?;
                let id = ids.first().ok_or("Informe o vídeo para duplicar.")?;
                let copy = self
                    .store()
                    .duplicate_project(channel_id, id)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Vídeo duplicado: {:03} {}.",
                    copy.number, copy.title
                ))
            }
            "delete" => {
                let ids = self.resolve_projects(channel_id, &action.ids, &action.numbers)?;
                if ids.is_empty() {
                    return Err("Nenhum vídeo selecionado para excluir.".into());
                }
                let options = action.options.unwrap_or_default();
                let detail = format!(
                    "{} vídeo(s) serão enviados à lixeira, com as partes escolhidas: {options:?}.",
                    ids.len()
                );
                self.require_permission(channel_id, "Excluir vídeos do canal", &detail)
                    .await?;
                let trashed = self
                    .store()
                    .delete_projects(&ids, &options)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "{} vídeo(s) removido(s). Itens da lixeira: {:?}.",
                    ids.len(),
                    trashed
                ))
            }
            "restore" => {
                let id = action.trash_id.ok_or("Informe trash_id para restaurar.")?;
                let restored = self.store().restore_trash(id).map_err(|e| e.to_string())?;
                Ok(format!(
                    "{} restaurado: {}.",
                    restored.item.kind, restored.item.label
                ))
            }
            _ => Err("Ação de vídeo desconhecida.".into()),
        }
    }

    async fn manage_template(
        &self,
        channel_id: &str,
        action: TemplateAction,
    ) -> Result<String, String> {
        match action.action.as_str() {
            "create" => {
                let title = action.title.ok_or("Informe o título do molde.")?;
                let content = action
                    .content
                    .unwrap_or_else(|| json!({"title": title, "notes": action.notes}));
                self.require_permission(channel_id, "Criar molde", &title)
                    .await?;
                let saved = self
                    .store()
                    .save_blueprint(
                        channel_id,
                        None,
                        &title,
                        &content,
                        Author::Agent,
                        &action.notes,
                    )
                    .map_err(|e| e.to_string())?;
                video::create_skill(
                    &self.store,
                    &self.skills,
                    channel_id,
                    saved.id,
                    Author::Agent,
                )
                .await
                .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Molde {} criado com {} referência(s).",
                    saved.title,
                    action.references.len()
                ))
            }
            "update" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let title = action.title.ok_or("Informe o novo título.")?;
                self.require_permission(channel_id, "Renomear molde", &title)
                    .await?;
                self.store()
                    .update_blueprint_title(channel_id, id, &title)
                    .map_err(|e| e.to_string())?;
                Ok("Molde atualizado.".into())
            }
            "duplicate" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let copy = self
                    .store()
                    .duplicate_blueprint(channel_id, id, action.title.as_deref())
                    .map_err(|e| e.to_string())?;
                Ok(format!("Molde duplicado: {}.", copy.title))
            }
            "archive" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                self.store()
                    .archive_blueprint(channel_id, id, action.archived)
                    .map_err(|e| e.to_string())?;
                Ok("Molde arquivado.".into())
            }
            "transfer" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let to = action.to_channel.ok_or("Informe o canal de destino.")?;
                let deps = self
                    .store()
                    .blueprint_dependencies(channel_id, id)
                    .map_err(|e| e.to_string())?;
                self.require_permission(
                    channel_id,
                    "Transferir molde",
                    &format!("Dependências: {}", deps.join("; ")),
                )
                .await?;
                self.store()
                    .transfer_blueprint(channel_id, id, &to)
                    .map_err(|e| e.to_string())?;
                Ok("Molde transferido.".into())
            }
            "restore_version" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let number = action.version.ok_or("Informe a versão.")?;
                self.require_permission(
                    channel_id,
                    "Restaurar versão do molde",
                    &format!("Versão {number}"),
                )
                .await?;
                self.store()
                    .restore_blueprint_version(channel_id, id, number)
                    .map_err(|e| e.to_string())?;
                Ok(format!("Versão {number} restaurada como uma nova versão."))
            }
            "regenerate" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let doc = video::load(&self.store(), channel_id, id).map_err(|e| e.to_string())?;
                self.require_permission(channel_id, "Regenerar a Skill do molde", &doc.markdown())
                    .await?;
                let saved =
                    video::create_skill(&self.store, &self.skills, channel_id, id, Author::Agent)
                        .await
                        .map_err(|e| e.to_string())?;
                Ok(match saved.status {
                    VersionStatus::Valid => format!(
                        "Skill de produção regenerada, versão {} em uso.",
                        saved.version
                    ),
                    _ => format!(
                        "Skill gerada (versão {}), mas aguarda validação.",
                        saved.version
                    ),
                })
            }
            "delete" => {
                let id = action.id.ok_or("Informe id do molde.")?;
                let deps = self
                    .store()
                    .blueprint_dependencies(channel_id, id)
                    .map_err(|e| e.to_string())?;
                self.require_permission(
                    channel_id,
                    "Excluir molde",
                    &format!("Dependências: {}", deps.join("; ")),
                )
                .await?;
                let trash = self
                    .store()
                    .delete_blueprint(channel_id, id)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Molde movido para a lixeira ({trash}). A Skill de produção não foi apagada."
                ))
            }
            "restore" => {
                let id = action.trash_id.ok_or("Informe trash_id.")?;
                self.store().restore_trash(id).map_err(|e| e.to_string())?;
                Ok("Molde restaurado.".into())
            }
            _ => Err("Ação de molde desconhecida.".into()),
        }
    }

    async fn manage_skill(&self, channel_id: &str, action: SkillAction) -> Result<String, String> {
        let find = |agent: &Agent| -> Result<vortex_storage::Skill, String> {
            if let Some(id) = &action.id {
                return agent.store().get_skill(id).map_err(|e| e.to_string());
            }
            if let Some(slug) = &action.slug {
                return agent
                    .store()
                    .find_skill(None, slug)
                    .map_err(|e| e.to_string())?
                    .or_else(|| {
                        agent
                            .store()
                            .find_skill(Some(channel_id), slug)
                            .ok()
                            .flatten()
                    })
                    .ok_or_else(|| format!("Skill {slug} não encontrada."));
            }
            Err("Informe id ou slug da Skill.".into())
        };
        match action.action.as_str() {
            "enable" | "disable" => {
                let skill = find(self)?;
                let enabled = action.action == "enable";
                if skill.channel_id.is_none()
                    && matches!(skill.slug.as_str(), "rea-video" | "video-blueprint")
                    && !enabled
                {
                    return Err("A rea-video é essencial e não pode ser desativada.".into());
                }
                self.require_permission(
                    channel_id,
                    if enabled {
                        "Ativar Skill"
                    } else {
                        "Desativar Skill"
                    },
                    &skill.name,
                )
                .await?;
                self.skills
                    .set_enabled(&skill.id, enabled)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Skill {} {}.",
                    skill.name,
                    if enabled { "ativada" } else { "desativada" }
                ))
            }
            "delete" => {
                let skill = find(self)?;
                let dir = self.skills.skill_dir(&skill.id).ok();
                self.require_permission(channel_id, "Excluir Skill", &skill.name)
                    .await?;
                let id = self
                    .store()
                    .trash_skill(&skill.id, dir)
                    .map_err(|e| e.to_string())?;
                Ok(format!("Skill movida para a lixeira ({id})."))
            }
            "restore" => {
                let id = action.trash_id.ok_or("Informe trash_id.")?;
                self.require_permission(channel_id, "Restaurar Skill", &format!("Item {id}"))
                    .await?;
                self.store().restore_trash(id).map_err(|e| e.to_string())?;
                Ok("Skill restaurada.".into())
            }
            "reset" => {
                let slug = action
                    .slug
                    .ok_or("Informe o identificador da Skill para restaurar.")?;
                self.require_permission(channel_id, "Restaurar Skill original", &slug)
                    .await?;
                let saved = self
                    .skills
                    .reinstall_builtin(&slug)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Skill original restaurada, versão {}.",
                    saved.version
                ))
            }
            "copy" => {
                let skill = find(self)?;
                let target = action.to_channel.as_deref();
                if let Some(channel) = target {
                    self.store()
                        .get_channel(channel)
                        .map_err(|e| e.to_string())?;
                }
                let saved = self
                    .skills
                    .copy(&skill.id, target, false)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(format!("Skill copiada, versão {}.", saved.version))
            }
            "regenerate" => {
                let id = action.blueprint_id.ok_or("Informe blueprint_id.")?;
                let doc = video::load(&self.store(), channel_id, id).map_err(|e| e.to_string())?;
                self.require_permission(channel_id, "Regenerar Skill do molde", &doc.markdown())
                    .await?;
                let saved =
                    video::create_skill(&self.store, &self.skills, channel_id, id, Author::Agent)
                        .await
                        .map_err(|e| e.to_string())?;
                Ok(format!("Skill regenerada, versão {}.", saved.version))
            }
            _ => Err("Ação de Skill desconhecida.".into()),
        }
    }

    async fn manage_asset(&self, channel_id: &str, action: AssetAction) -> Result<String, String> {
        match action.action.as_str() {
            "delete" => {
                let path = action.path.ok_or("Informe o caminho relativo.")?;
                self.require_permission(channel_id, "Excluir arquivo gerenciado", &path)
                    .await?;
                let id = self
                    .store()
                    .trash_file(channel_id, &path, action.kind.as_deref().unwrap_or("asset"))
                    .map_err(|e| e.to_string())?;
                Ok(format!("Arquivo movido para a lixeira ({id})."))
            }
            "cleanup" => {
                let category = action.category.unwrap_or_else(|| "temp".into());
                self.require_permission(channel_id, "Limpar arquivos do canal", &category)
                    .await?;
                let (count, bytes) = self
                    .store()
                    .cleanup_storage(&category)
                    .map_err(|e| e.to_string())?;
                Ok(format!("{count} item(ns) removido(s), {bytes} bytes."))
            }
            _ => Err("Ação de asset desconhecida.".into()),
        }
    }

    async fn manage_storage(
        &self,
        channel_id: &str,
        action: StorageAction,
    ) -> Result<String, String> {
        match action.action.as_str() {
            "inspect" => {
                let report = self
                    .store()
                    .storage_breakdown()
                    .map_err(|e| e.to_string())?;
                let mut out = format!(
                    "Armazenamento: {:.1} MB no total. Lixeira: {:.1} MB.\n",
                    report.total as f64 / 1_048_576.0,
                    report.trash as f64 / 1_048_576.0
                );
                for item in report.items.iter().take(25) {
                    let _ = writeln!(
                        out,
                        "- {} [{}]: {} bytes{}",
                        item.label,
                        item.category,
                        item.bytes,
                        if item.orphan {
                            " (órfão)"
                        } else if item.duplicate.is_some() {
                            " (duplicata)"
                        } else {
                            ""
                        }
                    );
                }
                Ok(out)
            }
            "cleanup" => {
                let category = action.category.unwrap_or_else(|| "temp".into());
                self.require_permission(channel_id, "Limpar armazenamento", &category)
                    .await?;
                let (count, bytes) = self
                    .store()
                    .cleanup_storage(&category)
                    .map_err(|e| e.to_string())?;
                Ok(format!(
                    "Limpeza ({category}): {count} item(ns), {bytes} bytes liberados."
                ))
            }
            _ => Err("Ação de armazenamento desconhecida.".into()),
        }
    }

    async fn manage_trash(&self, channel_id: &str, action: TrashAction) -> Result<String, String> {
        match action.action.as_str() {
            "list" => {
                let items = self.store().list_trash().map_err(|e| e.to_string())?;
                if items.is_empty() {
                    return Ok("A lixeira está vazia.".into());
                }
                let mut out = String::new();
                for item in items {
                    let _ = writeln!(
                        out,
                        "- #{} [{}] {} ({} bytes, excluído em {})",
                        item.id, item.kind, item.label, item.size, item.deleted_at
                    );
                }
                Ok(out)
            }
            "restore" => {
                let id = action.id.ok_or("Informe id.")?;
                self.require_permission(channel_id, "Restaurar da lixeira", &format!("Item {id}"))
                    .await?;
                let restored = self.store().restore_trash(id).map_err(|e| e.to_string())?;
                Ok(format!("{} restaurado.", restored.item.label))
            }
            "purge" => {
                let mut ids = action.ids;
                if let Some(id) = action.id {
                    ids.push(id);
                }
                if ids.is_empty() {
                    return Err("Informe id ou ids.".into());
                }
                self.require_permission(
                    channel_id,
                    "Excluir definitivamente",
                    &format!("Itens {ids:?}"),
                )
                .await?;
                for id in &ids {
                    self.store().purge_trash(*id).map_err(|e| e.to_string())?;
                }
                Ok(format!(
                    "{} item(ns) removido(s) definitivamente.",
                    ids.len()
                ))
            }
            "empty" => {
                self.require_permission(
                    channel_id,
                    "Esvaziar a lixeira",
                    "Todos os itens serão apagados definitivamente.",
                )
                .await?;
                let count = self.store().empty_trash().map_err(|e| e.to_string())?;
                Ok(format!("Lixeira esvaziada: {count} item(ns)."))
            }
            "purge_expired" => {
                self.require_permission(
                    channel_id,
                    "Remover itens expirados da lixeira",
                    "Conforme a retenção configurada.",
                )
                .await?;
                let count = self
                    .store()
                    .purge_expired_trash()
                    .map_err(|e| e.to_string())?;
                Ok(format!("{count} item(ns) expirado(s) removido(s)."))
            }
            _ => Err("Ação da lixeira desconhecida.".into()),
        }
    }
}
