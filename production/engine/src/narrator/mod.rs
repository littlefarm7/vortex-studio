//! Vozes naturais geradas no computador do usuário: Voicebox, Kokoro e Qwen3-TTS.
//!
//! Tudo fica na pasta de dados do aplicativo, sem mexer no Python do sistema.
//! Nada é baixado sem o usuário pedir.

mod files;
mod voicebox;
mod voicestudio;

pub use voicestudio::{VoiceStudioState, VoiceStudioStatus, VoiceStudioVoice};

use crate::{fail, Progress, Result, Voice, VoiceEngine};
pub use files::Remote;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Once},
    time::Duration,
};
use vortex_native_tools::{run, run_with, CommandSpec};
use vortex_video_analysis::Listener;

const SCRIPT: &str = include_str!("../../../narrator/speak.py");
const OVERRIDES: &str = include_str!("../../../narrator/overrides.txt");
const MARKER: &str = "installed.txt";
const PYTHON: &str = "3.12";
const CHATTERBOX: &str = "chatterbox-tts==0.1.7";
/// Tamanho dos trechos enviados ao modelo. Textos longos perdem estabilidade.
const PART: usize = 280;
/// Texto falado pelas vozes criadas; serve de referência para as próximas falas.
const SAMPLE_TEXT: &str = "Toda grande história começa com uma pergunta simples. \
O que aconteceu naquela noite, e por que quase ninguém fala sobre isso até hoje?";

const ARCTIC_TEXT: &str =
    "O gelo do Ártico está recuando, e uma nova rota surgiu entre a Ásia e a Europa. \
Quem controla essa passagem? A Rússia chegou primeiro, mas não está sozinha.";

const HOLE_TEXT: &str = "Isto é um buraco negro, e você está caindo nele. \
Passou da borda, nem a luz consegue voltar.";

