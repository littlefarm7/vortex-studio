//! Ferramentas oferecidas ao modelo e a política de autorização de cada uma.
//!
//! Sem autorização: ler, criar arquivo novo, criar vídeo e memória, sempre
//! dentro do canal. Com autorização: substituir arquivo, executar programa ou
//! script e salvar Skill.

use crate::{context::cut, Agent};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, path::PathBuf, time::Duration};
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_native_tools::{first_working, run, CommandSpec, Workspace};
use vortex_skill_factory::{interpreter, Dependencies, Level, Package};
use vortex_storage::{Author, Format, VersionStatus};

const DEFAULT_TIMEOUT: u64 = 120;
const MAX_TIMEOUT: u64 = 1800;

#[derive(Deserialize)]
struct ListFiles {
    #[serde(default)]
    path: String,
}

#[derive(Deserialize)]
struct ReadFile {
    path: String,
}

#[derive(Deserialize)]
struct WriteFile {
    path: String,
    content: String,
}

#[derive(Deserialize)]
struct RunCommand {
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    folder: String,
    timeout_seconds: Option<u64>,
}

#[derive(Deserialize)]
struct CreateVideo {
    title: String,
    format: Format,
}

#[derive(Deserialize)]
struct SaveMemory {
    content: String,
}

#[derive(Deserialize)]
struct DeleteMemory {
    id: i64,
}

#[derive(Deserialize)]
struct LoadSkill {
    skill: String,
}

#[derive(Deserialize)]
struct ReadSkillFile {
    skill: String,
    path: String,
}

#[derive(Deserialize)]
struct RunSkillScript {
    skill: String,
    script: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    folder: String,
    timeout_seconds: Option<u64>,
}

#[derive(Deserialize)]
struct SkillFile {
    path: String,
    content: String,
}

/// Campos ausentes mantêm o valor da versão atual.
#[derive(Deserialize)]
struct SaveSkill {
    skill: String,
    name: Option<String>,
    description: Option<String>,
    instructions: Option<String>,
    quality: Option<Vec<String>>,
    dependencies: Option<Dependencies>,
    test: Option<String>,
    #[serde(default)]
    files: Vec<SkillFile>,
    #[serde(default)]
    remove_files: Vec<String>,
    #[serde(default)]
    notes: String,
}

