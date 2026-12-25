//! IA no computador do usuário, sem conta, sem custo e sem terminal.
//!
//! O usuário vê só o modelo indicado para a máquina dele. O Vortex instala o motor
//! (llama.cpp), baixa o modelo, faz um teste e o abre quando o assistente precisa.

mod catalog;
mod machine;

use catalog::{Model, ENGINE, ENGINE_FOLDER, MODELS};
pub use machine::{Fit, Gpu, Machine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::task::AbortHandle;
use vortex_native_tools::{run, CommandSpec};
use vortex_production::{client_builder, download, ProductionError, Progress, Remote, Result};

/// Sem pedidos por este tempo, o modelo sai da memória. Voltar leva alguns segundos.
const SLEEP_SECONDS: u32 = 90;
/// Um modelo grande em disco lento.
const OPENING: Duration = Duration::from_secs(600);
const TESTED: &str = "teste.json";

fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(ProductionError::Failed {
        code,
        message: message.into(),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub full_name: &'static str,
    pub about: &'static str,
    /// Tamanho do download, em bytes.
    pub size: u64,
    /// Memória que o computador precisa ter, sem placa de vídeo.
    pub memory: u64,
    pub fit: Fit,
    pub installed: bool,
    /// O que falta no disco para baixar, em bytes. Zero se há espaço.
    pub missing_disk: u64,
    /// Medido neste computador: pedaços de palavra por segundo.
    pub speed: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub machine: Machine,
    /// Há motor para este sistema.
    pub supported: bool,
    pub recommended: Option<&'static str>,
    pub models: Vec<ModelStatus>,
}

#[derive(Serialize, Deserialize)]
struct Tested {
    speed: f64,
}

/// Endereço e senha do servidor, só deste computador.
#[derive(Debug, Clone)]
pub struct Served {
    pub url: String,
    pub key: String,
}

struct Server {
    path: PathBuf,
    served: Served,
    task: AbortHandle,
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);
static OPEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn server() -> MutexGuard<'static, Option<Server>> {
    SERVER.lock().unwrap_or_else(|e| e.into_inner())
}

fn close() {
    if let Some(server) = server().take() {
        server.task.abort();
    }
}

fn find(id: &str) -> Result<&'static Model> {
    match MODELS.iter().find(|m| m.id == id) {
        Some(model) => Ok(model),
        None => fail(
            "not_found",
            "Este modelo não está mais na lista. Escolha outro em Modelos de IA.",
        ),
    }
}

fn engine() -> Option<&'static Remote> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    ENGINE
        .iter()
        .find(|(o, a, _)| *o == os && *a == arch)
        .map(|(.., remote)| remote)
}

pub struct LocalAi {
    dir: PathBuf,
}

impl LocalAi {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Fecha o modelo aberto e libera a memória.
    pub fn close() {
        close();
    }

    fn folder(&self, model: &Model) -> PathBuf {
        self.dir.join("modelos").join(model.id)
    }

    /// Completo: cada arquivo só recebe o nome final depois de conferido.
    fn installed(&self, model: &Model) -> bool {
        let folder = self.folder(model);
        model
            .files
            .iter()
            .all(|f| fs::metadata(folder.join(f.path)).is_ok_and(|m| m.len() == f.size))
    }