/// Vozes sintéticas que acompanham o aplicativo. Foram criadas por descrição,
/// com o Qwen3-TTS VoiceDesign: não imitam nenhuma pessoa. Servem ao Voicebox e ao Qwen.
const QWEN_VOICES: &[(&str, &str, &str, &[u8])] = &[
    (
        "narrador",
        "Narrador, masculina e grave",
        HOLE_TEXT,
        include_bytes!("../../../narrator/voices/narrador.flac"),
    ),
    (
        "narradora",
        "Narradora, feminina e clara",
        HOLE_TEXT,
        include_bytes!("../../../narrator/voices/narradora.flac"),
    ),
    (
        "misterio",
        "Mistério, masculina e baixa",
        HOLE_TEXT,
        include_bytes!("../../../narrator/voices/misterio.flac"),
    ),
    (
        "energia",
        "Energia, jovem e animada",
        HOLE_TEXT,
        include_bytes!("../../../narrator/voices/energia.flac"),
    ),
    (
        "documentario",
        "Documentário, masculina",
        ARCTIC_TEXT,
        include_bytes!("../../../narrator/voices/documentario.flac"),
    ),
    (
        "serena",
        "Serena, feminina",
        ARCTIC_TEXT,
        include_bytes!("../../../narrator/voices/serena.flac"),
    ),
    (
        "jornalistica",
        "Jornalística, feminina",
        SAMPLE_TEXT,
        include_bytes!("../../../narrator/voices/jornalistica.flac"),
    ),
];
const PIPER_VOICES: &[(&str, &str)] = &[
    ("faber", "Faber, masculina"),
    ("cadu", "Cadu, masculina e pausada"),
    ("jeff", "Jeff, masculina e firme"),
];
const LISTEN: &str = include_str!("../../../narrator/listen.py");
const KOKORO_VOICES: &[(&str, &str)] = &[
    ("pm_alex", "Alex, masculina"),
    ("pm_santa", "Santa, masculina"),
    ("pf_dora", "Dora, feminina"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    /// Voicebox, o narrador principal.
    Voicebox,
    Kokoro,
    Qwen,
    /// Piper: a voz mais leve, para computadores simples.
    Piper,
    /// Não fala: ouve as referências, para medir o ritmo da narração delas.
    Listener,
    /// Cria vozes por descrição, para o Voicebox e o Qwen. Opcional.
    Designer,
}

impl Component {
    fn folder(self) -> &'static str {
        match self {
            Self::Voicebox => voicebox::FOLDER,
            Self::Kokoro => "kokoro",
            Self::Piper => "piper",
            Self::Listener => "listener",
            Self::Qwen => "qwen",
            Self::Designer => "designer",
        }
    }

    fn files(self) -> Vec<&'static Remote> {
        let list: &'static [Remote] = match self {
            Self::Voicebox => files::VOICEBOX,
            Self::Kokoro => files::KOKORO,
            Self::Piper => files::PIPER,
            Self::Listener => {
                // O Hex vem por sistema e processador; o modelo é o mesmo para todos.
                let mut out: Vec<&'static Remote> = files::hex()
                    .map(|hex| hex.files.iter().collect())
                    .unwrap_or_default();
                out.extend(files::LISTENER.iter());
                return out;
            }
            Self::Qwen => files::QWEN,
            Self::Designer => files::DESIGNER,
        };
        list.iter().collect()
    }

    /// Bibliotecas próprias. O criador de vozes usa as do Voicebox ou as do Qwen.
    fn requirements(self) -> Option<&'static str> {
        match self {
            Self::Voicebox => Some(include_str!("../../../narrator/voicebox.txt")),
            Self::Kokoro => Some(include_str!("../../../narrator/kokoro.txt")),
            Self::Qwen => Some(include_str!("../../../narrator/qwen.txt")),
            Self::Piper => Some(include_str!("../../../narrator/piper.txt")),
            Self::Listener => Some(include_str!("../../../narrator/listener.txt")),
            Self::Designer => None,
        }
    }

    fn version(self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.requirements().unwrap_or_default());
        for file in &self.files() {
            hasher.update(file.sha256);
        }
        hex(&hasher.finalize()[..8])
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NarratorVoice {
    pub id: String,
    pub name: String,
    pub engine: &'static str,
    /// Criada pelo usuário; pode ser excluída.
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NarratorStatus {
    pub voicebox: bool,
    pub kokoro: bool,
    pub qwen: bool,
    pub piper: bool,
    pub listener: bool,
    pub designer: bool,
    pub voices: Vec<NarratorVoice>,
}

#[derive(Serialize, Deserialize)]
struct CustomVoice {
    name: String,
    description: String,
}

/// Uma fala a gerar.
pub(crate) struct Line {
    pub text: String,
    pub output: PathBuf,
    /// Muda a interpretação: cada tentativa do usuário usa um número diferente.
    pub take: u32,
}

#[derive(Debug, Clone)]
pub struct Narrator {
    dir: PathBuf,
    voicestudio: Option<String>,
    /// Língua da narração, usada pelo Voicebox.
    language: &'static str,
}

impl Narrator {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            voicestudio: None,
            language: "pt",
        }
    }

    /// `idiom` é o idioma como o usuário o escreveu na identidade do canal.
    pub fn with_language(mut self, idiom: &str) -> Self {
        self.language = voicebox::language(idiom);
        self
    }

    pub fn status(&self) -> NarratorStatus {
        NarratorStatus {
            voicebox: self.ready(Component::Voicebox),
            kokoro: self.ready(Component::Kokoro),
            qwen: self.ready(Component::Qwen),
            piper: self.ready(Component::Piper),
            listener: self.ready(Component::Listener),
            designer: self.ready(Component::Designer),
            voices: self.voices(),
        }
    }

    fn ready(&self, component: Component) -> bool {
        let marker = self.dir.join(component.folder()).join(MARKER);
        fs::read_to_string(marker).is_ok_and(|v| v == component.version())
            && (component != Component::Designer || self.speaks_samples())
    }

    /// O Piper do Vortex fala: uma voz que o acompanha ou um arquivo do usuário.
    pub(crate) fn speaks_piper(&self) -> bool {
        self.ready(Component::Piper)
    }

    /// Quem ouve as referências, se estiver instalado.
    pub fn listener(&self) -> Option<Listener> {
        if !self.ready(Component::Listener) {
            return None;
        }
        let dir = self.dir.join(Component::Listener.folder());
        let script = dir.join("listen.py");
        fs::write(&script, LISTEN).ok()?;
        Some(Listener {
            program: self.python(Component::Listener),
            args: vec!["-I".into(), script, dir],
        })
    }

    /// Há um narrador que repete uma voz de referência.
    fn speaks_samples(&self) -> bool {
        self.ready(Component::Voicebox) || self.ready(Component::Qwen)
    }

    fn voices(&self) -> Vec<NarratorVoice> {
        let voice = |engine, id: &str, name: &str, custom| NarratorVoice {
            id: id.into(),
            name: name.into(),
            engine,
            custom,
        };
        let mut out: Vec<_> = QWEN_VOICES
            .iter()
            .map(|(id, name, ..)| voice("qwen", id, name, false))
            .collect();
        let mut custom: Vec<_> = fs::read_dir(self.dir.join("voices"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let json = fs::read(entry.path().join("voice.json")).ok()?;
                let saved: CustomVoice = serde_json::from_slice(&json).ok()?;
                let id = entry.file_name().into_string().ok()?;
                Some(voice("qwen", &id, &saved.name, true))
            })
            .collect();
        custom.sort_by(|a, b| a.name.cmp(&b.name));
        out.extend(custom);
        // As mesmas vozes, faladas pelo Voicebox, que vem primeiro.
        let mut all: Vec<_> = out
            .iter()
            .cloned()
            .map(|v| NarratorVoice {
                engine: "voicebox",
                ..v
            })
            .collect();
        all.append(&mut out);
        out = all;
        out.extend(
            KOKORO_VOICES
                .iter()
                .map(|(id, name)| voice("kokoro", id, name, false)),
        );
        out.extend(
            PIPER_VOICES
                .iter()
                .map(|(id, name)| voice("piper", id, name, false)),
        );
        out
    }

    /// Baixa e instala. Pode ser interrompido: o que já foi baixado é aproveitado.
    pub async fn install(&self, component: Component, progress: &Progress) -> Result<()> {
        if component == Component::Designer && !self.speaks_samples() {
            return fail(
                "invalid",
                "Instale o Voicebox ou o Qwen antes de criar vozes.",
            );
        }
        if component == Component::Voicebox {
            self.close_voicebox();
        }
        if component == Component::Listener && files::hex().is_none() {
            return fail(
                "unsupported",
                "Este sistema ainda não tem suporte ao ouvinte Hex. No macOS, é preciso um Mac com chip Apple.",
            );
        }
        let dir = self.dir.join(component.folder());
        fs::create_dir_all(&dir)?;
        let _ = fs::remove_file(dir.join(MARKER));
        if let Some(requirements) = component.requirements() {
            let uv = self.uv(progress).await?;
            progress(
                "Instalando as bibliotecas de voz, pode levar vários minutos",
                None,
            );
            let venv = dir.join("venv").display().to_string();
            self.call_uv(&uv, &["venv", "--clear", "--python", PYTHON, &venv])
                .await?;
            let list = dir.join("requirements.txt");
            fs::write(&list, requirements)?;
            let overrides = dir.join("overrides.txt");
            fs::write(&overrides, OVERRIDES)?;
            let python = self.python(component).display().to_string();
            let (list, overrides) = (list.display().to_string(), overrides.display().to_string());
            let mut args = vec![
                "pip",
                "install",
                "--python",
                &python,
                "-r",
                &list,
                "--overrides",
                &overrides,
            ];
            // Escolhe as bibliotecas da placa de vídeo encontrada, ou as do processador.
            if matches!(component, Component::Qwen | Component::Voicebox) {
                args.push("--torch-backend=auto");
            }
            let mut installed = self.call_uv(&uv, &args).await;
            if installed.is_ok() && component == Component::Voicebox {
                // Ele pede versões antigas do numpy e do torch, mas funciona com estas.
                let args = [
                    "pip",
                    "install",
                    "--python",
                    &python,
                    "--no-deps",
                    CHATTERBOX,
                ];
                installed = self.call_uv(&uv, &args).await;
            }
            let _ = fs::remove_dir_all(self.dir.join("cache"));
            installed?;
        }
        let files: Vec<Remote> = component.files().into_iter().cloned().collect();
        let step = if component == Component::Listener {
            "Baixando o ouvinte"
        } else {
            "Baixando a voz"
        };
        download(&files, &dir, step, progress).await?;
        if component == Component::Voicebox {
            voicebox::unpack(&dir)?;
        }
        if component == Component::Listener {
            unpack_listener(&dir)?;
        }
        fs::write(dir.join(MARKER), component.version())?;
        Ok(())
    }

    pub fn uninstall(&self, component: Component) -> Result<()> {
        let other = match component {
            Component::Qwen => Some(Component::Voicebox),
            Component::Voicebox => {
                self.close_voicebox();
                Some(Component::Qwen)
            }
            _ => None,
        };
        // O criador de vozes precisa de um dos dois.
        if other.is_some_and(|c| !self.ready(c)) {
            self.uninstall(Component::Designer)?;
        }
        let dir = self.dir.join(component.folder());
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    /// O instalador `uv`, baixado uma vez e guardado na pasta do aplicativo.
    async fn uv(&self, progress: &Progress) -> Result<PathBuf> {
        let name = if cfg!(windows) { "uv.exe" } else { "uv" };
        let target = self.dir.join(name);
        if target.is_file() {
            return Ok(target);
        }
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        let Some((.., remote)) = files::UV.iter().find(|(o, a, _)| *o == os && *a == arch) else {
            return fail(
                "unsupported",
                "Este sistema ainda não tem suporte às vozes naturais.",
            );
        };
        download(
            std::slice::from_ref(remote),
            &self.dir,
            "Baixando o instalador",
            progress,
        )
        .await?;
        let archive = self.dir.join(remote.path);
        let broken = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
        let mut zip = zip::ZipArchive::new(fs::File::open(&archive)?).map_err(broken)?;
        let inside = format!("uv-0.11.32.data/scripts/{name}");
        let mut bytes = Vec::new();
        zip.by_name(&inside)
            .map_err(broken)?
            .read_to_end(&mut bytes)?;
        let partial = self.dir.join("uv.parcial");
        fs::write(&partial, bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))?;
        }
        fs::rename(partial, &target)?;
        let _ = fs::remove_file(archive);
        Ok(target)
    }

    async fn call_uv(&self, uv: &Path, args: &[&str]) -> Result<()> {
        let inside = |name: &str| self.dir.join(name).display().to_string();
        let done = run(CommandSpec {
            program: uv.display().to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            cwd: self.dir.clone(),
            env: vec![
                ("UV_CACHE_DIR", inside("cache")),
                ("UV_PYTHON_INSTALL_DIR", inside("python")),
                ("UV_NO_CONFIG", "1".into()),
                ("UV_NO_PROGRESS", "1".into()),
            ],
            timeout: Duration::from_secs(2 * 3600),
        })
        .await?;
        if done.exit_code != Some(0) {
            let reason: Vec<&str> = done
                .stderr
                .lines()
                .filter(|l| !l.trim().is_empty())
                .collect();
            let reason = reason[reason.len().saturating_sub(4)..].join(" ");
            let reason: String = reason.chars().take(500).collect();
            return fail(
                "narrator",
                format!("As bibliotecas de voz não foram instaladas. {reason}"),
            );
        }
        Ok(())
    }

    fn python(&self, component: Component) -> PathBuf {
        let venv = self.dir.join(component.folder()).join("venv");
        if cfg!(windows) {
            venv.join("Scripts/python.exe")
        } else {
            venv.join("bin/python")
        }
    }

    /// Gera as falas com o motor da voz escolhida.
    pub(crate) async fn generate(
        &self,
        voice: &Voice,
        lines: &[Line],
        progress: &Progress,
    ) -> Result<()> {
        let component = match voice.engine {
            VoiceEngine::Voicebox => {
                return self.speak_voicebox(&voice.model, lines, progress).await
            }
            VoiceEngine::Voicestudio => {
                return self.speak_voicestudio(&voice.model, lines, progress).await
            }
            VoiceEngine::Kokoro => Component::Kokoro,
            VoiceEngine::Qwen => Component::Qwen,
            VoiceEngine::Piper => Component::Piper,
            _ => return Ok(()),
        };
        self.speak(component, &voice.model, lines, progress).await
    }

    /// Gera todas as falas em um só processo: carregar o modelo é demorado.
    async fn speak(
        &self,
        component: Component,
        voice: &str,
        lines: &[Line],
        progress: &Progress,
    ) -> Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let items: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                json!({ "id": i, "parts": split(&l.text), "output": l.output, "seed": 7 + l.take })
            })
            .collect();
        let folder = self.dir.join(component.folder());
        let tmp = tempfile::TempDir::new()?;
        let job = if component == Component::Kokoro {
            if !KOKORO_VOICES.iter().any(|(id, _)| *id == voice) {
                return missing_voice();
            }
            json!({ "action": "kokoro", "folder": folder, "voice": voice, "items": items })
        } else if component == Component::Piper {
            let model = if PIPER_VOICES.iter().any(|(id, _)| *id == voice) {
                folder.join(format!("{voice}.onnx"))
            } else {
                PathBuf::from(voice)
            };
            // Sem a instalação, o aviso é outro, logo adiante.
            if self.ready(component) && !model.is_file() {
                return missing_voice();
            }
            json!({ "action": "piper", "model": model, "items": items })
        } else {
            let (sample, text) = self.sample(voice, tmp.path())?;
            json!({ "action": "qwen", "folder": folder, "sample": sample, "sample_text": text, "items": items })
        };
        self.call(component, job, lines.len(), progress).await
    }

    /// Áudio de referência de uma voz do Qwen e o texto falado nele.
    fn sample(&self, voice: &str, tmp: &Path) -> Result<(PathBuf, &'static str)> {
        if let Some((.., text, bytes)) = QWEN_VOICES.iter().find(|(id, ..)| *id == voice) {
            let file = tmp.join("voz.flac");
            fs::write(&file, bytes)?;
            return Ok((file, text));
        }
        // Só identificadores criados aqui: o texto não pode levar a outra pasta.
        if uuid::Uuid::parse_str(voice).is_ok() {
            let file = self.dir.join("voices").join(voice).join("voz.wav");
            if file.is_file() {
                return Ok((file, SAMPLE_TEXT));
            }
        }
        missing_voice()
    }

    /// Cria uma voz do Qwen a partir de uma descrição.
    pub async fn create_voice(
        &self,
        name: &str,
        description: &str,
        progress: &Progress,
    ) -> Result<NarratorVoice> {
        let (name, description) = (name.trim(), description.trim());
        if name.is_empty() || name.chars().count() > 40 {
            return fail("invalid", "Dê à voz um nome de até 40 letras.");
        }
        if description.chars().count() < 10 || description.chars().count() > 600 {
            return fail("invalid", "Descreva a voz em 10 a 600 letras.");
        }
        let id = uuid::Uuid::new_v4().to_string();
        let voices = self.dir.join("voices");
        fs::create_dir_all(&voices)?;
        let tmp = tempfile::TempDir::new_in(&self.dir)?;
        let prompt = format!(
            "{description}. Fala português do Brasil, com sotaque brasileiro e dicção clara."
        );
        let seed = id.bytes().map(u32::from).sum::<u32>();
        let output = tmp.path().join("voz.wav");
        let job = json!({
            "action": "design",
            "folder": self.dir.join(Component::Designer.folder()),
            "text": SAMPLE_TEXT,
            "description": prompt,
            "seed": seed,
            "output": output,
        });
        if !self.ready(Component::Designer) {
            return fail(
                "voice",
                "O criador de vozes não está instalado. Instale-o em Configurações.",
            );
        }
        let engine = if self.ready(Component::Voicebox) {
            self.design_voicebox(SAMPLE_TEXT, &prompt, seed, &output, progress)
                .await?;
            "voicebox"
        } else {
            self.call(Component::Designer, job, 1, progress).await?;
            "qwen"
        };
        let saved = CustomVoice {
            name: name.into(),
            description: description.into(),
        };
        let json = serde_json::to_vec_pretty(&saved).map_err(std::io::Error::other)?;
        fs::write(tmp.path().join("voice.json"), json)?;
        fs::rename(tmp.path(), voices.join(&id))?;
        Ok(NarratorVoice {
            id,
            name: saved.name,
            engine,
            custom: true,
        })
    }

    pub fn delete_voice(&self, id: &str) -> Result<()> {
        if uuid::Uuid::parse_str(id).is_err() {
            return fail("invalid", "Só vozes criadas por você podem ser excluídas.");
        }
        let dir = self.dir.join("voices").join(id);
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    async fn call(
        &self,
        component: Component,
        job: Value,
        total: usize,
        progress: &Progress,
    ) -> Result<()> {
        if !self.ready(component) {
            return fail(
                "voice",
                "Esta voz não está instalada. Instale-a em Configurações.",
            );
        }
        let owner = if component == Component::Designer {
            Component::Qwen
        } else {
            component
        };
        let script = self.dir.join("speak.py");
        fs::write(&script, SCRIPT)?;
        let mut request = tempfile::NamedTempFile::new()?;
        request.write_all(job.to_string().as_bytes())?;
        progress("Preparando a voz", None);
        let mut again = true;
        loop {
            let ended = Arc::new(Mutex::new(false));
            let (seen, report) = (ended.clone(), progress.clone());
            let out = run_with(
                CommandSpec {
                    program: self.python(owner).display().to_string(),
                    args: vec![
                        "-I".into(),
                        script.display().to_string(),
                        request.path().display().to_string(),
                    ],
                    cwd: self.dir.clone(),
                    env: vec![("PYTHONUTF8", "1".into())],
                    timeout: Duration::from_secs(12 * 3600),
                },
                Arc::new(move |line: &str| {
                    let Ok(event) = serde_json::from_str::<Value>(line) else {
                        return;
                    };
                    if let Some(item) = event["item"].as_u64() {
                        let percent = (item + 1) * 100 / total.max(1) as u64;
                        report("Gerando a narração", Some(percent.min(100) as u8));
                    }
                    if event["done"] == true {
                        *seen.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    }
                }),
            )
            .await?;
            if out.exit_code == Some(0) && *ended.lock().unwrap_or_else(|e| e.into_inner()) {
                return Ok(());
            }
            let (crashed, reason) = why_it_stopped(out.exit_code, &out.stderr);
            if !(crashed && again) {
                return fail("voice", format!("A voz não gerou o áudio. {reason}"));
            }
            // Uma queda do modelo costuma ser falta de memória no momento: a segunda
            // tentativa quase sempre passa.
            again = false;
            progress("O modelo de voz parou. Tentando de novo", None);
        }
    }
}