/// Um programa já verificado, à espera da autorização.
struct Execution {
    title: String,
    program: String,
    args: Vec<String>,
    folder: String,
    timeout_seconds: Option<u64>,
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
    let text = |description: &str| json!({ "type": "string", "description": description });
    let list = |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });
    let mut specs = vec![
        ToolSpec {
            name: "list_files",
            description: "Lista o conteúdo de uma pasta do canal.",
            schema: object(
                json!({ "path": text("Pasta relativa ao canal. Vazio lista a raiz.") }),
                &[],
            ),
        },
        ToolSpec {
            name: "read_file",
            description: "Lê um arquivo de texto do canal.",
            schema: object(json!({ "path": text("Arquivo relativo ao canal.") }), &["path"]),
        },
        ToolSpec {
            name: "write_file",
            description: "Grava um arquivo de texto completo no canal e cria as pastas necessárias. \
Se o arquivo já existir, o usuário precisa autorizar a troca e a versão anterior é guardada.",
            schema: object(
                json!({
                    "path": text("Arquivo relativo ao canal, como Scripts/abertura.md."),
                    "content": text("Conteúdo completo do arquivo.")
                }),
                &["path", "content"],
            ),
        },
        ToolSpec {
            name: "run_command",
            description: "Executa um programa instalado no computador, como ffmpeg, python ou node, \
e devolve a saída. O usuário precisa autorizar cada execução. Não usa shell: redirecionamento e pipe não funcionam.",
            schema: object(
                json!({
                    "program": text("Nome do programa, sem argumentos."),
                    "args": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Argumentos, um por item."
                    },
                    "folder": text("Pasta relativa ao canal onde executar. Vazio usa a raiz."),
                    "timeout_seconds": {
                        "type": "integer",
                        "description": "Tempo máximo. Padrão 120, limite 1800."
                    }
                }),
                &["program", "args"],
            ),
        },
        ToolSpec {
            name: "create_video",
            description: "Cria um novo vídeo no canal, com sua pasta de projeto. Não gera nem renderiza o vídeo.",
            schema: object(
                json!({
                    "title": text("Título do vídeo."),
                    "format": { "type": "string", "enum": ["16:9", "9:16"] }
                }),
                &["title", "format"],
            ),
        },
        ToolSpec {
            name: "save_memory",
            description: "Guarda uma preferência ou decisão duradoura do canal para as próximas conversas.",
            schema: object(
                json!({ "content": text("Uma frase completa, com até 500 caracteres.") }),
                &["content"],
            ),
        },
        ToolSpec {
            name: "delete_memory",
            description: "Exclui uma memória do canal que não vale mais.",
            schema: object(
                json!({ "id": { "type": "integer", "description": "Número entre colchetes na lista de memórias." } }),
                &["id"],
            ),
        },
        ToolSpec {
            name: "load_skill",
            description: "Carrega as instruções, os critérios de qualidade e a lista de arquivos de uma Skill.",
            schema: object(json!({ "skill": text("Identificador da Skill.") }), &["skill"]),
        },
        ToolSpec {
            name: "read_skill_file",
            description: "Lê um arquivo de texto de uma Skill.",
            schema: object(
                json!({
                    "skill": text("Identificador da Skill."),
                    "path": text("Arquivo, como listado por load_skill.")
                }),
                &["skill", "path"],
            ),
        },
        ToolSpec {
            name: "run_skill_script",
            description: "Executa um script da pasta scripts/ de uma Skill. O usuário precisa autorizar cada execução.",
            schema: object(
                json!({
                    "skill": text("Identificador da Skill."),
                    "script": text("Script, como scripts/gerar.py."),
                    "args": list("Argumentos, um por item."),
                    "folder": text("Pasta relativa ao canal onde executar. Vazio usa a raiz."),
                    "timeout_seconds": {
                        "type": "integer",
                        "description": "Tempo máximo. Padrão 120, limite 1800."
                    }
                }),
                &["skill", "script"],
            ),
        },
        ToolSpec {
            name: "save_skill",
            description: "Cria uma Skill neste canal ou uma nova versão dela. O usuário precisa autorizar. \
A Skill é validada e testada, e só entra em uso se passar. Ao atualizar, envie só o que muda.",
            schema: object(
                json!({
                    "skill": text("Identificador: letras minúsculas e hífens."),
                    "name": text("Nome para exibição."),
                    "description": text("O que faz e quando usar, em até 1024 caracteres."),
                    "instructions": text("Passo a passo completo, em texto."),
                    "quality": list("Critérios para conferir o resultado."),
                    "dependencies": {
                        "type": "object",
                        "properties": {
                            "programs": list("Programas, como ffmpeg."),
                            "python": list("Pacotes Python."),
                            "npm": list("Pacotes npm.")
                        }
                    },
                    "files": {
                        "type": "array",
                        "items": object(
                            json!({ "path": text("Como scripts/gerar.py."), "content": text("Conteúdo completo.") }),
                            &["path", "content"]
                        ),
                        "description": "Arquivos novos ou substituídos."
                    },
                    "remove_files": list("Arquivos a retirar."),
                    "test": text("Script .py ou .mjs em files que confere a Skill e termina com código 0. Obrigatório se houver scripts. Roda na raiz da Skill."),
                    "notes": text("O que mudou nesta versão.")
                }),
                &["skill"],
            ),
        },
    ];
    specs.extend(crate::management::specs());
    specs.extend(crate::editorial::specs());
    specs.extend(crate::video::specs());
    specs.extend(crate::production::specs());
    specs
}

