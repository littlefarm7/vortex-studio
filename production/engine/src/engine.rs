//! Instalação e chamada do motor Remotion.
//!
//! Os arquivos do motor vêm dentro do aplicativo e são gravados na pasta de
//! dados. As bibliotecas são baixadas pelo npm, só quando o usuário autoriza.

use crate::{fail, inspect::Finding, inspect::Level, Progress, Result};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use vortex_native_tools::{is_installed, run, run_with, CommandSpec};

macro_rules! sources {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_str!(concat!("../../remotion/", $name)))),+]
    };
}

const SOURCES: &[(&str, &str)] = sources![
    "package.json",
    "package-lock.json",
    "run.mjs",
    "public/LEIAME.txt",
    "src/index.ts",
    "src/Root.tsx",
    "src/Video.tsx",
    "src/layers.tsx",
    "src/Map.tsx",
    "src/Code.tsx",
    "src/libs/base.js",
    "src/libs/three.js",
    "src/libs/anime.js",
    "src/libs/caixa.js",
    "src/libs/caixa.html",
    "src/types.ts",
];

const MARKER: &str = "installed.txt";
/// Existe depois de uma instalação completa das bibliotecas.
const LIBRARIES: &str = "bibliotecas.txt";
const NPM: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineStatus {
    Ready,
    /// Nunca instalado, ou o aplicativo trouxe uma versão nova do motor.
    NotInstalled,
    /// Falta o Node.js ou o npm.
    MissingNode,
}

#[derive(Debug, Clone)]
pub struct Engine {
    dir: PathBuf,
    /// Navegador já instalado. Vazio: o Remotion baixa o dele.
    browser: Option<PathBuf>,
}

impl Engine {
    pub fn new(dir: PathBuf, browser: Option<PathBuf>) -> Self {
        Self { dir, browser }
    }

    pub(crate) fn version() -> String {
        let mut hasher = Sha256::new();
        for (name, content) in SOURCES {
            hasher.update(name.as_bytes());
            hasher.update(content.as_bytes());
        }
        hasher
            .finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn status(&self) -> EngineStatus {
        let marker = fs::read_to_string(self.dir.join(MARKER)).unwrap_or_default();
        if marker == Self::version() && self.bundle().join("index.html").is_file() {
            EngineStatus::Ready
        } else if !is_installed("node") || !is_installed("npm") {
            EngineStatus::MissingNode
        } else {
            EngineStatus::NotInstalled
        }
    }

    pub(crate) fn bundle(&self) -> PathBuf {
        self.dir.join("bundle")
    }

    /// Grava o motor, baixa as bibliotecas e o navegador e monta o pacote.
    pub async fn install(&self, progress: &Progress) -> Result<()> {
        if self.status() == EngineStatus::MissingNode {
            return fail(
                "missing_program",
                "Instale o Node.js 22 ou mais novo, que inclui o npm.",
            );
        }
        // Mesmas bibliotecas da versão anterior: só o nosso código mudou.
        let same = SOURCES.iter().any(|(name, content)| {
            *name == "package-lock.json"
                && fs::read_to_string(self.dir.join(name)).is_ok_and(|old| old == *content)
        }) && self.dir.join(LIBRARIES).is_file();
        progress("Gravando o motor", None);
        let _ = fs::remove_file(self.dir.join(MARKER));
        for (name, content) in SOURCES {
            let path = self.dir.join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, content)?;
        }
        if !same {
            self.download(progress).await?;
        }
        self.call(serde_json::json!({ "action": "setup" }), progress, "")
            .await?;
        fs::write(self.dir.join(MARKER), Self::version())?;
        Ok(())
    }