/// Diz se o processo caiu, em vez de avisar um erro, e o motivo para o usuário.
fn why_it_stopped(code: Option<i32>, stderr: &str) -> (bool, String) {
    let lines = stderr.lines().map(str::trim);
    // O Python termina um erro com "Tipo: mensagem". O resto são avisos de bibliotecas.
    let error = lines.rev().find(|l| {
        let name = l.split(':').next().unwrap_or_default();
        l.contains(": ") && !name.contains(' ') && name.ends_with("Error")
    });
    match error {
        Some(error) => (false, error.chars().take(300).collect()),
        None => {
            let code = code.map_or("sem código".into(), |c| format!("código {c}"));
            (true, format!("O modelo parou de repente, {code}. Pode ter faltado memória: feche outros programas ou use a voz Kokoro."))
        }
    }
}

fn missing_voice<T>() -> Result<T> {
    fail(
        "voice",
        "A voz escolhida não existe mais. Escolha outra em Configurações ou no canal.",
    )
}

/// No macOS o Hex vem dentro de um zip; nos outros sistemas já chega pronto.
fn unpack_listener(dir: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let archive = dir.join("hex.zip");
        let broken = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
        let mut zip = zip::ZipArchive::new(fs::File::open(&archive)?).map_err(broken)?;
        let mut bytes = Vec::new();
        zip.by_name("Hex.app/Contents/MacOS/hex")
            .map_err(broken)?
            .read_to_end(&mut bytes)?;
        let partial = dir.join("hex.parcial");
        fs::write(&partial, bytes)?;
        make_executable(&partial)?;
        fs::rename(partial, dir.join("hex"))?;
        let _ = fs::remove_file(archive);
    }
    #[cfg(unix)]
    if !cfg!(target_os = "macos") {
        make_executable(&dir.join("hex"))?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Divide em trechos curtos, sem partir frases quando possível.
fn split(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut sentence = String::new();
    let mut sentences = Vec::new();
    for (i, word) in words.iter().enumerate() {
        if !sentence.is_empty() {
            sentence.push(' ');
        }
        sentence.push_str(word);
        let end = word
            .trim_end_matches(['"', '”', ')', '\''])
            .ends_with(['.', '!', '?', '…', ';', ':']);
        // Uma frase sem pontuação não pode crescer sem limite.
        let long = sentence.chars().count() > PART
            || (word.ends_with(',') && sentence.chars().count() > PART * 2 / 3);
        if end || long || i + 1 == words.len() {
            sentences.push(std::mem::take(&mut sentence));
        }
    }
    for sentence in sentences {
        match parts.last_mut() {
            Some(last) if last.chars().count() + sentence.chars().count() < PART => {
                last.push(' ');
                last.push_str(&sentence);
            }
            _ => parts.push(sentence),
        }
    }
    parts
}

pub fn client_builder() -> reqwest::ClientBuilder {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    reqwest::Client::builder().user_agent(concat!("VortexStudio/", env!("CARGO_PKG_VERSION")))
}

pub(crate) fn client() -> Result<reqwest::Client> {
    client_builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .or_else(|e| fail("internal", e.to_string()))
}

/// Baixa os arquivos que faltam e confere cada um. Continua downloads parados.
pub async fn download(files: &[Remote], dir: &Path, step: &str, progress: &Progress) -> Result<()> {
    let http = client()?;
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut before = 0;
    for file in files {
        let target = dir.join(file.path);
        // O nome final só existe depois da conferência.
        let done = fs::metadata(&target).is_ok_and(|m| m.len() == file.size);
        if !done {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fetch(&http, file, &target, |now| {
                progress(
                    step,
                    Some(((before + now) * 100 / total.max(1)).min(100) as u8),
                );
            })
            .await?;
        }
        before += file.size;
    }
    Ok(())
}

async fn fetch(
    http: &reqwest::Client,
    file: &Remote,
    target: &Path,
    mut report: impl FnMut(u64),
) -> Result<()> {
    let offline = |e: reqwest::Error| {
        let reason = if e.is_timeout() {
            "a conexão demorou demais"
        } else {
            "sem conexão com o servidor"
        };
        crate::ProductionError::Failed {
            code: "network",
            message: format!(
                "O download parou: {reason}. Tente de novo para continuar de onde parou."
            ),
        }
    };
    let partial = target.with_extension("parcial");
    let mut hasher = Sha256::new();
    let mut size = 0;
    if let Ok(mut old) = fs::File::open(&partial) {
        let mut chunk = vec![0; 1 << 20];
        loop {
            let n = old.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            hasher.update(&chunk[..n]);
            size += n as u64;
        }
    }
    if size > file.size {
        fs::remove_file(&partial)?;
        (hasher, size) = (Sha256::new(), 0);
    }
    if size < file.size {
        let mut request = http.get(file.url);
        if size > 0 {
            request = request.header("range", format!("bytes={size}-"));
        }
        let mut response = request.send().await.map_err(offline)?;
        if !response.status().is_success() {
            return fail(
                "network",
                format!("O servidor recusou o download: {}.", response.status()),
            );
        }
        // O servidor pode ignorar o pedido de continuar e mandar tudo.
        if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            (hasher, size) = (Sha256::new(), 0);
        }
        let mut out = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(size == 0)
            .append(false)
            .open(&partial)?;
        std::io::Seek::seek(&mut out, std::io::SeekFrom::Start(size))?;
        let mut last = u64::MAX;
        while let Some(chunk) = response.chunk().await.map_err(offline)? {
            out.write_all(&chunk)?;
            hasher.update(&chunk);
            size += chunk.len() as u64;
            // Avisa a cada 8 MB, para não inundar a tela.
            if size >> 23 != last {
                last = size >> 23;
                report(size);
            }
        }
        out.sync_all()?;
    }
    if size != file.size || hex(&hasher.finalize()) != file.sha256 {
        fs::remove_file(&partial)?;
        return fail(
            "checksum",
            format!(
                "O arquivo {} veio diferente do esperado e foi descartado.",
                file.path
            ),
        );
    }
    fs::rename(partial, target)?;
    report(file.size);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn long_text_is_split_at_sentences() {
        assert_eq!(split("Oi. Tudo bem?"), ["Oi. Tudo bem?"]);
        assert!(split("   ").is_empty());
        let text = "Uma frase comum de narração, com vírgula. ".repeat(20);
        let parts = split(&text);
        assert!(
            parts.len() > 2
                && parts
                    .iter()
                    .all(|p| p.chars().count() <= PART && p.ends_with('.'))
        );
        assert_eq!(parts.join(" "), text.trim());
        let endless = "palavra ".repeat(200);
        assert!(split(&endless)
            .iter()
            .all(|p| p.chars().count() < PART + 20));
    }

    #[test]
    fn a_crash_is_told_apart_from_an_error() {
        let sox = "SoX could not be found!\n    If you do have SoX, double-check your\n    path variables.\n";
        let (crashed, reason) = why_it_stopped(Some(-1073741819), sox);
        assert!(crashed && reason.contains("memória") && !reason.contains("path"));
        let python =
            format!("{sox}Traceback (most recent call last):\n  File x\nValueError: texto vazio\n");
        assert_eq!(
            why_it_stopped(Some(1), &python),
            (false, "ValueError: texto vazio".into())
        );
    }

    #[test]
    fn the_listener_brings_hex_and_the_parakeet_model() {
        let files = Component::Listener.files();
        assert!(files.iter().any(|file| file.path
            == "support/models/parakeet-tdt-0.6b-v3-Q8_0.gguf"
            && file.size == 739_508_576));
        let expected = if cfg!(target_os = "windows") { 3 } else { 2 };
        if files::hex().is_some() {
            assert_eq!(files.len(), expected);
            assert!(files
                .iter()
                .any(|file| matches!(file.path, "hex" | "hex.zip" | "hex.com")));
        } else {
            assert_eq!(files.len(), 1);
        }
        assert_ne!(
            Component::Listener.version(),
            Component::Kokoro.version(),
            "cada componente tem a sua versão"
        );
    }

    #[tokio::test]
    async fn voices_outside_the_folder_are_refused() {
        let tmp = tempfile::TempDir::new().unwrap();
        let n = Narrator::new(tmp.path().into());
        assert!(n.sample("../../segredo", tmp.path()).is_err());
        assert!(n.delete_voice("../x").is_err());
        assert!(n.sample("serena", tmp.path()).is_ok());
        // Sete vozes no Voicebox, as mesmas no Qwen três do Kokoro e três do Piper.
        assert_eq!(n.status().voices.len(), 20);
        assert_eq!(n.status().voices[0].engine, "voicebox");
        let progress: Progress = Arc::new(|_, _| {});
        let line = |t: &str| Line {
            text: t.into(),
            output: tmp.path().join("a.wav"),
            take: 0,
        };
        let e = n
            .speak(Component::Kokoro, "pm_alex", &[line("oi")], &progress)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("não está instalada"));
        assert!(n.install(Component::Designer, &progress).await.is_err());
    }

    /// Servidor de um arquivo só, que atende `connections` pedidos.
    fn serve(body: &'static [u8], connections: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/f", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().take(connections) {
                let mut stream = stream.unwrap();
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                let start = request
                    .split("range: bytes=")
                    .nth(1)
                    .and_then(|r| r.split('-').next()?.parse::<usize>().ok());
                let status = if start.is_some() {
                    "206 Partial Content"
                } else {
                    "200 OK"
                };
                let rest = &body[start.unwrap_or(0)..];
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    rest.len()
                )
                .unwrap();
                stream.write_all(rest).unwrap();
            }
        });
        url
    }

    #[tokio::test]
    async fn downloads_resume_and_are_verified() {
        let tmp = tempfile::TempDir::new().unwrap();
        let body: &[u8] = b"conteudo do modelo";
        let url: &'static str = serve(body, 2).leak();
        let good: &'static str = hex(&Sha256::digest(body)).leak();
        let remote = |sha256| Remote {
            path: "sub/m.bin",
            url,
            size: body.len() as u64,
            sha256,
        };
        let progress: Progress = Arc::new(|_, _| {});
        fs::create_dir_all(tmp.path().join("sub")).unwrap();
        fs::write(tmp.path().join("sub/m.parcial"), &body[..5]).unwrap();
        download(&[remote(good)], tmp.path(), "x", &progress)
            .await
            .unwrap();
        assert_eq!(fs::read(tmp.path().join("sub/m.bin")).unwrap(), body);
        // Já baixado: não usa a rede.
        download(&[remote(good)], tmp.path(), "x", &progress)
            .await
            .unwrap();

        fs::remove_file(tmp.path().join("sub/m.bin")).unwrap();
        let e = download(&[remote("00")], tmp.path(), "x", &progress)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "checksum");
        assert!(
            !tmp.path().join("sub/m.bin").exists() && !tmp.path().join("sub/m.parcial").exists()
        );
    }
}