/// Descrição curta para a interface. Os dados vêm do modelo e podem faltar.
pub(crate) fn summary(call: &ToolCall) -> String {
    let get = |key: &str| {
        let value = call.input.get(key).and_then(|v| v.as_str()).unwrap_or("");
        cut(value, 120)
    };
    match call.name.as_str() {
        "list_files" if get("path").is_empty() => "Listar a pasta do canal".into(),
        "list_files" => format!("Listar {}", get("path")),
        "read_file" => format!("Ler {}", get("path")),
        "write_file" => format!("Gravar {}", get("path")),
        "run_command" => format!("Executar {}", get("program")),
        "create_video" => format!("Criar vídeo: {}", get("title")),
        "save_memory" => "Guardar na memória do canal".into(),
        "delete_memory" => "Excluir da memória do canal".into(),
        "load_skill" => format!("Carregar Skill {}", get("skill")),
        "read_skill_file" => format!("Ler {} da Skill {}", get("path"), get("skill")),
        "run_skill_script" => format!("Executar {} da Skill {}", get("script"), get("skill")),
        "save_skill" => format!("Salvar Skill {}", get("skill")),
        "channel_manage" => format!("Canal: {}", get("action")),
        "video_manage" => format!("Vídeos: {}", get("action")),
        "template_manage" => format!("Moldes: {}", get("action")),
        "skill_manage" => format!("Skills: {}", get("action")),
        "asset_manage" => format!("Arquivos: {}", get("action")),
        "storage_manage" => format!("Armazenamento: {}", get("action")),
        "trash_manage" => format!("Lixeira: {}", get("action")),
        _ if crate::editorial::summary(call).is_some() => {
            crate::editorial::summary(call).unwrap_or_default()
        }
        _ if crate::video::summary(call).is_some() => {
            crate::video::summary(call).unwrap_or_default()
        }
        _ if crate::production::summary(call).is_some() => {
            crate::production::summary(call).unwrap_or_default()
        }
        other => format!("Ferramenta desconhecida: {}", cut(other, 60)),
    }
}

pub(crate) fn parse<T: DeserializeOwned>(call: &ToolCall) -> Result<T, String> {
    serde_json::from_value(call.input.clone())
        .map_err(|e| format!("Argumentos inválidos para {}: {e}", call.name))
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) const DENIED: &str = "O usuário não autorizou esta operação. Nada foi alterado.";

