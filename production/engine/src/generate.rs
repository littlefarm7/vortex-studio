//! Imagens e vídeos gerados por IA, com o Muse, da Meta. Opcional.
//!
//! Dois caminhos oficiais:
//! - **Muse Code**, o programa da Meta, com a assinatura do usuário. O login é dele;
//!   aqui só se pede uma geração, pelo modo que a Meta oferece para outros programas.
//! - **Meta Model API**, com chave e cobrança por uso.
//!
//! O arquivo vira material do canal, em `Assets/`, e entra nas cenas como outro qualquer.

use crate::{assets, audio, fail, narrator::client_builder, Progress, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use vortex_native_tools::{find_program, run, CommandSpec, Workspace};
use vortex_storage::{folder_name, Format};

const API: &str = "https://api.meta.ai/v1";
const IMAGE_MODEL: &str = "muse-image-2.0";
const VIDEO_MODEL: &str = "muse-video-2.0";
/// Preços da Meta em dezembro de 2026, em centavos de dólar.
const IMAGE_CENTS: f64 = 1.0;
const SECOND_CENTS: f64 = 8.0;
/// Uma geração costuma levar de um a quatro minutos.
const PATIENCE: Duration = Duration::from_secs(40 * 60);
/// Limite da API para um pedido com arquivos dentro.
const MAX_INLINE: u64 = 48 * 1024 * 1024;
const RECORD: &str = "Assets/gerados.json";
const PENDING: &str = "Assets/.gerando";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Clone)]
pub enum Source {
    /// Assinatura, pelo Muse Code instalado pelo usuário.
    MuseCode,
    /// Chave da Meta Model API. Sem `Debug`: a chave não pode chegar aos registros.
    MuseApi { key: String },
}

#[derive(Debug, Clone)]
pub struct MediaRequest {
    pub kind: MediaKind,
    /// Nome do arquivo, em poucas palavras.
    pub name: String,
    pub prompt: String,
    pub format: Format,
    /// Só em vídeo: de 4 a 30.
    pub seconds: u32,
    /// Imagens do canal, chamadas de @Image1, @Image2... no pedido.
    pub references: Vec<String>,
    /// Vídeo do canal que este continua, do último quadro.
    pub continues: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GeneratedMedia {
    /// Relativo à pasta do canal.
    pub path: String,
    pub cost_usd: Option<f64>,
}

/// Origem de um material gerado. Serve para continuar um vídeo e para o usuário
/// saber o que avisar ao publicar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Origin {
    pub path: String,
    pub model: String,
    pub prompt: String,
    #[serde(default)]
    pub job: Option<String>,
    pub created: u64,
}

pub struct Generator {
    source: Source,
    /// Gasto máximo, em dólares, na vida deste gerador: um pedido ao assistente.
    limit: f64,
    spent: Mutex<f64>,
    base: String,
    wait: Duration,
}

impl MediaRequest {
    fn cents(&self, extra_seconds: f64) -> f64 {
        match self.kind {
            MediaKind::Image => IMAGE_CENTS,
            MediaKind::Video => (f64::from(self.seconds) + extra_seconds) * SECOND_CENTS,
        }
    }

    fn check(&self) -> Result<()> {
        let limit = match self.kind {
            MediaKind::Image => 10,
            MediaKind::Video => 20,
        };
        if self.prompt.trim().is_empty() || self.prompt.chars().count() > 8_000 {
            return fail("invalid", "A descrição deve ter de 1 a 8 mil caracteres.");
        }
        if self.kind == MediaKind::Video && !(4..=30).contains(&self.seconds) {
            return fail("invalid", "Um vídeo gerado tem de 4 a 30 segundos.");
        }
        if self.references.len() > limit {
            return fail("invalid", format!("Use até {limit} imagens de referência."));
        }
        if self.kind == MediaKind::Image && self.continues.is_some() {
            return fail("invalid", "Só um vídeo pode continuar outro.");
        }
        Ok(())
    }
}

fn mime(path: &Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        _ => return None,
    })
}

