//! VoiceStudio como narrador: um aplicativo à parte, instalado pelo usuário.
//!
//! O VoiceStudio tem licença AGPL. Nada dele é copiado para cá: a conversa é por
//! HTTP com o servidor que ele abre neste computador. O texto não sai da máquina,
//! e as vozes, os modelos e as licenças são administrados lá.

use super::{client_builder, Line, Narrator};
use crate::{fail, Progress, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use vortex_native_tools::{find_program, run, CommandSpec};

const DEFAULT: &str = "http://127.0.0.1:3900";
/// O primeiro uso de um motor baixa o modelo dele.
const PATIENCE: Duration = Duration::from_secs(3600);
/// Limite da API por pedido, com folga.
const MAX_TEXT: usize = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceStudioState {
    Running,
    /// Aberto, mas ainda carregando.
    Starting,
    /// Instalado e fechado.
    Stopped,
    /// Não encontrado. Pode estar instalado sem o comando de terminal.
    Absent,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceStudioVoice {
    /// `motor|voz`, como a voz é gravada nas configurações.
    pub id: String,
    pub name: String,
    pub engine_name: String,
    /// O modelo proíbe uso comercial, segundo a licença dele.
    pub non_commercial: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceStudioStatus {
    pub state: VoiceStudioState,
    pub version: Option<String>,
    pub voices: Vec<VoiceStudioVoice>,
}

/// Modelos cuja licença só permite uso não comercial, conforme o inventário do
/// próprio VoiceStudio (backend/config/model_licenses.json).
fn non_commercial(engine: &str) -> bool {
    engine.starts_with("omnivoice") || engine == "audiocpp"
}

/// Pasta em que o VoiceStudio publica o endereço do servidor dele.
fn user_data() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if let Some(dir) = var("VOICESTUDIO_USER_DATA") {
        return Some(dir);
    }
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(base.join("VoiceStudio"))
}

/// Só aceita um endereço deste computador: o roteiro não pode sair por engano.
fn local(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    let here = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    (parsed.scheme() == "http" && here).then(|| {
        format!(
            "http://{host}:{}",
            parsed.port_or_known_default().unwrap_or(80)
        )
    })
}

fn published() -> Option<String> {
    let record = fs::read(user_data()?.join("backend.json")).ok()?;
    let record: Value = serde_json::from_slice(&record).ok()?;
    if record["remote"] == true {
        return None;
    }
    local(record["url"].as_str()?)
}

/// Motivo de uma recusa, em palavras que o usuário possa usar.
fn reason(body: &[u8]) -> String {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = &value["error"];
    if error["code"] == "model_licence_required" {
        return "O modelo dessa voz tem uma licença que você ainda não aceitou. Abra o VoiceStudio, \
em Model Catalogue, leia a licença e aceite, ou escolha outra voz."
            .into();
    }
    let text = [&error["message"], &value["detail"], &value["label"]]
        .into_iter()
        .find_map(Value::as_str)
        .unwrap_or("sem detalhes");
    text.chars().take(400).collect()
}

/// Vozes que falam português: prontas de cada motor e as criadas pelo usuário.
fn voices(engines: &Value, abilities: &Value, profiles: &Value) -> Vec<VoiceStudioVoice> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    for engine in list(&engines["backends"]) {
        let Some(id) = engine["id"].as_str() else {
            continue;
        };
        let speaks = list(&abilities["tts_engines"][id]["languages"])
            .iter()
            .any(|l| l == "pt" || l == "multi");
        // O motor isolado repete o OmniVoice.
        if engine["available"] != true || !speaks || id == "omnivoice-subprocess" {
            continue;
        }
        // "MOSS-TTS-Nano (20 langs, CPU...)": os detalhes não cabem na lista.
        let full = engine["display_name"].as_str().unwrap_or(id);
        let name = match full.split(" (").next().unwrap_or(full) {
            "VoiceStudio" => "OmniVoice",
            name => name,
        };
        let mut add = |voice: &str, label: &str| {
            out.push(VoiceStudioVoice {
                id: format!("{id}|{voice}"),
                name: label.into(),
                engine_name: name.into(),
                non_commercial: non_commercial(id),
            });
        };
        if engine["supports_cloning"] != false {
            for profile in list(&profiles["voices"]) {
                if let ("profile", Some(voice), Some(label)) = (
                    profile["type"].as_str().unwrap_or_default(),
                    profile["voice_id"].as_str(),
                    profile["name"].as_str(),
                ) {
                    add(voice, label);
                }
            }
        }
        for preset in list(&engine["preset_voices"]) {
            // No Kokoro do Mac, a primeira letra é o idioma da voz.
            let foreign = id == "mlx-audio" && !preset.as_str().is_some_and(|p| p.starts_with('p'));
            if let (Some(voice), false) = (preset.as_str(), foreign) {
                add(voice, voice);
            }
        }
    }
    out
}

impl Narrator {
    /// Endereço fixo do VoiceStudio, para testes. Precisa ser deste computador.
    pub fn with_voicestudio(mut self, url: &str) -> Self {
        self.voicestudio = local(url);
        self
    }

    async fn get(&self, http: &reqwest::Client, url: String) -> Option<(u16, Value)> {
        let answer = http
            .get(url)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .ok()?;
        let status = answer.status().as_u16();
        let body = answer.bytes().await.ok()?;
        Some((status, serde_json::from_slice(&body).ok()?))
    }

    /// Endereço do servidor aberto e a resposta dele. Outro programa pode estar
    /// usando a mesma porta: a resposta precisa ter a forma da do VoiceStudio.
    async fn find(&self, http: &reqwest::Client) -> Option<(String, Value)> {
        let candidates = match &self.voicestudio {
            Some(url) => vec![url.clone()],
            None => published().into_iter().chain([DEFAULT.into()]).collect(),
        };
        for url in candidates {
            if let Some((_, health)) = self.get(http, format!("{url}/health")).await {
                if health["version"].is_string() && health["status"].is_string() {
                    return Some((url, health));
                }
            }
        }
        None
    }

    pub async fn voicestudio_status(&self) -> Result<VoiceStudioStatus> {
        let http = local_client()?;
        let status = |state, version| VoiceStudioStatus {
            state,
            version,
            voices: vec![],
        };
        let Some((url, health)) = self.find(&http).await else {
            let installed = self.voicestudio.is_none() && find_program("voicestudio").is_some();
            return Ok(status(
                if installed {
                    VoiceStudioState::Stopped
                } else {
                    VoiceStudioState::Absent
                },
                None,
            ));
        };
        let version = health["version"].as_str().map(String::from);
        if health["status"] != "ok" {
            return Ok(status(VoiceStudioState::Starting, version));
        }
        let get = |path: &str| self.get(&http, format!("{url}{path}"));
        let (engines, abilities, profiles) = tokio::join!(
            get("/engines/tts"),
            get("/v1/audio/capabilities"),
            get("/v1/audio/voices")
        );
        let value = |found: Option<(u16, Value)>| found.map(|(_, v)| v).unwrap_or_default();
        Ok(VoiceStudioStatus {
            voices: voices(&value(engines), &value(abilities), &value(profiles)),
            ..status(VoiceStudioState::Running, version)
        })
    }

    /// Endereço do servidor pronto. Se o VoiceStudio estiver fechado, abre em
    /// segundo plano pelo comando que ele instala.
    pub async fn open_voicestudio(&self, progress: &Progress) -> Result<String> {
        let http = local_client()?;
        if self.find(&http).await.is_none() {
            let program = find_program("voicestudio").filter(|_| self.voicestudio.is_none());
            let Some(program) = program else {
                return fail(
                    "voice",
                    "O VoiceStudio não está aberto. Abra-o e tente de novo, ou escolha outro narrador em Configurações.",
                );
            };
            progress("Abrindo o VoiceStudio", None);
            // Um comando que consulta o servidor abre o aplicativo sem janela e espera.
            let done = run(CommandSpec {
                program: program.display().to_string(),
                args: ["voices", "list", "--json"].map(String::from).to_vec(),
                cwd: std::env::temp_dir(),
                env: vec![],
                timeout: Duration::from_secs(660),
            })
            .await?;
            if done.exit_code != Some(0) {
                let why = done.stderr.lines().rfind(|l| l.starts_with('{'));
                let why = why.map_or("Abra-o para ver o motivo.".into(), |l| reason(l.as_bytes()));
                return fail("voice", format!("O VoiceStudio não abriu. {why}"));
            }
        }
        let started = Instant::now();
        loop {
            match self.find(&http).await {
                Some((url, health)) if health["status"] == "ok" => return Ok(url),
                Some(_) if started.elapsed() < Duration::from_secs(600) => {
                    progress("Esperando o VoiceStudio carregar", None);
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
                _ => {
                    return fail(
                        "voice",
                        "O VoiceStudio não respondeu. Abra-o e tente de novo.",
                    )
                }
            }
        }
    }

    pub(super) async fn speak_voicestudio(
        &self,
        voice: &str,
        lines: &[Line],
        progress: &Progress,
    ) -> Result<()> {
        let Some((engine, voice)) = voice.split_once('|') else {
            return super::missing_voice();
        };
        if lines.is_empty() {
            return Ok(());
        }
        let url = self.open_voicestudio(progress).await?;
        let http = local_client()?;
        let total = lines.len();
        for (i, line) in lines.iter().enumerate() {
            let percent = (i * 100 / total) as u8;
            progress(
                &format!("VoiceStudio: fala {} de {total}", i + 1),
                Some(percent),
            );
            if line.text.chars().count() > MAX_TEXT {
                return fail(
                    "voice",
                    "Uma cena tem narração longa demais para o VoiceStudio. Divida a cena em duas.",
                );
            }
            let mut request = json!({
                "model": engine,
                "voice": voice,
                "input": line.text,
                "language": "pt",
                "response_format": "wav",
            });
            // A primeira tentativa respeita a semente guardada na voz.
            if line.take > 0 {
                request["seed"] = line.take.into();
            }
            let answer = http
                .post(format!("{url}/v1/audio/speech"))
                .header("content-type", "application/json")
                .timeout(PATIENCE)
                .body(request.to_string())
                .send()
                .await;
            let answer = match answer {
                Ok(answer) => answer,
                Err(e) => return fail("voice", format!("O VoiceStudio parou de responder: {e}")),
            };
            let ok = answer.status().is_success();
            let Ok(bytes) = answer.bytes().await else {
                return fail("voice", "O VoiceStudio parou no meio de uma fala.");
            };
            if !ok || !bytes.starts_with(b"RIFF") {
                return fail("voice", format!("VoiceStudio: {}", reason(&bytes)));
            }
            // Um arquivo pela metade não pode passar por fala pronta.
            let partial = line.output.with_extension("parcial");
            fs::write(&partial, bytes)?;
            fs::rename(partial, &line.output)?;
        }
        Ok(())
    }
}

/// Sem proxy: um proxy do sistema receberia os pedidos feitos a este computador.
fn local_client() -> Result<reqwest::Client> {
    client_builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .build()
        .or_else(|e| fail("internal", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    /// Responde como o VoiceStudio 0.6.3. Guarda os pedidos de fala.
    fn server() -> (String, Arc<Mutex<Vec<Value>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(vec![]));
        let log = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut data = vec![];
                let mut buf = [0; 4096];
                let (head, body) = loop {
                    let n = stream.read(&mut buf).unwrap();
                    data.extend(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length: ")?
                                .parse()
                                .ok()
                        })
                        .unwrap_or(0);
                    if body.len() >= length {
                        break (head.to_string(), body.to_string());
                    }
                };
                let path = head.split(' ').nth(1).unwrap();
                let (status, answer) = match path {
                    "/health" => (200, json!({"status": "ok", "device": "cpu", "engine": "omnivoice", "version": "0.6.3"}).to_string()),
                    "/engines/tts" => (200, json!({"active": "omnivoice", "backends": [
                        {"id": "omnivoice", "display_name": "VoiceStudio (k2-fsa/OmniVoice, 600+ languages)", "available": true, "supports_cloning": true, "preset_voices": []},
                        {"id": "kittentts", "display_name": "KittenTTS (English)", "available": true, "supports_cloning": false, "preset_voices": ["expr-voice-2-m"]},
                        {"id": "supertonic3", "display_name": "Supertonic-3 (31 langs)", "available": true, "supports_cloning": false, "preset_voices": ["M1", "F3"]},
                        {"id": "voxcpm2", "display_name": "VoxCPM2", "available": false, "supports_cloning": true, "preset_voices": []}
                    ]}).to_string()),
                    "/v1/audio/capabilities" => (200, json!({"tts_engines": {"omnivoice": {"languages": ["multi"]}, "kittentts": {"languages": ["en"]}, "supertonic3": {"languages": ["multi"]}, "voxcpm2": {"languages": ["pt"]}}}).to_string()),
                    "/v1/audio/voices" => (200, json!({"voices": [
                        {"voice_id": "alloy", "name": "Alloy", "type": "openai_alias"},
                        {"voice_id": "ab12", "name": "Minha voz", "type": "profile"}
                    ]}).to_string()),
                    _ => {
                        let request: Value = serde_json::from_str(&body).unwrap();
                        let free = request["model"] != "omnivoice";
                        log.lock().unwrap().push(request);
                        if free {
                            (200, "RIFF0000WAVE".into())
                        } else {
                            (403, json!({"error": {"message": "Licence not accepted", "code": "model_licence_required"}}).to_string())
                        }
                    }
                };
                write!(stream, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            }
        });
        (url, asked)
    }

    #[tokio::test]
    async fn lists_portuguese_voices_and_speaks() {
        let (url, asked) = server();
        let tmp = tempfile::TempDir::new().unwrap();
        let n = Narrator::new(tmp.path().into()).with_voicestudio(&url);
        let status = n.voicestudio_status().await.unwrap();
        assert_eq!(status.state, VoiceStudioState::Running);
        let found: Vec<_> = status
            .voices
            .iter()
            .map(|v| (v.id.as_str(), v.engine_name.as_str(), v.non_commercial))
            .collect();
        assert_eq!(
            found,
            [
                ("omnivoice|ab12", "OmniVoice", true),
                ("supertonic3|M1", "Supertonic-3", false),
                ("supertonic3|F3", "Supertonic-3", false)
            ]
        );

        let progress: Progress = Arc::new(|_, _| {});
        let line = |take| Line {
            text: "Olá, mundo.".into(),
            output: tmp.path().join(format!("{take}.wav")),
            take,
        };
        n.speak_voicestudio("supertonic3|M1", &[line(0), line(2)], &progress)
            .await
            .unwrap();
        assert!(tmp.path().join("0.wav").is_file() && tmp.path().join("2.wav").is_file());
        {
            let asked = asked.lock().unwrap();
            assert_eq!(asked[0]["voice"], "M1");
            assert_eq!(asked[0]["language"], "pt");
            assert!(asked[0]["seed"].is_null() && asked[1]["seed"] == 2);
        }
        let e = n
            .speak_voicestudio("omnivoice|ab12", &[line(3)], &progress)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("licença"), "{e}");
        assert!(!tmp.path().join("3.wav").exists());
        assert!(n
            .speak_voicestudio("", &[line(4)], &progress)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn closed_or_remote_server_is_explained() {
        assert_eq!(
            local("http://127.0.0.1:3901/x").unwrap(),
            "http://127.0.0.1:3901"
        );
        assert!(local("http://192.168.0.9:3900").is_none());
        assert!(local("https://127.0.0.1").is_none());
        let free = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let n = Narrator::new("x".into()).with_voicestudio(&format!("http://{free}"));
        let status = n.voicestudio_status().await.unwrap();
        assert_eq!(status.state, VoiceStudioState::Absent);
        let progress: Progress = Arc::new(|_, _| {});
        let e = n.open_voicestudio(&progress).await.unwrap_err();
        assert!(e.to_string().contains("não está aberto"));
    }
}