impl Agent {
    /// O erro também volta ao modelo, que pode corrigir o pedido.
    pub(crate) async fn run_tool(
        &self,
        channel_id: &str,
        call: &ToolCall,
        limit: usize,
    ) -> Result<String, String> {
        match call.name.as_str() {
            "list_files" => {
                let args: ListFiles = parse(call)?;
                let (entries, more) = self
                    .workspace(channel_id)?
                    .list(&args.path, 200)
                    .map_err(text)?;
                if entries.is_empty() {
                    return Ok("Pasta vazia.".into());
                }
                let mut out = String::new();
                for e in entries {
                    let _ = if e.is_dir {
                        writeln!(out, "{}/", e.path)
                    } else {
                        writeln!(out, "{} ({} bytes)", e.path, e.size)
                    };
                }
                if more {
                    out.push_str("[Há mais itens nesta pasta.]\n");
                }
                Ok(cut(&out, limit))
            }
            "read_file" => {
                let args: ReadFile = parse(call)?;
                let (content, was_cut) = self
                    .workspace(channel_id)?
                    .read_text(&args.path, limit)
                    .map_err(text)?;
                Ok(match (content.is_empty(), was_cut) {
                    (true, _) => "Arquivo vazio.".into(),
                    (_, true) => format!("{content}\n[Arquivo cortado: só o começo foi lido.]"),
                    _ => content,
                })
            }
            "write_file" => self.write_file(channel_id, parse(call)?).await,
            "run_command" => {
                let args: RunCommand = parse(call)?;
                if args.program.trim().is_empty() {
                    return Err("Informe o programa.".into());
                }
                let execution = Execution {
                    title: format!("Executar {}", args.program),
                    program: args.program,
                    args: args.args,
                    folder: args.folder,
                    timeout_seconds: args.timeout_seconds,
                };
                self.run_program(channel_id, execution, limit).await
            }
            "load_skill" => self.load_skill(channel_id, parse(call)?, limit),
            "read_skill_file" => {
                let args: ReadSkillFile = parse(call)?;
                let skill = self.skills.load(channel_id, &args.skill).map_err(text)?;
                Ok(cut(&skill.read_file(&args.path).map_err(text)?, limit))
            }
            "run_skill_script" => self.run_skill_script(channel_id, parse(call)?, limit).await,
            "save_skill" => self.save_skill(channel_id, parse(call)?).await,
            "create_video" => {
                let args: CreateVideo = parse(call)?;
                let video = self
                    .store()
                    .create_project(channel_id, &args.title, args.format)
                    .map_err(text)?;
                Ok(format!(
                    "Vídeo {:03} criado em Projects/{}.",
                    video.number, video.dir_name
                ))
            }
            "save_memory" => {
                let args: SaveMemory = parse(call)?;
                let memory = self
                    .store()
                    .add_memory(channel_id, &args.content)
                    .map_err(text)?;
                Ok(format!("Memória {} guardada.", memory.id))
            }
            "delete_memory" => {
                let args: DeleteMemory = parse(call)?;
                self.store()
                    .delete_memory(channel_id, args.id)
                    .map_err(text)?;
                Ok("Memória excluída.".into())
            }
            other => match self.run_management_tool(channel_id, call, limit).await {
                Some(result) => result,
                None => match self.run_editorial_tool(channel_id, call, limit).await {
                    Some(result) => result,
                    None => match self.run_video_tool(channel_id, call, limit).await {
                        Some(result) => result,
                        None => match self.run_production_tool(channel_id, call, limit).await {
                            Some(result) => result,
                            None => Err(format!("A ferramenta {other} não existe.")),
                        },
                    },
                },
            },
        }
    }

    async fn write_file(&self, channel_id: &str, args: WriteFile) -> Result<String, String> {
        // Aqui a pasta também precisa aceitar gravação.
        self.store().require_available(channel_id).map_err(text)?;
        let ws = self.workspace(channel_id)?;
        ws.check_writable(&args.path).map_err(text)?;
        if !ws.exists(&args.path).map_err(text)? {
            ws.create(&args.path, &args.content).map_err(text)?;
            self.record(
                channel_id,
                "file_created",
                &format!("Agente criou {}", args.path),
            );
            return Ok(format!("{} criado.", args.path));
        }
        let allowed = self
            .authorize(
                channel_id,
                format!("Substituir {}", args.path),
                format!(
                    "Novo conteúdo:\n{}\n\nA versão atual será guardada em History/versions.",
                    cut(&args.content, 3_000)
                ),
            )
            .await;
        if !allowed {
            self.record(
                channel_id,
                "denied",
                &format!("Troca de {} negada", args.path),
            );
            return Err(DENIED.into());
        }
        let written = ws.replace(&args.path, &args.content).map_err(text)?;
        self.record(
            channel_id,
            "file_replaced",
            &format!("Agente substituiu {}", args.path),
        );
        Ok(format!(
            "{} substituído. Versão anterior em {}.",
            args.path,
            written.previous.unwrap_or_default()
        ))
    }

    fn load_skill(
        &self,
        channel_id: &str,
        args: LoadSkill,
        limit: usize,
    ) -> Result<String, String> {
        let skill = self.skills.load(channel_id, &args.skill).map_err(text)?;
        let m = &skill.package.manifest;
        let mut out = format!("{} (versão {})\n\n", m.name, skill.version);
        // As instruções vêm primeiro e inteiras sempre que couberem.
        out.push_str(&cut(&skill.package.instructions, limit));
        if !m.quality.is_empty() {
            out.push_str("\n\nCritérios de qualidade:\n");
            for q in &m.quality {
                let _ = writeln!(out, "- {q}");
            }
        }
        let d = &m.dependencies;
        for (label, items) in [
            ("Programas", &d.programs),
            ("Pacotes Python", &d.python),
            ("Pacotes npm", &d.npm),
        ] {
            if !items.is_empty() {
                let _ = writeln!(out, "\n{label} necessários: {}", items.join(", "));
            }
        }
        if !skill.package.files.is_empty() {
            out.push_str("\nArquivos:\n");
            for path in skill.package.files.keys() {
                let _ = writeln!(out, "- {path}");
            }
        }
        Ok(out)
    }