/// Arquivo do canal, sem sair da pasta dele.
fn source_file(dir: &Path, path: &str, kind: assets::AssetKind) -> Result<PathBuf> {
    let file = Workspace::open(dir)?.resolve(path)?;
    if !file.is_file() || assets::kind_of(path) != Some(kind) || mime(&file).is_none() {
        return fail(
            "invalid",
            format!("\"{path}\" não pode ser usado como referência. Use um arquivo PNG, JPG, WebP ou MP4 do canal."),
        );
    }
    Ok(file)
}

fn data_url(file: &Path) -> Result<String> {
    let kind = mime(file).unwrap_or("application/octet-stream");
    Ok(format!(
        "data:{kind};base64,{}",
        STANDARD.encode(fs::read(file)?)
    ))
}

/// Mensagem da Meta, com o que fazer nos casos comuns.
fn explain(status: u16, error: &Value) -> (&'static str, String) {
    let detail: String = error["message"]
        .as_str()
        .unwrap_or("sem detalhes")
        .chars()
        .take(400)
        .collect();
    match (status, error["code"].as_str().unwrap_or_default()) {
        (_, "content_policy_violation") => (
            "refused",
            format!("A Meta recusou este conteúdo pela política de uso. Mude a descrição ou as referências. {detail}"),
        ),
        (401 | 403, _) => (
            "authentication",
            format!("A Meta não aceitou a chave. Confira-a em Modelos de IA. {detail}"),
        ),
        (402, _) => ("billing", format!("A conta da Meta está sem saldo ou sem cobrança ativa. {detail}")),
        (429, _) => ("rate_limit", format!("O limite de pedidos da Meta foi atingido. Espere um minuto. {detail}")),
        _ => ("generator", format!("O Muse não gerou o arquivo: {detail}")),
    }
}

impl Generator {
    pub fn new(source: Source, limit: f64) -> Self {
        Self {
            source,
            limit,
            spent: Mutex::new(0.0),
            base: API.into(),
            wait: Duration::from_secs(10),
        }
    }

    /// Outro endereço da API, para testes.
    pub fn with_address(mut self, base: &str, wait: Duration) -> Self {
        self.base = base.trim_end_matches('/').into();
        self.wait = wait;
        self
    }

    /// Só a API cobra por uso. A assinatura desconta da cota do plano.
    pub fn charges(&self) -> bool {
        matches!(self.source, Source::MuseApi { .. })
    }

    /// Custo previsto, em dólares. `None` na assinatura.
    pub fn estimate(&self, request: &MediaRequest) -> Option<f64> {
        self.charges().then(|| request.cents(0.0) / 100.0)
    }

    /// Confere o acesso sem gerar nada.
    pub async fn test(&self) -> Result<()> {
        match &self.source {
            Source::MuseCode => {
                let done = muse(&["usage"], &std::env::temp_dir(), 60).await?;
                if done.0 != Some(0) {
                    return fail(
                        "authentication",
                        "O Muse Code está instalado, mas sem login com assinatura. Abra o terminal, execute muse e entre pelo navegador.",
                    );
                }
                Ok(())
            }
            Source::MuseApi { key } => {
                let found = self.api(key, "/models", None).await?;
                let has = |id: &str| {
                    let models = found["data"].as_array();
                    models.is_some_and(|m| m.iter().any(|m| m["id"] == id))
                };
                if has(IMAGE_MODEL) || has(VIDEO_MODEL) {
                    Ok(())
                } else {
                    fail("generator", "A chave funciona, mas a conta não tem acesso ao Muse Image nem ao Muse Video.")
                }
            }
        }
    }

