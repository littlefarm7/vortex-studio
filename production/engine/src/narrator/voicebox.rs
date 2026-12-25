//! Voicebox como narrador principal: um estúdio de voz de código aberto (MIT).
//!
//! O Vortex instala o servidor dele em um ambiente próprio, na versão testada, e o
//! abre só enquanto há fala para gerar. Nada é copiado para cá: a conversa é por HTTP
//! neste computador, sem internet. Cada voz tem um áudio de referência, criado por
//! descrição, e o Chatterbox a repete igual em todas as cenas e em 23 línguas.

use super::{client_builder, missing_voice, Component, Line, Narrator};
use crate::{fail, Progress, Result};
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

const START: &str = include_str!("../../../narrator/voicebox.py");
pub(super) const FOLDER: &str = "voicebox";
/// Pasta dos modelos, no formato que o Voicebox espera.
const MODELS: &str = "modelos";
const CHATTERBOX: (&str, &str) = (
    "models--ResembleAI--chatterbox",
    "5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18",
);
const DESIGN: (&str, &str) = (
    "models--Qwen--Qwen3-TTS-12Hz-1.7B-VoiceDesign",
    "5ecdb67327fd37bb2e042aab12ff7391903235d3",
);
/// A primeira abertura prepara as bibliotecas e demora mais.
const OPENING: Duration = Duration::from_secs(600);
/// Uma fala, sem placa de vídeo, em um computador lento.
const SPEAKING: Duration = Duration::from_secs(3600);
/// Sem uso por este tempo, fecha e devolve cerca de 5 GB de memória.
const IDLE: Duration = Duration::from_secs(300);

struct Server {
    dir: PathBuf,
    url: String,
    task: AbortHandle,
    used: Instant,
    /// Trabalhos em andamento.
    busy: usize,
    /// Preenchido quando o servidor termina: o motivo.
    ended: Arc<Mutex<Option<String>>>,
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);
/// Um só pedido abre o servidor. Os outros esperam por ele.
static OPEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn server() -> MutexGuard<'static, Option<Server>> {
    SERVER.lock().unwrap_or_else(|e| e.into_inner())
}

fn close() {
    if let Some(server) = server().take() {
        // Descartar a tarefa encerra o programa e os filhos dele.
        server.task.abort();
    }
}

/// Mantém o servidor aberto durante um trabalho. Se o trabalho for cancelado no meio,
/// fecha o servidor: ele continuaria gerando a fala sozinho.
struct Using {
    finished: bool,
}

impl Using {
    fn new() -> Self {
        if let Some(server) = server().as_mut() {
            server.busy += 1;
        }
        Self { finished: false }
    }

    fn done(mut self) {
        self.finished = true;
    }
}

impl Drop for Using {
    fn drop(&mut self) {
        if let Some(server) = server().as_mut() {
            server.busy = server.busy.saturating_sub(1);
            server.used = Instant::now();
        }
        if !self.finished {
            close();
        }
    }
}

fn why(ended: &str) -> String {
    let error = ended.lines().rev().map(str::trim).find(|l| {
        let name = l.split(':').next().unwrap_or_default();
        l.contains(": ") && !name.contains(' ') && name.ends_with("Error")
    });
    match error {
        Some(error) => error.chars().take(300).collect(),
        None => "Pode ter faltado memória: feche outros programas ou use a voz Kokoro.".into(),
    }
}