    async fn run_skill_script(
        &self,
        channel_id: &str,
        args: RunSkillScript,
        limit: usize,
    ) -> Result<String, String> {
        let skill = self.skills.load(channel_id, &args.skill).map_err(text)?;
        let scripts = skill.package.scripts();
        if !scripts.contains(&args.script.as_str()) {
            return Err(format!(
                "\"{}\" não é um script executável desta Skill. Disponíveis: {}.",
                args.script,
                if scripts.is_empty() {
                    "nenhum".into()
                } else {
                    scripts.join(", ")
                }
            ));
        }
        let program = interpreter(&args.script)
            .and_then(first_working)
            .ok_or("O interpretador deste script não está instalado.")?;
        let mut full = vec![skill.dir.join(&args.script).display().to_string()];
        full.extend(args.args);
        let execution = Execution {
            title: format!("Executar {} da Skill {}", args.script, args.skill),
            program: program.into(),
            args: full,
            folder: args.folder,
            timeout_seconds: args.timeout_seconds,
        };
        self.run_program(channel_id, execution, limit).await
    }

    async fn save_skill(&self, channel_id: &str, args: SaveSkill) -> Result<String, String> {
        let slug = vortex_storage::folder_name(&args.skill).to_lowercase();
        let existing = self.skills.find(Some(channel_id), &slug).map_err(text)?;
        let mut package = match &existing {
            Some(skill) => {
                let detail = self.skills.detail(&skill.id).map_err(text)?;
                let base = skill
                    .active_version
                    .or(detail.versions.first().map(|v| v.number))
                    .ok_or("Esta Skill não tem nenhuma versão gravada.")?;
                self.skills.package(&skill.id, base).map_err(text)?
            }
            None => Package::default(),
        };
        let m = &mut package.manifest;
        m.id = slug.clone();
        if let Some(v) = args.name {
            m.name = v;
        }
        if m.name.trim().is_empty() {
            m.name = args.skill.clone();
        }
        if let Some(v) = args.description {
            m.description = v;
        }
        if let Some(v) = args.quality {
            m.quality = v;
        }
        if let Some(v) = args.dependencies {
            m.dependencies = v;
        }
        if let Some(v) = args.test {
            m.test = Some(v);
        }
        if let Some(v) = args.instructions {
            package.instructions = v;
        }
        for path in &args.remove_files {
            package.files.remove(path);
        }
        let changed: BTreeMap<String, String> = args
            .files
            .into_iter()
            .map(|f| (f.path, f.content))
            .collect();
        for (path, content) in &changed {
            package
                .files
                .insert(path.clone(), content.clone().into_bytes());
        }

        // O usuário vê o que será guardado e o código que o teste vai executar.
        let mut detail = format!(
            "{}\n{}\n\nInstruções:\n{}\n",
            package.manifest.name,
            package.manifest.description,
            cut(&package.instructions, 3_000)
        );
        for (path, content) in &changed {
            let _ = write!(detail, "\n{path}:\n{}\n", cut(content, 3_000));
        }
        if let Some(test) = &package.manifest.test {
            let _ = write!(
                detail,
                "\nPara validar, o teste {test} será executado neste computador."
            );
        }
        let title = match &existing {
            Some(_) => format!("Salvar nova versão da Skill {slug}"),
            None => format!("Criar a Skill {slug}"),
        };
        if !self.authorize(channel_id, title, detail).await {
            self.record(channel_id, "denied", &format!("Skill {slug} negada"));
            return Err(DENIED.into());
        }
        let saved = match &existing {
            Some(skill) => {
                self.skills
                    .update(&skill.id, package, Author::Agent, &args.notes, true)
                    .await
            }
            None => {
                self.skills
                    .create(Some(channel_id), package, Author::Agent, &args.notes, true)
                    .await
            }
        }
        .map_err(text)?;
        let mut out = format!("Skill {slug}, versão {}: ", saved.version);
        out.push_str(match saved.status {
            VersionStatus::Valid => "aprovada e em uso.\n",
            VersionStatus::Pending => "gravada, mas falta concluir a validação.\n",
            VersionStatus::Invalid => "reprovada. Ela não entrou em uso.\n",
        });
        for c in saved.report.iter().filter(|c| c.level != Level::Ok) {
            let _ = writeln!(out, "- {}", c.message);
        }
        if saved.status == VersionStatus::Valid {
            Ok(out)
        } else {
            Err(out)
        }
    }