    async fn download(&self, progress: &Progress) -> Result<()> {
        progress("Baixando as bibliotecas", None);
        let _ = fs::remove_file(self.dir.join(LIBRARIES));
        let npm = run(CommandSpec {
            program: NPM.into(),
            // Sem scripts de instalação: nenhum pacote executa código ao ser baixado.
            args: [
                "ci",
                "--omit=dev",
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
            ]
            .map(String::from)
            .to_vec(),
            cwd: self.dir.clone(),
            env: vec![],
            timeout: Duration::from_secs(1800),
        })
        .await?;
        if npm.exit_code != Some(0) {
            let reason: Vec<&str> = npm
                .stderr
                .lines()
                .filter(|l| l.contains("npm error"))
                .take(3)
                .collect();
            return fail(
                "engine",
                format!("O npm não instalou o motor. {}", reason.join(" ")),
            );
        }
        fs::write(self.dir.join(LIBRARIES), "")?;
        Ok(())
    }

    /// Executa um pedido e devolve os problemas vistos ao desenhar.
    pub(crate) async fn call(
        &self,
        mut job: Value,
        progress: &Progress,
        step: &str,
    ) -> Result<Vec<Finding>> {
        if let Some(browser) = &self.browser {
            job["browser"] = browser.display().to_string().into();
        }
        let request = tempfile::NamedTempFile::new()?;
        serde_json::to_writer(&request, &job).map_err(|e| std::io::Error::other(e.to_string()))?;

        #[derive(Default)]
        struct Seen {
            findings: Vec<Finding>,
            done: bool,
        }
        let seen = Arc::new(Mutex::new(Seen::default()));
        let (sink, report, step) = (seen.clone(), progress.clone(), step.to_string());
        let on_line = Arc::new(move |line: &str| {
            let Ok(event) = serde_json::from_str::<Value>(line) else {
                return;
            };
            if let Some(percent) = event["progress"].as_u64() {
                report(&step, Some(percent.min(100) as u8));
            } else if let Some(step) = event["step"].as_str() {
                report(step, None);
            }
            let mut seen = sink.lock().unwrap_or_else(|e| e.into_inner());
            if event["done"] == true {
                seen.done = true;
            }
            if let Some(message) = event["issue"]["message"].as_str() {
                seen.findings.push(Finding {
                    level: Level::Error,
                    scene: event["issue"]["scene"].as_u64().map(|n| n as u32),
                    message: message.into(),
                });
            }
        });
        let out = run_with(
            CommandSpec {
                program: "node".into(),
                args: vec!["run.mjs".into(), request.path().display().to_string()],
                cwd: self.dir.clone(),
                env: vec![],
                timeout: Duration::from_secs(6 * 3600),
            },
            on_line,
        )
        .await?;
        let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
        if out.exit_code != Some(0) || !seen.done {
            let reason = out
                .stderr
                .lines()
                .find(|l| l.contains("Error"))
                .or(out.stderr.lines().last())
                .unwrap_or("o processo terminou antes do fim");
            let reason: String = reason.chars().take(300).collect();
            return fail("render", format!("O motor não terminou: {reason}"));
        }
        Ok(std::mem::take(&mut seen.findings))
    }

    /// Pasta de uma renderização dentro do pacote montado, de onde o navegador lê.
    pub(crate) fn workspace(&self) -> Result<JobFiles> {
        if self.status() != EngineStatus::Ready {
            return fail(
                "engine_missing",
                "O motor de vídeo não está instalado. Instale-o na área Produção.",
            );
        }
        let name = format!("job-{}", uuid::Uuid::new_v4());
        let dir = self.bundle().join("public").join(&name);
        fs::create_dir_all(&dir)?;
        Ok(JobFiles {
            name,
            dir,
            count: 0,
        })
    }
}

/// Cópias temporárias dos arquivos usados. Apagadas ao sair de escopo.
pub(crate) struct JobFiles {
    name: String,
    dir: PathBuf,
    count: usize,
}

impl JobFiles {
    /// Disponibiliza o arquivo e devolve o endereço que o motor usa.
    pub fn add(&mut self, path: &Path) -> Result<String> {
        self.count += 1;
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let file = format!("{}.{ext}", self.count);
        let target = self.dir.join(&file);
        // Um atalho físico evita copiar vídeos grandes; em outro disco, copia.
        if fs::hard_link(path, &target).is_err() {
            fs::copy(path, &target)?;
        }
        Ok(format!("{}/{file}", self.name))
    }
}

impl Drop for JobFiles {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
