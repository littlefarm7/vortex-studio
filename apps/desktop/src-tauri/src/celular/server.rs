//! Servidor HTTPS da interface no celular.

use super::{
    access::Access,
    bridge::{self, Bridge},
    save_devices, PORT,
};
use crate::media;
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path as UrlPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post, put},
    Extension, Json, Router,
};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    convert::Infallible,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};
use tauri::{AppHandle, Manager};
use tokio::io::AsyncWriteExt;

const BRIDGE: &str = include_str!("ponte.js");
const POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; \
img-src 'self' data: blob:; media-src 'self' data: blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'";
/// Pedidos comuns, com um plano de vídeo grande dentro.
const MAX_REQUEST: usize = 32 * 1024 * 1024;

#[derive(Clone)]
struct Host {
    app: AppHandle,
    access: Arc<Access>,
    uploads: PathBuf,
}

/// Aparelho que fez o pedido.
#[derive(Clone)]
struct DeviceId(String);

pub fn start(
    app: &AppHandle,
    access: Arc<Access>,
    dir: &Path,
) -> Result<(axum_server::Handle<SocketAddr>, u16), Box<dyn std::error::Error>> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    // A porta fixa pode estar ocupada: qualquer outra serve, e o anúncio na rede a informa.
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT))
        .or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let uploads = dir.join("enviados");
    clean(&uploads);
    let host = Host {
        app: app.clone(),
        access: access.clone(),
        uploads,
    };
    let handle = axum_server::Handle::new();
    let (own, router) = (handle.clone(), router(host));
    // `from_tcp` registra a conexão no tokio: precisa estar dentro dele.
    tauri::async_runtime::spawn(async move {
        let config =
            axum_server::tls_rustls::RustlsConfig::from_pem_file(&access.cert, &access.key).await;
        let server = config.and_then(|c| axum_server::from_tcp_rustls(listener, c));
        let served = match server {
            Ok(server) => server.handle(own).serve(router.into_make_service()).await,
            Err(e) => Err(e),
        };
        if let Err(e) = served {
            tracing::error!("servidor do celular: {e}");
        }
    });
    Ok((handle, port))
}

fn router(host: Host) -> Router {
    let private = Router::new()
        .route("/chamar/{command}", post(call))
        .route("/eventos", get(events))
        .route("/estado", get(state))
        .route("/enviar", put(upload).layer(DefaultBodyLimit::disable()))
        .route("/pastas", get(browse))
        .route("/midia/{*item}", get(file))
        .fallback(page)
        .layer(middleware::from_fn_with_state(host.clone(), guard));
    Router::new()
        .route("/parear", post(pair))
        .merge(private)
        .layer(DefaultBodyLimit::max(MAX_REQUEST))
        .with_state(host)
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|c| c.trim().strip_prefix("vortex="))
}

/// Só aparelhos pareados passam. O cabeçalho próprio impede que outra página,
/// aberta no celular, faça pedidos em nome dele.
async fn guard(State(host): State<Host>, mut request: Request, next: Next) -> Response {
    let device = cookie(request.headers()).and_then(|t| host.access.check(t));
    let Some(device) = device else {
        return refuse(
            StatusCode::UNAUTHORIZED,
            "Este celular não está pareado com o computador.",
        );
    };
    let safe = matches!(*request.method(), Method::GET | Method::HEAD);
    if !safe && !request.headers().contains_key("x-vortex") {
        return refuse(StatusCode::FORBIDDEN, "Pedido recusado.");
    }
    request.extensions_mut().insert(DeviceId(device));
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    response
}

#[derive(Deserialize)]
struct Pair {
    codigo: String,
    nome: String,
}

async fn pair(State(host): State<Host>, Json(ask): Json<Pair>) -> Response {
    let Some((device, token)) = host.access.pair(&ask.codigo, &ask.nome) else {
        return refuse(
            StatusCode::FORBIDDEN,
            "Este código não vale mais. Gere outro no computador.",
        );
    };
    save_devices(&host.app, &host.access.stored());
    tracing::info!(device = device.name, "celular pareado");
    Json(json!({ "credencial": token })).into_response()
}

#[derive(Deserialize)]
struct Session {
    pagina: String,
    #[serde(default)]
    pedido: u64,
}

async fn call(
    State(host): State<Host>,
    Extension(device): Extension<DeviceId>,
    UrlPath(command): UrlPath<String>,
    Query(session): Query<Session>,
    Json(args): Json<Value>,
) -> Response {
    let Some(page) = host.app.state::<Bridge>().page(&device.0, &session.pagina) else {
        return refuse(StatusCode::BAD_REQUEST, "Página desconhecida.");
    };
    bridge::invoke(&host.app, page, session.pedido, &command, args);
    StatusCode::ACCEPTED.into_response()
}

/// Respostas e mensagens da página, na ordem. O navegador se reconecta sozinho e
/// informa a última que recebeu.
async fn events(
    State(host): State<Host>,
    Extension(device): Extension<DeviceId>,
    Query(session): Query<Session>,
    headers: HeaderMap,
) -> Response {
    let Some(page) = host.app.state::<Bridge>().page(&device.0, &session.pagina) else {
        return refuse(StatusCode::BAD_REQUEST, "Página desconhecida.");
    };
    let last = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .unwrap_or(0);
    let (access, id) = (host.access.clone(), device.0);
    let stream = futures_util::stream::unfold(last + 1, move |next| {
        let (page, access, id) = (page.clone(), access.clone(), id.clone());
        async move {
            loop {
                let news = page.news.notified();
                tokio::pin!(news);
                // Registra o interesse antes de olhar: nada chega entre as duas coisas.
                news.as_mut().enable();
                if !access.stored().iter().any(|d| d.id == id) {
                    return None;
                }
                let found = page.since(next);
                if let Some((n, _)) = found.last() {
                    let after = n + 1;
                    let events: Vec<_> = found
                        .into_iter()
                        .map(|(n, m)| {
                            Ok::<_, Infallible>(Event::default().id(n.to_string()).data(&*m))
                        })
                        .collect();
                    return Some((futures_util::stream::iter(events), after));
                }
                let _ = tokio::time::timeout(Duration::from_secs(20), news).await;
            }
        }
    })
    .flatten();
    sse(stream).into_response()
}