    pub async fn status(&self) -> Status {
        let machine = Machine::detect(&self.dir).await;
        let models = MODELS
            .iter()
            .map(|m| {
                let installed = self.installed(m);
                let folder = self.folder(m);
                let here: u64 = m
                    .files
                    .iter()
                    .filter_map(|f| {
                        let file = folder.join(f.path);
                        fs::metadata(&file)
                            .or_else(|_| fs::metadata(file.with_extension("parcial")))
                            .ok()
                    })
                    .map(|meta| meta.len())
                    .sum();
                // Um disco cheio atrapalha o sistema todo: sobram 2 GB.
                let needed = m.size().saturating_sub(here) + 2_000_000_000;
                let speed = fs::read(folder.join(TESTED))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Tested>(&b).ok());
                ModelStatus {
                    id: m.id,
                    name: m.name,
                    full_name: m.full_name,
                    about: m.about,
                    size: m.size(),
                    memory: m.memory(),
                    fit: m.fit(&machine),
                    installed,
                    missing_disk: if installed {
                        0
                    } else {
                        needed.saturating_sub(machine.disk_free)
                    },
                    speed: speed.map(|t| t.speed),
                }
            })
            .collect();
        Status {
            supported: engine().is_some(),
            recommended: machine::recommended(MODELS, &machine).map(|m| m.id),
            machine,
            models,
        }
    }

    fn program(&self) -> PathBuf {
        let name = format!("llama-server{}", std::env::consts::EXE_SUFFIX);
        self.dir.join("motor").join(ENGINE_FOLDER).join(name)
    }

    async fn install_engine(&self, progress: &Progress) -> Result<()> {
        if self.program().is_file() {
            return Ok(());
        }
        let Some(remote) = engine() else {
            return fail(
                "unsupported",
                "O motor de IA não tem versão para este sistema. Use uma assinatura.",
            );
        };
        let dir = self.dir.join("motor");
        fs::create_dir_all(&dir)?;
        download(
            std::slice::from_ref(remote),
            &dir,
            "Baixando o motor de IA",
            progress,
        )
        .await?;
        let packed = dir.join(remote.path);
        let tmp = tempfile::TempDir::new_in(&dir)?;
        let target = dir.join(ENGINE_FOLDER);
        let file = fs::File::open(&packed)?;
        let from = if cfg!(windows) {
            zip::ZipArchive::new(file)
                .and_then(|mut z| z.extract(tmp.path()))
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            tmp.path().to_path_buf()
        } else {
            tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(tmp.path())?;
            tmp.path().join(ENGINE_FOLDER)
        };
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
        fs::rename(from, target)?;
        fs::remove_file(packed)?;
        Ok(())
    }

    /// Instala o que falta e faz uma pergunta de teste. Pode ser interrompido: o que já
    /// foi baixado é aproveitado. Devolve a velocidade medida.
    pub async fn install(&self, id: &str, progress: &Progress) -> Result<f64> {
        let model = find(id)?;
        let status = self.status().await;
        let now = status.models.iter().find(|m| m.id == id);
        if let Some(now) = now {
            if now.fit == Fit::No {
                return fail(
                    "too_big",
                    format!(
                        "O modelo {} precisa de um computador com {:.0} GB de memória.",
                        model.name,
                        model.memory() as f64 / 1e9
                    ),
                );
            }
            if now.missing_disk > 0 {
                return fail(
                    "disk",
                    format!(
                        "Faltam {:.1} GB livres no disco para o modelo {}.",
                        now.missing_disk as f64 / 1e9,
                        model.name
                    ),
                );
            }
        }
        self.install_engine(progress).await?;
        let folder = self.folder(model);
        let step = format!("Baixando o modelo {}", model.name);
        download(model.files, &folder, &step, progress).await?;
        progress("Testando o modelo no seu computador", None);
        let served = self.serve(id).await?;
        let speed = measure(&served).await?;
        let tested = serde_json::to_vec(&Tested { speed }).map_err(std::io::Error::other)?;
        fs::write(folder.join(TESTED), tested)?;
        Ok(speed)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let folder = self.folder(find(id)?);
        let open = server().as_ref().is_some_and(|s| s.path == folder);
        if open {
            close();
        }
        if folder.exists() {
            fs::remove_dir_all(folder)?;
        }
        Ok(())
    }

    /// Abre o modelo, se ainda não está aberto.
    pub async fn serve(&self, id: &str) -> Result<Served> {
        let model = find(id)?;
        if !self.installed(model) || !self.program().is_file() {
            return fail(
                "missing_model",
                format!(
                    "O modelo {} não está neste computador. Baixe-o em Modelos de IA.",
                    model.name
                ),
            );
        }
        let _one = OPEN.lock().await;
        let folder = self.folder(model);
        let same = server()
            .as_ref()
            .filter(|s| s.path == folder && !s.task.is_finished())
            .map(|s| s.served.clone());
        if let Some(served) = same {
            return Ok(served);
        }
        close();
        self.end_orphans();
        let machine = Machine::detect(&self.dir).await;
        let fast = model.fit(&machine) == Fit::Fast;
        match self.open(model, &folder, &machine, fast, false).await {
            // Um driver de vídeo com defeito derruba o motor: sem a placa, funciona.
            Err(_) => self.open(model, &folder, &machine, false, true).await,
            served => served,
        }
    }

    /// Um Vortex encerrado à força deixa o servidor dele aberto. Só fecha os que rodam
    /// desta pasta e já não têm um Vortex como dono.
    fn end_orphans(&self) {
        let Ok(program) = self.program().canonicalize() else {
            return;
        };
        let system = sysinfo::System::new_all();
        for process in system.processes().values() {
            let ours = process.thread_kind().is_none()
                && process
                    .exe()
                    .and_then(|exe| exe.canonicalize().ok())
                    .is_some_and(|exe| exe == program);
            let owner = process.parent().and_then(|p| system.process(p));
            let owned = owner.is_some_and(|p| p.name().to_string_lossy().contains("vortex"));
            if ours && !owned {
                process.kill();
            }
        }
    }

    async fn open(
        &self,
        model: &Model,
        folder: &Path,
        machine: &Machine,
        fast: bool,
        without_gpu: bool,
    ) -> Result<Served> {
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let served = Served {
            url: format!("http://127.0.0.1:{port}"),
            // Outros programas e páginas não usam o modelo do usuário.
            key: uuid::Uuid::new_v4().simple().to_string(),
        };
        let file = |f: Option<&Remote>| {
            folder
                .join(f.map(|f| f.path).unwrap_or_default())
                .display()
                .to_string()
        };
        // O assistente envia uns 6 mil pedaços já no primeiro pedido.
        let context = if fast || machine.memory > 12_000_000_000 {
            "32768"
        } else {
            "16384"
        };
        let mut args: Vec<String> = [
            "-m",
            &file(model.files.first()),
            "--mmproj",
            &file(model.files.last()),
            "--alias",
            model.id,
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--ctx-size",
            context,
            "--parallel",
            "1",
            "--cache-ram",
            "1024",
            "--sleep-idle-seconds",
            &SLEEP_SECONDS.to_string(),
            "--jinja",
            "--no-ui",
            "--offline",
        ]
        .map(String::from)
        .to_vec();
        if !fast {
            // Pensar antes de responder multiplicaria a espera no processador.
            args.extend(["--reasoning".into(), "off".into()]);
        }
        if !fast && !model.doubled(machine) {
            args.push("--no-repack".into());
        }
        if without_gpu {
            args.extend(["--device".into(), "none".into()]);
        }
        let spec = CommandSpec {
            program: self.program().display().to_string(),
            args,
            cwd: folder.into(),
            // Pelo ambiente, a senha não aparece na lista de programas.
            env: vec![("LLAMA_API_KEY", served.key.clone())],
            timeout: Duration::from_secs(7 * 24 * 3600),
        };
        let ended = Arc::new(Mutex::new(None));
        let note = ended.clone();
        let task = tokio::spawn(async move {
            let text = match run(spec).await {
                Ok(out) => out.stderr,
                Err(e) => e.to_string(),
            };
            *note.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
        });
        *server() = Some(Server {
            path: folder.into(),
            served: served.clone(),
            task: task.abort_handle(),
        });
        let mut opening = Opening(false);
        let http = client(Duration::from_secs(5))?;
        let started = Instant::now();
        loop {
            let answer = http.get(format!("{}/health", served.url)).send().await;
            if answer.is_ok_and(|a| a.status().is_success()) {
                opening.0 = true;
                return Ok(served);
            }
            let reason = ended.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if reason.is_some() || started.elapsed() > OPENING {
                return fail(
                    "local_ai",
                    format!(
                        "O modelo {} não abriu. {}",
                        model.name,
                        why(&reason.unwrap_or_default())
                    ),
                );
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }
}

/// Cancelar a abertura, ou falhar nela, fecha o servidor.
struct Opening(bool);

impl Drop for Opening {
    fn drop(&mut self) {
        if !self.0 {
            close();
        }
    }
}

fn why(log: &str) -> String {
    let lower = log.to_lowercase();
    if lower.contains("alloc") || lower.contains("out of memory") {
        return "Faltou memória. Feche outros programas ou use um modelo menor.".into();
    }
    log.lines()
        .rev()
        .find(|l| l.to_lowercase().contains("error"))
        .map(|l| l.trim().chars().take(200).collect())
        .unwrap_or_else(|| "Pode ter faltado memória: feche outros programas.".into())
}

fn client(timeout: Duration) -> Result<reqwest::Client> {
    client_builder()
        // Um proxy do sistema receberia os pedidos feitos a este computador.
        .no_proxy()
        .timeout(timeout)
        .build()
        .or_else(|e| fail("internal", e.to_string()))
}

/// Uma pergunta de verdade: prova que o modelo responde e mede a velocidade.
async fn measure(served: &Served) -> Result<f64> {
    let body = json!({
        "messages": [{ "role": "user", "content": "Explique em duas frases por que o céu é azul." }],
        "max_tokens": 60,
    });
    let answer = client(Duration::from_secs(600))?
        .post(format!("{}/v1/chat/completions", served.url))
        .bearer_auth(&served.key)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await;
    let bytes = match answer {
        Ok(answer) => answer.bytes().await.unwrap_or_default(),
        Err(_) => return fail("local_ai", "O modelo parou durante o teste. Pode ter faltado memória: feche outros programas ou use um modelo menor."),
    };
    let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    match value["timings"]["predicted_per_second"].as_f64() {
        Some(speed) if speed > 0.0 => Ok((speed * 10.0).round() / 10.0),
        _ => fail("local_ai", "O modelo abriu, mas não respondeu ao teste."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_files_have_a_place() {
        let mut ids: Vec<_> = MODELS.iter().map(|m| m.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), MODELS.len());
        for m in MODELS {
            assert_eq!(m.files.last().unwrap().path, "visao.gguf");
            assert!(m.files[0].path.starts_with("modelo") && m.active <= m.size());
            assert!(m.files.iter().all(|f| f.sha256.len() == 64));
        }
    }

    #[tokio::test]
    async fn missing_models_are_explained() {
        let tmp = tempfile::TempDir::new().unwrap();
        let ai = LocalAi::new(tmp.path().into());
        let error = ai.serve("equilibrado").await.unwrap_err();
        assert!(error.to_string().contains("não está neste computador"));
        assert!(ai.serve("../x").await.is_err());
        assert!(ai.remove("../x").is_err());
        assert!(ai.remove("equilibrado").is_ok());
        let status = ai.status().await;
        assert!(status.models.iter().all(|m| !m.installed));
    }

    #[test]
    fn reasons_are_plain() {
        assert!(why("ggml_backend_alloc: failed to allocate buffer").contains("Faltou memória"));
        assert!(why("x\nerror: modelo inválido\n").contains("modelo inválido"));
    }
}