/// Língua para o Voicebox, a partir do idioma escrito na identidade do canal.
pub(super) fn language(text: &str) -> &'static str {
    let text = text.to_lowercase();
    const NAMES: &[(&str, &str)] = &[
        ("portug", "pt"),
        ("ingl", "en"),
        ("engl", "en"),
        ("espan", "es"),
        ("españ", "es"),
        ("spani", "es"),
        ("franc", "fr"),
        ("franç", "fr"),
        ("frenc", "fr"),
        ("ital", "it"),
        ("alem", "de"),
        ("germ", "de"),
        ("deut", "de"),
        ("japon", "ja"),
        ("japan", "ja"),
        ("chin", "zh"),
        ("mandar", "zh"),
        ("corean", "ko"),
        ("korean", "ko"),
        ("russ", "ru"),
        ("árab", "ar"),
        ("arab", "ar"),
        ("hindi", "hi"),
        ("polon", "pl"),
        ("polis", "pl"),
        ("turc", "tr"),
        ("turk", "tr"),
        ("holand", "nl"),
        ("neerl", "nl"),
        ("dutch", "nl"),
        ("suec", "sv"),
        ("swed", "sv"),
        ("norueg", "no"),
        ("norw", "no"),
        ("dinam", "da"),
        ("danis", "da"),
        ("finland", "fi"),
        ("finnis", "fi"),
        ("greg", "el"),
        ("greek", "el"),
        ("hebr", "he"),
        ("mala", "ms"),
        ("suaí", "sw"),
        ("swah", "sw"),
    ];
    NAMES
        .iter()
        .find(|(name, _)| text.contains(name))
        .map_or("pt", |(_, code)| code)
}

/// Extrai só o servidor do pacote de código do Voicebox.
pub(super) fn unpack(dir: &Path) -> Result<()> {
    let broken = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
    let mut zip = zip::ZipArchive::new(fs::File::open(dir.join("codigo.zip"))?).map_err(broken)?;
    let app = dir.join("app");
    if app.exists() {
        fs::remove_dir_all(&app)?;
    }
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(broken)?;
        // "voicebox-0.7.3/backend/...": caminhos que saiam da pasta são recusados.
        let Some(path) = file.enclosed_name() else {
            continue;
        };
        let inside: PathBuf = path.components().skip(1).collect();
        if !inside.starts_with("backend") || file.is_dir() {
            continue;
        }
        let target = app.join(inside);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        std::io::copy(&mut file, &mut fs::File::create(target)?)?;
    }
    point(dir, CHATTERBOX)
}

/// Diz ao Voicebox qual versão do modelo está na pasta.
fn point(dir: &Path, (name, version): (&str, &str)) -> Result<()> {
    let refs = dir.join(MODELS).join(name).join("refs");
    fs::create_dir_all(&refs)?;
    fs::write(refs.join("main"), version)?;
    Ok(())
}

struct Api {
    http: reqwest::Client,
    url: String,
}

impl Api {
    fn new(url: String) -> Result<Self> {
        let http = client_builder()
            // Um proxy do sistema receberia os pedidos feitos a este computador.
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(120))
            .build()
            .or_else(|e| fail("internal", e.to_string()))?;
        Ok(Self { http, url })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Vec<u8>> {
        let gone = "O Voicebox parou de responder.";
        let Ok(answer) = request.send().await else {
            return fail("voicebox_gone", gone);
        };
        let ok = answer.status().is_success();
        let Ok(bytes) = answer.bytes().await else {
            return fail("voicebox_gone", gone);
        };
        if !ok {
            let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let text = value["detail"].as_str().unwrap_or("sem detalhes");
            let text: String = text.chars().take(300).collect();
            return fail("voice", format!("Voicebox: {text}"));
        }
        Ok(bytes.to_vec())
    }

    async fn get(&self, path: &str) -> Result<Value> {
        let bytes = self
            .send(self.http.get(format!("{}{path}", self.url)))
            .await?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    async fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let request = self
            .http
            .post(format!("{}{path}", self.url))
            .header("content-type", "application/json")
            .body(body.to_string());
        Ok(serde_json::from_slice(&self.send(request).await?).unwrap_or_default())
    }

    async fn delete(&self, path: &str) {
        // Só limpeza: uma falha aqui não atrapalha a fala.
        let _ = self
            .send(self.http.delete(format!("{}{path}", self.url)))
            .await;
    }

