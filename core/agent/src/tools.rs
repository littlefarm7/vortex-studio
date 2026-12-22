//! Ferramentas oferecidas ao modelo e a política de autorização de cada uma.
//!
//! Sem autorização: ler, criar arquivo novo, criar vídeo e memória, sempre
//! dentro do canal. Com autorização: substituir arquivo e executar programa.

use crate::{context::cut, Agent};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;
use std::{fmt::Write, time::Duration};
use vortex_model_router::{ToolCall, ToolSpec};
use vortex_native_tools::{run, CommandSpec, Workspace};
use vortex_storage::Format;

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
    vec![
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
    ]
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
        other => format!("Ferramenta desconhecida: {}", cut(other, 60)),
    }
}

fn parse<T: DeserializeOwned>(call: &ToolCall) -> Result<T, String> {
    serde_json::from_value(call.input.clone())
        .map_err(|e| format!("Argumentos inválidos para {}: {e}", call.name))
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

const DENIED: &str = "O usuário não autorizou esta operação. Nada foi alterado.";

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
            "run_command" => self.run_command(channel_id, parse(call)?, limit).await,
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
            other => Err(format!("A ferramenta {other} não existe.")),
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

    async fn run_command(
        &self,
        channel_id: &str,
        args: RunCommand,
        limit: usize,
    ) -> Result<String, String> {
        self.store().require_available(channel_id).map_err(text)?;
        let cwd = self
            .workspace(channel_id)?
            .resolve(&args.folder)
            .map_err(text)?;
        if !cwd.is_dir() {
            return Err(format!("A pasta \"{}\" não existe.", args.folder));
        }
        if args.program.trim().is_empty() {
            return Err("Informe o programa.".into());
        }
        let line = command_line(&args.program, &args.args);
        let allowed = self
            .authorize(
                format!("Executar {}", args.program),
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
    fn record(&self, channel_id: &str, kind: &str, message: &str) {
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