    pub async fn generate(
        &self,
        channel_dir: &Path,
        request: &MediaRequest,
        progress: &Progress,
    ) -> Result<GeneratedMedia> {
        request.check()?;
        let mut images = vec![];
        for path in &request.references {
            images.push(source_file(channel_dir, path, assets::AssetKind::Image)?);
        }
        let previous = match &request.continues {
            Some(path) => Some(source_file(channel_dir, path, assets::AssetKind::Video)?),
            None => None,
        };
        let tmp = tempfile::TempDir::new()?;
        let (file, job, cost) = match &self.source {
            Source::MuseCode => {
                let file = self
                    .by_program(tmp.path(), request, &images, previous.as_deref(), progress)
                    .await?;
                (file, None, None)
            }
            Source::MuseApi { key } => {
                let extra = match &previous {
                    Some(file) => audio::duration(file).await?,
                    None => 0.0,
                };
                let cost = request.cents(extra) / 100.0;
                self.reserve(cost)?;
                let made = self
                    .by_api(
                        key,
                        channel_dir,
                        tmp.path(),
                        request,
                        &images,
                        previous.as_deref(),
                        progress,
                    )
                    .await;
                let (file, job) = made.inspect_err(|_| {
                    // Um pedido recusado não é cobrado.
                    *self.spent.lock().unwrap_or_else(|e| e.into_inner()) -= cost;
                })?;
                (file, job, Some(cost))
            }
        };
        let (folder, model) = match request.kind {
            MediaKind::Image => ("Assets/Images", IMAGE_MODEL),
            MediaKind::Video => ("Assets/Graphics", VIDEO_MODEL),
        };
        let ext = file
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        fs::create_dir_all(channel_dir.join(folder))?;
        let stem = folder_name(&request.name);
        let path = assets::copy_unique(&file, channel_dir, folder, &stem, &ext)?;
        remember(
            channel_dir,
            Origin {
                path: path.clone(),
                model: model.into(),
                prompt: request.prompt.clone(),
                job,
                created: now(),
            },
        )?;
        Ok(GeneratedMedia {
            path,
            cost_usd: cost,
        })
    }

    /// Soma antes de pedir: duas gerações ao mesmo tempo não passam juntas do limite.
    fn reserve(&self, cost: f64) -> Result<()> {
        let mut spent = self.spent.lock().unwrap_or_else(|e| e.into_inner());
        if *spent + cost > self.limit + 1e-9 {
            return fail(
                "budget",
                format!(
                    "Esta geração custaria US$ {cost:.2}, e o limite por pedido é US$ {:.2}, com US$ {:.2} já usados. \
Use cenas em código ou peça ao usuário para mudar o limite em Modelos de IA.",
                    self.limit, *spent
                ),
            );
        }
        *spent += cost;
        Ok(())
    }

    async fn api(&self, key: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let (status, bytes) = self.call(key, path, body).await?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        if !(200..300).contains(&status) {
            let (code, message) = explain(status, &value["error"]);
            return fail(code, message);
        }
        Ok(value)
    }

    async fn call(&self, key: &str, path: &str, body: Option<&Value>) -> Result<(u16, Vec<u8>)> {
        let http = client_builder()
            // A chave não pode seguir para outro endereço.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .or_else(|e| fail("internal", e.to_string()))?;
        let url = format!("{}{path}", self.base);
        let request = match body {
            Some(body) => http
                .post(url)
                .header("content-type", "application/json")
                .body(body.to_string()),
            None => http.get(url),
        };
        let answer = request
            .bearer_auth(key)
            .send()
            .await
            .or_else(|_| offline())?;
        let status = answer.status().as_u16();
        let bytes = answer.bytes().await.or_else(|_| offline())?;
        Ok((status, bytes.to_vec()))
    }