    /// Perfil da voz, com o áudio de referência. Criado uma vez.
    async fn profile(&self, voice: &str, sample: &Path, text: &str) -> Result<String> {
        let name = format!("vortex-{voice}");
        let known = self.get("/profiles").await?;
        for p in known.as_array().into_iter().flatten() {
            if let (true, Some(id)) = (p["name"] == name.as_str(), p["id"].as_str()) {
                if p["sample_count"].as_u64() > Some(0) {
                    return Ok(id.into());
                }
                self.delete(&format!("/profiles/{id}")).await;
            }
        }
        let made = self
            .post(
                "/profiles",
                &json!({ "name": name, "language": "pt", "voice_type": "cloned", "default_engine": "chatterbox" }),
            )
            .await?;
        let Some(id) = made["id"].as_str() else {
            return fail("voice", "O Voicebox não criou a voz.");
        };
        let mark = format!("vortex{}", uuid::Uuid::new_v4().simple());
        let extension = sample.extension().unwrap_or_default().to_string_lossy();
        let mut body = format!(
            "--{mark}\r\ncontent-disposition: form-data; name=\"reference_text\"\r\n\r\n{text}\r\n\
--{mark}\r\ncontent-disposition: form-data; name=\"file\"; filename=\"voz.{extension}\"\r\n\
content-type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend(fs::read(sample)?);
        body.extend(format!("\r\n--{mark}--\r\n").into_bytes());
        let request = self
            .http
            .post(format!("{}/profiles/{id}/samples", self.url))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={mark}"),
            )
            .body(body);
        self.send(request).await?;
        Ok(id.into())
    }

    /// Gera uma fala e devolve o WAV.
    async fn speak(&self, request: Value) -> Result<Vec<u8>> {
        let made = self.post("/generate", &request).await?;
        let Some(id) = made["id"].as_str() else {
            return fail("voice", "O Voicebox não aceitou a fala.");
        };
        let started = Instant::now();
        loop {
            let now = self.get(&format!("/history/{id}")).await?;
            match now["status"].as_str().unwrap_or("completed") {
                "completed" => break,
                "failed" | "error" | "cancelled" => {
                    let reason = now["error"].as_str().unwrap_or("sem detalhes");
                    let reason: String = reason.chars().take(300).collect();
                    return fail("voice", format!("O Voicebox não gerou a fala: {reason}"));
                }
                _ if started.elapsed() > SPEAKING => {
                    return fail("voice", "O Voicebox demorou demais em uma fala.")
                }
                _ => tokio::time::sleep(Duration::from_millis(400)).await,
            }
        }
        let wav = self
            .send(self.http.get(format!("{}/audio/{id}", self.url)))
            .await?;
        self.delete(&format!("/history/{id}")).await;
        if !wav.starts_with(b"RIFF") {
            return fail("voice", "O Voicebox devolveu um áudio inválido.");
        }
        Ok(wav)
    }
}