    async fn run_program(
        &self,
        channel_id: &str,
        args: Execution,
        limit: usize,
    ) -> Result<String, String> {
        self.store().require_available(channel_id).map_err(text)?;
        let cwd: PathBuf = self
            .workspace(channel_id)?
            .resolve(&args.folder)
            .map_err(text)?;
        if !cwd.is_dir() {
            return Err(format!("A pasta \"{}\" não existe.", args.folder));
        }
        let line = command_line(&args.program, &args.args);
        let allowed = self
            .authorize(
                channel_id,
                args.title,
                format!(
                    "{line}\n\nPasta: {}\nO programa terá acesso ao seu computador, não só à pasta do canal.",
                    cwd.display()
                ),
            )
            .await;
        let short = cut(&line, 300);
        if !allowed {
            self.record(channel_id, "denied", &format!("Comando negado: {short}"));
            return Err(DENIED.into());
        }
        let timeout = args
            .timeout_seconds
            .unwrap_or(DEFAULT_TIMEOUT)
            .clamp(1, MAX_TIMEOUT);
        let result = run(CommandSpec {
            program: args.program.clone(),
            args: args.args,
            cwd,
            // Um .pyc gravado ao lado do script mudaria a versão da Skill.
            env: vec![("PYTHONDONTWRITEBYTECODE", "1".into())],
            timeout: Duration::from_secs(timeout),
        })
        .await;
        let out = match result {
            Ok(out) => out,
            Err(e) => {
                self.record(
                    channel_id,
                    "command",
                    &format!("Comando não iniciou: {short}"),
                );
                return Err(format!("Não foi possível iniciar {}: {e}", args.program));
            }
        };
        let status = match (out.timed_out, out.exit_code) {
            (true, _) => format!("encerrado após o limite de {timeout} s"),
            (_, Some(code)) => format!("código {code}"),
            (_, None) => "encerrado pelo sistema".into(),
        };
        self.record(
            channel_id,
            "command",
            &format!("Comando executado: {short} ({status})"),
        );
        let mut report = format!(
            "Resultado: {status}, em {:.1} s.\n",
            out.duration.as_secs_f32()
        );
        for (name, content) in [("Saída", &out.stdout), ("Erros", &out.stderr)] {
            if !content.trim().is_empty() {
                let _ = write!(report, "{name}:\n{}\n", cut(content.trim_end(), limit / 2));
            }
        }
        if out.exit_code == Some(0) {
            Ok(report)
        } else {
            Err(report)
        }
    }

    fn workspace(&self, channel_id: &str) -> Result<Workspace, String> {
        let dir = self.store().channel_dir(channel_id).map_err(text)?;
        Workspace::open(&dir).map_err(text)
    }

    /// O histórico não pode impedir a operação que ele descreve.
    pub(crate) fn record(&self, channel_id: &str, kind: &str, message: &str) {
        let _ = self.store().record_event(channel_id, kind, message);
    }
}

/// Mostra o comando sem ambiguidade: argumentos com espaços ou símbolos vão entre aspas.
fn command_line(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(|part| {
            let plain = !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_alphanumeric() || "-_./:=,+%@\\".contains(c));
            if plain {
                part.to_string()
            } else {
                format!("{part:?}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