fn sse<S>(stream: S) -> impl IntoResponse
where
    S: Stream<Item = Result<Event, Infallible>> + Send + 'static,
{
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

/// O que está em andamento, para o aviso do Android.
async fn state(State(host): State<Host>) -> Response {
    Json(crate::agent::overview(&host.app)).into_response()
}

#[derive(Deserialize)]
struct Upload {
    nome: String,
}

/// Recebe um arquivo escolhido no celular e devolve o caminho dele no computador.
async fn upload(State(host): State<Host>, Query(upload): Query<Upload>, body: Body) -> Response {
    let name = safe_name(&upload.nome);
    let dir = host.uploads.join(uuid::Uuid::new_v4().simple().to_string());
    let path = dir.join(name);
    let saved = async {
        tokio::fs::create_dir_all(&dir).await?;
        let mut file = tokio::fs::File::create(&path).await?;
        let mut stream = body.into_data_stream();
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk.map_err(std::io::Error::other)?)
                .await?;
        }
        file.flush().await
    };
    match saved.await {
        Ok(()) => Json(json!({ "caminho": path })).into_response(),
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            refuse(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("O arquivo não foi recebido: {e}"),
            )
        }
    }
}

fn safe_name(name: &str) -> String {
    let name: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(120)
        .collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() {
        "arquivo".into()
    } else {
        name.into()
    }
}

/// Envios antigos já foram copiados para o canal. Vozes do Piper são usadas de onde estão.
fn clean(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < SystemTime::now() - Duration::from_secs(2 * 24 * 3600));
        let voice = std::fs::read_dir(entry.path())
            .into_iter()
            .flatten()
            .flatten()
            .any(|f| {
                f.path()
                    .extension()
                    .is_some_and(|e| e == "onnx" || e == "json")
            });
        if old && !voice {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[derive(Deserialize)]
struct Folder {
    #[serde(default)]
    caminho: String,
}

/// Pastas e arquivos do computador, para as escolhas que no computador usam a
/// janela do sistema.
async fn browse(State(host): State<Host>, Query(folder): Query<Folder>) -> Response {
    let path = if folder.caminho.is_empty() {
        host.app.path().home_dir().unwrap_or_default()
    } else {
        PathBuf::from(folder.caminho)
    };
    let listed = tauri::async_runtime::spawn_blocking(move || {
        let mut items = vec![];
        for entry in std::fs::read_dir(&path)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            // Segue atalhos: um disco externo costuma ser um.
            let folder = entry.path().is_dir();
            items.push((
                !folder,
                name.to_lowercase(),
                json!({ "nome": name, "caminho": entry.path(), "pasta": folder }),
            ));
        }
        items.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let items: Vec<Value> = items.into_iter().take(2000).map(|i| i.2).collect();
        Ok::<_, std::io::Error>(json!({ "caminho": path, "acima": path.parent(), "itens": items }))
    });
    match listed.await {
        Ok(Ok(value)) => Json(value).into_response(),
        _ => refuse(StatusCode::NOT_FOUND, "Esta pasta não pôde ser aberta."),
    }
}

async fn file(
    State(host): State<Host>,
    UrlPath(_): UrlPath<String>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let item = uri.path().trim_start_matches("/midia/").to_string();
    let Some(path) = media::locate(&host.app, &item) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let range = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    match media::open(&path, range).await {
        Ok(part) => {
            let mut response = Response::builder()
                .status(if part.range.is_some() { 206 } else { 200 })
                .header(header::CONTENT_TYPE, part.kind)
                .header(header::CONTENT_LENGTH, part.length)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CACHE_CONTROL, "no-store");
            if let Some(range) = part.range {
                response = response.header(header::CONTENT_RANGE, range);
            }
            response
                .body(Body::from_stream(
                    tokio_util::io::ReaderStream::with_capacity(part.reader, 64 * 1024),
                ))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A mesma interface do computador, com a ponte no lugar do Tauri.
async fn page(State(host): State<Host>, uri: Uri) -> Response {
    let path = uri.path();
    if path == "/ponte.js" {
        return ([(header::CONTENT_TYPE, "text/javascript")], BRIDGE).into_response();
    }
    let wanted = if path == "/" { "/index.html" } else { path };
    let Some(asset) = host.app.asset_resolver().get(wanted.to_string()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = asset.mime_type.clone();
    if wanted != "/index.html" {
        return ([(header::CONTENT_TYPE, kind)], asset.bytes).into_response();
    }
    let html = String::from_utf8_lossy(&asset.bytes);
    let html = html.replacen("<head>", "<head><script src=\"/ponte.js\"></script>", 1);
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, POLICY),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploaded_names_cannot_leave_the_folder() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\x\\vídeo final.mp4"), "vídeo final.mp4");
        assert_eq!(safe_name(".."), "arquivo");
        assert_eq!(safe_name("a\n<b>.png"), "ab.png");
    }
}