impl Narrator {
    /// Endereço do servidor pronto. Abre, se estiver fechado.
    async fn open_voicebox(&self, progress: &Progress) -> Result<Api> {
        if !self.ready(Component::Voicebox) {
            return fail(
                "voice",
                "O Voicebox não está instalado. Instale-o em Configurações.",
            );
        }
        let _one = OPEN.lock().await;
        let same = server()
            .as_ref()
            .filter(|s| s.dir == self.dir && !s.task.is_finished())
            .map(|s| s.url.clone());
        if let Some(url) = same {
            return Api::new(url);
        }
        close();
        progress("Abrindo o Voicebox", None);
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let url = format!("http://127.0.0.1:{port}");
        let dir = self.dir.join(FOLDER);
        let data = dir.join("dados");
        fs::create_dir_all(&data)?;
        let start = dir.join("abrir.py");
        fs::write(&start, START)?;
        let path = |p: &Path| p.display().to_string();
        let spec = CommandSpec {
            program: path(&self.python(Component::Voicebox)),
            args: [
                &path(&start),
                // Se o Vortex cair, o servidor termina junto.
                &std::process::id().to_string(),
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--data-dir",
                &path(&data),
            ]
            .map(String::from)
            .to_vec(),
            cwd: dir.join("app"),
            env: vec![
                ("VOICEBOX_MODELS_DIR", path(&dir.join(MODELS))),
                // Só o que foi baixado e conferido na instalação.
                ("HF_HUB_OFFLINE", "1".into()),
                ("PYTHONUTF8", "1".into()),
            ],
            timeout: Duration::from_secs(24 * 3600),
        };
        let ended = Arc::new(Mutex::new(None));
        let note = ended.clone();
        let task = tokio::spawn(async move {
            let text = match run(spec).await {
                Ok(out) => format!("{}\n{}", out.stdout, out.stderr),
                Err(e) => format!("Error: {e}"),
            };
            *note.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
        });
        *server() = Some(Server {
            dir: self.dir.clone(),
            url: url.clone(),
            task: task.abort_handle(),
            used: Instant::now(),
            busy: 0,
            ended: ended.clone(),
        });
        tokio::spawn(rest(url.clone()));
        let api = Api::new(url)?;
        let started = Instant::now();
        loop {
            if api.get("/health").await.is_ok() {
                return Ok(api);
            }
            let reason = ended.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if reason.is_some() || started.elapsed() > OPENING {
                close();
                let reason = why(&reason.unwrap_or_default());
                return fail("voice", format!("O Voicebox não abriu. {reason}"));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    pub(super) async fn speak_voicebox(
        &self,
        voice: &str,
        lines: &[Line],
        progress: &Progress,
    ) -> Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let tmp = tempfile::TempDir::new()?;
        let (sample, text) = self.sample(voice, tmp.path())?;
        if !sample.is_file() {
            return missing_voice();
        }
        let mut api = self.open_voicebox(progress).await?;
        let mut using = Using::new();
        let mut profile = api.profile(voice, &sample, text).await?;
        let total = lines.len();
        let mut again = true;
        for (i, line) in lines.iter().enumerate() {
            progress(
                &format!("Voicebox: fala {} de {total}", i + 1),
                Some((i * 100 / total) as u8),
            );
            let wav = loop {
                let request = json!({
                    "profile_id": profile,
                    "text": line.text,
                    "language": self.language,
                    "engine": "chatterbox",
                    "seed": 7 + line.take,
                });
                match api.speak(request).await {
                    // Uma queda costuma ser falta de memória no momento: tenta uma vez mais.
                    Err(e) if e.code() == "voicebox_gone" && again => {
                        again = false;
                        let reason = server()
                            .as_ref()
                            .and_then(|s| s.ended.lock().ok()?.clone())
                            .map(|text| why(&text))
                            .unwrap_or_default();
                        progress(
                            &format!("O Voicebox parou. Tentando de novo. {reason}"),
                            None,
                        );
                        close();
                        api = self.open_voicebox(progress).await?;
                        // Solta o antigo antes: a conta é do servidor novo.
                        using.done();
                        using = Using::new();
                        profile = api.profile(voice, &sample, text).await?;
                    }
                    done => break done?,
                }
            };
            // Um arquivo pela metade não pode passar por fala pronta.
            let partial = line.output.with_extension("parcial");
            fs::write(&partial, wav)?;
            fs::rename(partial, &line.output)?;
        }
        using.done();
        Ok(())
    }

    /// Cria uma voz por descrição e grava a referência dela em `output`.
    pub(super) async fn design_voicebox(
        &self,
        text: &str,
        description: &str,
        seed: u32,
        output: &Path,
        progress: &Progress,
    ) -> Result<()> {
        // Dois modelos grandes juntos não cabem em 16 GB.
        close();
        let dir = self.dir.join(FOLDER);
        let snapshot = dir
            .join(MODELS)
            .join(DESIGN.0)
            .join("snapshots")
            .join(DESIGN.1);
        for file in Component::Designer.files() {
            let target = snapshot.join(file.path);
            if !target.is_file() {
                fs::create_dir_all(target.parent().unwrap_or(&snapshot))?;
                let from = self.dir.join(Component::Designer.folder()).join(file.path);
                // O mesmo arquivo nos dois lugares, sem ocupar o dobro.
                if fs::hard_link(&from, &target).is_err() {
                    fs::copy(&from, &target)?;
                }
            }
        }
        point(&dir, DESIGN)?;
        let api = self.open_voicebox(progress).await?;
        // Ao sair, com ou sem erro, fecha e libera a memória.
        let _using = Using::new();
        progress("Criando a voz", None);
        let made = api
            .post(
                "/profiles",
                &json!({
                    "name": format!("vortex-nova-{}", uuid::Uuid::new_v4().simple()),
                    "language": "pt",
                    "voice_type": "designed",
                    "design_prompt": description,
                    "default_engine": "qwen_voice_design",
                }),
            )
            .await?;
        let id = made["id"].as_str().unwrap_or_default().to_string();
        let wav = api
            .speak(json!({
                "profile_id": id,
                "text": text,
                "language": "pt",
                "engine": "qwen_voice_design",
                "model_size": "1.7B",
                "seed": seed,
            }))
            .await?;
        api.delete(&format!("/profiles/{id}")).await;
        fs::write(output, wav)?;
        Ok(())
    }

    /// Fecha o servidor antes de mexer nos arquivos dele.
    pub(super) fn close_voicebox(&self) {
        close();
    }
}

/// Fecha o servidor de `url` depois de um tempo sem uso.
async fn rest(url: String) {
    loop {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let idle = match server().as_ref() {
            Some(s) if s.url == url => s.busy == 0 && s.used.elapsed() > IDLE,
            _ => return,
        };
        if idle {
            return close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_language_is_understood() {
        for (text, code) in [
            ("Português (Brasil)", "pt"),
            ("", "pt"),
            ("Inglês", "en"),
            ("English (US)", "en"),
            ("Español", "es"),
            ("francês", "fr"),
            ("Alemão", "de"),
            ("Japonês", "ja"),
        ] {
            assert_eq!(language(text), code, "{text}");
        }
    }

    #[test]
    fn reasons_are_short_and_useful() {
        assert_eq!(
            why("INFO: x\nModuleNotFoundError: No module named 'y'\n"),
            "ModuleNotFoundError: No module named 'y'"
        );
        assert!(why("Killed").contains("memória"));
    }

    #[test]
    fn only_the_server_is_unpacked() {
        let tmp = tempfile::TempDir::new().unwrap();
        let mut zip = zip::ZipWriter::new(fs::File::create(tmp.path().join("codigo.zip")).unwrap());
        for name in [
            "voicebox-0.7.3/backend/server.py",
            "voicebox-0.7.3/app/x.ts",
            "voicebox-0.7.3/../../fora.py",
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, b"x").unwrap();
        }
        zip.finish().unwrap();
        unpack(tmp.path()).unwrap();
        assert!(tmp.path().join("app/backend/server.py").is_file());
        assert!(!tmp.path().join("app/app").exists());
        assert!(!tmp.path().parent().unwrap().join("fora.py").exists());
    }

    #[tokio::test]
    async fn missing_install_is_explained() {
        let tmp = tempfile::TempDir::new().unwrap();
        let n = Narrator::new(tmp.path().into());
        let progress: Progress = Arc::new(|_, _| {});
        let line = Line {
            text: "oi".into(),
            output: tmp.path().join("a.wav"),
            take: 0,
        };
        let e = n
            .speak_voicebox("narrador", &[line], &progress)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("não está instalado"), "{e}");
    }
}