    #[allow(clippy::too_many_arguments)]
    async fn by_api(
        &self,
        key: &str,
        channel_dir: &Path,
        tmp: &Path,
        request: &MediaRequest,
        images: &[PathBuf],
        previous: Option<&Path>,
        progress: &Progress,
    ) -> Result<(PathBuf, Option<String>)> {
        let mut size = 0;
        for file in images.iter().map(PathBuf::as_path).chain(previous) {
            size += fs::metadata(file)?.len();
        }
        if size * 4 / 3 > MAX_INLINE {
            return fail(
                "invalid",
                "As referências são grandes demais. Juntas, elas podem ter até 36 MB.",
            );
        }
        let mut urls = vec![];
        for file in images {
            urls.push(json!({ "image_url": data_url(file)? }));
        }
        if request.kind == MediaKind::Image {
            progress("Gerando a imagem", None);
            let mut body = json!({
                "model": IMAGE_MODEL,
                "prompt": request.prompt,
                "size": if request.format == Format::Portrait { "1080x1920" } else { "1920x1080" },
                "output_format": "png",
            });
            let path = if urls.is_empty() {
                "/images/generations"
            } else {
                body["images"] = urls.into();
                "/images/edits"
            };
            let made = self.api(key, path, Some(&body)).await?;
            let image = made["data"][0]["b64_json"].as_str().unwrap_or_default();
            let Ok(bytes) = STANDARD.decode(image) else {
                return fail("generator", "A Meta devolveu uma imagem inválida.");
            };
            let ext = match bytes.as_slice() {
                [0x89, b'P', b'N', b'G', ..] => "png",
                [0xff, 0xd8, ..] => "jpg",
                [b'R', b'I', b'F', b'F', ..] => "webp",
                _ => return fail("generator", "A Meta não devolveu uma imagem."),
            };
            let file = tmp.join(format!("imagem.{ext}"));
            fs::write(&file, bytes)?;
            return Ok((file, None));
        }

        let mut body = json!({
            "model": VIDEO_MODEL,
            "prompt": request.prompt,
            "duration": request.seconds,
            "ratio": if request.format == Format::Portrait { "9:16" } else { "16:9" },
        });
        if !urls.is_empty() {
            body["reference_images"] = urls.into();
        }
        if let (Some(file), Some(path)) = (previous, &request.continues) {
            let known = origins(channel_dir)
                .into_iter()
                .rfind(|o| &o.path == path && now().saturating_sub(o.created) < 29 * 24 * 3600)
                .and_then(|o| o.job);
            body["previous_video"] = match known {
                Some(id) => json!({ "video_id": id }),
                None => json!({ "video_url": data_url(file)? }),
            };
        }
        // Um vídeo aceito é cobrado mesmo que o aplicativo feche: o pedido igual o retoma.
        let digest = Sha256::digest(body.to_string().as_bytes());
        let name: String = digest[..12].iter().map(|b| format!("{b:02x}")).collect();
        let pending = channel_dir.join(PENDING).join(name);
        let job = match fs::read_to_string(&pending) {
            Ok(id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => {
                progress("Pedindo o vídeo ao Muse", None);
                let made = self.api(key, "/videos", Some(&body)).await?;
                let Some(id) = made["id"].as_str().filter(|id| safe_id(id)) else {
                    return fail("generator", "A Meta não informou o código do vídeo.");
                };
                fs::create_dir_all(channel_dir.join(PENDING))?;
                fs::write(&pending, id)?;
                id.to_string()
            }
        };
        if !safe_id(&job) {
            let _ = fs::remove_file(&pending);
            return fail(
                "generator",
                "O registro do vídeo em andamento é inválido. Peça de novo.",
            );
        }
        let started = Instant::now();
        let mut failures = 0;
        loop {
            progress("O Muse está gerando o vídeo, de 1 a 4 minutos", None);
            match self.api(key, &format!("/videos/{job}"), None).await {
                Ok(state) => {
                    failures = 0;
                    match state["status"].as_str().unwrap_or_default() {
                        "completed" => break,
                        "failed" => {
                            let _ = fs::remove_file(&pending);
                            let (code, message) = explain(200, &state["error"]);
                            return fail(code, message);
                        }
                        _ => {}
                    }
                }
                // Uma queda de rede não perde o vídeo. Um código recusado, sim.
                Err(e) if e.code() == "network" && failures < 20 => failures += 1,
                Err(e) => {
                    if e.code() == "generator" {
                        let _ = fs::remove_file(&pending);
                    }
                    return Err(e);
                }
            }
            if started.elapsed() > PATIENCE {
                return fail("timeout", "O vídeo ainda não ficou pronto. Faça o mesmo pedido mais tarde: ele será retomado, sem nova cobrança.");
            }
            tokio::time::sleep(self.wait).await;
        }
        progress("Baixando o vídeo", None);
        let (status, bytes) = self
            .call(key, &format!("/videos/{job}/content"), None)
            .await?;
        if status != 200 || bytes.get(4..8) != Some(b"ftyp") {
            return fail("generator", "O vídeo ficou pronto, mas o download falhou. Repita o pedido: não há nova cobrança.");
        }
        let file = tmp.join("video.mp4");
        fs::write(&file, bytes)?;
        let _ = fs::remove_file(&pending);
        Ok((file, Some(job)))
    }

    /// Pede a geração ao Muse Code, em uma pasta vazia, e recolhe o arquivo.
    async fn by_program(
        &self,
        dir: &Path,
        request: &MediaRequest,
        images: &[PathBuf],
        previous: Option<&Path>,
        progress: &Progress,
    ) -> Result<PathBuf> {
        progress("Pedindo ao Muse Code", None);
        let inputs = dir.join("entrada");
        fs::create_dir_all(&inputs)?;
        let mut lines = vec![];
        for (i, file) in images.iter().enumerate() {
            let ext = file.extension().unwrap_or_default().to_string_lossy();
            let name = format!("entrada/imagem-{}.{ext}", i + 1);
            fs::copy(file, dir.join(&name))?;
            lines.push(format!("@Image{} is the file {name}.", i + 1));
        }
        if let Some(file) = previous {
            fs::copy(file, dir.join("entrada/anterior.mp4"))?;
            lines.push("Continue the clip entrada/anterior.mp4 from its final frame.".into());
        }
        let ratio = if request.format == Format::Portrait {
            "9:16"
        } else {
            "16:9"
        };
        let (what, output) = match request.kind {
            MediaKind::Image => (
                format!("exactly one {ratio} image with Muse Image"),
                "resultado.png",
            ),
            MediaKind::Video => (
                format!(
                    "exactly one {}-second {ratio} clip with Muse Video",
                    request.seconds
                ),
                "resultado.mp4",
            ),
        };
        let task = format!(
            "Use your built-in generation tool to create {what}. Do not write code to render it, do not make variations \
and do not regenerate it. {}\nSend this prompt as written:\n<prompt>\n{}\n</prompt>\nWhen it is ready, copy the file \
to ./{output} in the current folder and stop.",
            lines.join(" "),
            request.prompt
        );
        fs::write(dir.join("pedido.txt"), task)?;
        progress("O Muse Code está gerando, pode levar alguns minutos", None);
        // Sem o modo Contributor: o material do canal não treina modelos da Meta.
        let args = [
            "exec",
            "--disable-approval",
            "--contributor-mode",
            "off",
            "--max-model-steps",
            "30",
            "--prompt-file",
            "pedido.txt",
        ];
        let (code, said) = muse(&args, dir, PATIENCE.as_secs()).await?;
        if let Some(file) = newest(dir, &inputs, request.kind) {
            return Ok(file);
        }
        let said: String = said.trim().chars().take(400).collect();
        let why = if said.is_empty() {
            format!("Código de saída {code:?}.")
        } else {
            said
        };
        fail(
            "generator",
            format!("O Muse Code não entregou o arquivo. Confira o login e a cota com o comando muse usage. {why}"),
        )
    }
}

fn offline<T>() -> Result<T> {
    fail(
        "network",
        "Não foi possível falar com a Meta. Confira a internet.",
    )
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() < 200
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Executa o Muse Code. As chaves do ambiente não são repassadas: uma delas teria
/// prioridade sobre a assinatura.
async fn muse(args: &[&str], dir: &Path, seconds: u64) -> Result<(Option<i32>, String)> {
    let Some(program) = find_program("muse") else {
        return fail(
            "missing_program",
            "O Muse Code não está instalado. Instale-o com o comando mostrado em Modelos de IA.",
        );
    };
    let done = run(CommandSpec {
        program: program.display().to_string(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: dir.into(),
        env: vec![],
        timeout: Duration::from_secs(seconds),
    })
    .await?;
    let said = if done.exit_code == Some(0) || done.stderr.trim().is_empty() {
        done.stdout
    } else {
        done.stderr
    };
    Ok((done.exit_code, said))
}

/// O arquivo pedido ou, se o programa usou outro nome, o mais novo do tipo.
fn newest(dir: &Path, inputs: &Path, kind: MediaKind) -> Option<PathBuf> {
    let wanted = match kind {
        MediaKind::Image => assets::AssetKind::Image,
        MediaKind::Video => assets::AssetKind::Video,
    };
    let mut found: Vec<(bool, SystemTime, PathBuf)> = vec![];
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, Ok(meta)) = (entry.path(), entry.metadata()) else {
                continue;
            };
            let kind = entry.file_type().ok()?;
            if kind.is_dir() && path != inputs {
                pending.push(path);
            } else if kind.is_file()
                && meta.len() > 0
                && assets::kind_of(&path.to_string_lossy()) == Some(wanted)
                && mime(&path).is_some()
            {
                let named = path.file_stem().is_some_and(|s| s == "resultado");
                found.push((
                    named,
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    path,
                ));
            }
        }
    }
    found.sort();
    found.pop().map(|(.., path)| path)
}

/// Materiais do canal feitos por IA.
pub fn origins(channel_dir: &Path) -> Vec<Origin> {
    fs::read(channel_dir.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn remember(channel_dir: &Path, origin: Origin) -> Result<()> {
    let mut all = origins(channel_dir);
    all.push(origin);
    let text =
        serde_json::to_string_pretty(&all).map_err(|e| std::io::Error::other(e.to_string()))?;
    let partial = channel_dir.join("Assets/gerados.parcial");
    fs::write(&partial, text)?;
    fs::rename(partial, channel_dir.join(RECORD))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Arc,
    };

    type Calls = Arc<Mutex<Vec<(String, Value)>>>;

    /// Responde como a Meta Model API. O primeiro pedido de estado ainda não terminou.
    fn server() -> (String, Calls) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let calls: Calls = Default::default();
        let log = calls.clone();
        std::thread::spawn(move || {
            let mut polls = 0;
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut data = vec![];
                let mut buf = [0; 65536];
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
                assert!(head.to_lowercase().contains("authorization: bearer chave"));
                let mut line = head.split(' ');
                let (method, path) = (line.next().unwrap(), line.next().unwrap());
                let body: Value = serde_json::from_str(&body).unwrap_or_default();
                log.lock()
                    .unwrap()
                    .push((format!("{method} {path}"), body.clone()));
                let blocked = body["prompt"]
                    .as_str()
                    .is_some_and(|p| p.contains("famoso"));
                let (status, answer) = match (method, path) {
                    ("GET", "/v1/models") => (200, json!({"data": [{"id": "muse-video-2.0"}]}).to_string()),
                    _ if blocked => (400, json!({"error": {"message": "blocked", "code": "content_policy_violation"}}).to_string()),
                    ("POST", "/v1/images/generations" | "/v1/images/edits") => {
                        (200, json!({"data": [{"b64_json": STANDARD.encode(b"\x89PNG....")}]}).to_string())
                    }
                    ("POST", "/v1/videos") => (200, json!({"id": "video_1", "status": "queued"}).to_string()),
                    ("GET", "/v1/videos/video_1/content") => (200, "\0\0\0 ftypisom".into()),
                    _ => {
                        polls += 1;
                        let done = polls > 1;
                        (200, json!({"id": "video_1", "status": if done { "completed" } else { "in_progress" }}).to_string())
                    }
                };
                write!(stream, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            }
        });
        (url, calls)
    }

    fn request(kind: MediaKind) -> MediaRequest {
        MediaRequest {
            kind,
            name: "Navio no gelo".into(),
            prompt: "Um navio quebra o gelo.".into(),
            format: Format::Portrait,
            seconds: 10,
            references: vec![],
            continues: None,
        }
    }

    fn channel() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("Assets/Images")).unwrap();
        fs::write(dir.path().join("Assets/Images/a.png"), b"\x89PNG").unwrap();
        dir
    }

    #[tokio::test]
    async fn api_makes_media_and_respects_the_budget() {
        let (url, calls) = server();
        let dir = channel();
        let quiet: Progress = Arc::new(|_, _| {});
        let source = Source::MuseApi {
            key: "chave".into(),
        };
        let g = Generator::new(source, 1.0).with_address(&url, Duration::from_millis(5));
        g.test().await.unwrap();

        let mut image = request(MediaKind::Image);
        image.references = vec!["Assets/Images/a.png".into()];
        let made = g.generate(dir.path(), &image, &quiet).await.unwrap();
        assert_eq!(made.path, "Assets/Images/Navio-no-gelo.png");
        assert_eq!(made.cost_usd, Some(0.01));

        let video = request(MediaKind::Video);
        assert_eq!(g.estimate(&video), Some(0.8));
        let made = g.generate(dir.path(), &video, &quiet).await.unwrap();
        assert_eq!(made.path, "Assets/Graphics/Navio-no-gelo.mp4");
        let seen = calls.lock().unwrap().clone();
        let edit = &seen
            .iter()
            .find(|c| c.0 == "POST /v1/images/edits")
            .unwrap()
            .1;
        assert_eq!(edit["size"], "1080x1920");
        assert!(edit["images"][0]["image_url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        let asked = &seen.iter().find(|c| c.0 == "POST /v1/videos").unwrap().1;
        assert_eq!(
            (&asked["duration"], &asked["ratio"]),
            (&json!(10), &json!("9:16"))
        );

        // 0,81 já usados de 1,00: outro vídeo não é pedido.
        let before = calls.lock().unwrap().len();
        let e = g.generate(dir.path(), &video, &quiet).await.unwrap_err();
        assert_eq!(e.code(), "budget");
        assert_eq!(calls.lock().unwrap().len(), before);
        let made = origins(dir.path());
        assert_eq!(made.len(), 2);
        assert_eq!(made[1].job.as_deref(), Some("video_1"));
        assert_eq!(fs::read_dir(dir.path().join(PENDING)).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn paid_video_is_resumed_and_refusals_cost_nothing() {
        let (url, calls) = server();
        let dir = channel();
        let quiet: Progress = Arc::new(|_, _| {});
        let source = || Source::MuseApi {
            key: "chave".into(),
        };
        let slow = Generator::new(source(), 5.0).with_address(&url, Duration::from_secs(60));
        let video = request(MediaKind::Video);
        // Fechado no meio da espera.
        let cut = tokio::time::timeout(
            Duration::from_millis(400),
            slow.generate(dir.path(), &video, &quiet),
        );
        assert!(cut.await.is_err());
        let g = Generator::new(source(), 0.8).with_address(&url, Duration::from_millis(5));
        let mut blocked = video.clone();
        blocked.prompt = "Um ator famoso".into();
        let e = g.generate(dir.path(), &blocked, &quiet).await.unwrap_err();
        assert_eq!(e.code(), "refused");
        let made = g.generate(dir.path(), &video, &quiet).await.unwrap();
        let asked = |calls: &Calls| {
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.0 == "POST /v1/videos")
                .count()
        };
        assert_eq!(
            asked(&calls),
            2,
            "um pelo primeiro pedido, um pelo recusado"
        );

        // Continuar usa o código da Meta, sem reenviar o arquivo.
        let next = MediaRequest {
            continues: Some(made.path),
            prompt: "O navio some na névoa.".into(),
            ..video.clone()
        };
        let _ = Generator::new(source(), 5.0)
            .with_address(&url, Duration::from_millis(5))
            .generate(dir.path(), &next, &quiet)
            .await;
        // O arquivo de teste não é um vídeo de verdade: a duração falha antes do pedido.
        assert_eq!(asked(&calls), 2);
        let bad = MediaRequest {
            references: vec!["../fora.png".into()],
            ..video
        };
        assert!(g.generate(dir.path(), &bad, &quiet).await.is_err());
    }

    #[test]
    fn collects_the_file_the_program_made() {
        let dir = tempfile::TempDir::new().unwrap();
        let inputs = dir.path().join("entrada");
        fs::create_dir_all(dir.path().join("generated_videos")).unwrap();
        fs::create_dir_all(&inputs).unwrap();
        fs::write(inputs.join("anterior.mp4"), "x").unwrap();
        assert!(newest(dir.path(), &inputs, MediaKind::Video).is_none());
        fs::write(dir.path().join("generated_videos/clip.mp4"), "x").unwrap();
        let found = newest(dir.path(), &inputs, MediaKind::Video).unwrap();
        assert!(found.ends_with("clip.mp4"));
        fs::write(dir.path().join("resultado.mp4"), "x").unwrap();
        let found = newest(dir.path(), &inputs, MediaKind::Video).unwrap();
        assert!(found.ends_with("resultado.mp4"));
    }
}
