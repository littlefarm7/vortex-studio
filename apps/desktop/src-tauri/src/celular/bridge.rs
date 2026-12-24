//! Leva os pedidos do celular aos comandos do aplicativo e traz as respostas.
//!
//! Cada página aberta no celular tem uma sessão com as mensagens numeradas. Se a
//! tela apagar ou a rede cair, o trabalho continua, e a página recebe depois o que
//! perdeu.

use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tauri::{
    ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody},
    webview::InvokeRequest,
    AppHandle, Manager, Webview, Wry,
};
use tokio::sync::Notify;

/// Uma página sem contato por este tempo não volta mais.
const FORGET: Duration = Duration::from_secs(12 * 3600);
/// Mensagens guardadas por página, para quem ficou sem rede.
const KEPT: usize = 40_000;
/// Longe dos números que a janela do computador sorteia para os canais dela.
static NEXT: AtomicU32 = AtomicU32::new(3_000_000_000);

pub struct Page {
    device: String,
    log: Mutex<Log>,
    pub news: Notify,
}

struct Log {
    /// Número da primeira mensagem guardada.
    first: u64,
    messages: VecDeque<Arc<str>>,
    seen: Instant,
}

impl Page {
    fn push(&self, message: Value) {
        let mut log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        log.messages.push_back(message.to_string().into());
        if log.messages.len() > KEPT {
            log.messages.pop_front();
            log.first += 1;
        }
        drop(log);
        self.news.notify_waiters();
    }

    /// Mensagens a partir do número `from`, com o número de cada uma.
    pub fn since(&self, from: u64) -> Vec<(u64, Arc<str>)> {
        let mut log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        log.seen = Instant::now();
        let first = log.first;
        // O que a página já recebeu não precisa ficar na memória.
        let got = from.saturating_sub(first).min(log.messages.len() as u64);
        log.messages.drain(..got as usize);
        log.first += got;
        let first = log.first;
        log.messages
            .iter()
            .enumerate()
            .map(|(i, m)| (first + i as u64, m.clone()))
            .collect()
    }
}

#[derive(Default)]
pub struct Bridge {
    pages: Mutex<HashMap<String, Arc<Page>>>,
    /// Canal do computador para a página e o canal do celular.
    channels: Mutex<HashMap<u32, (Arc<Page>, u64)>>,
}

impl Bridge {
    fn pages(&self) -> MutexGuard<'_, HashMap<String, Arc<Page>>> {
        self.pages.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn channels(&self) -> MutexGuard<'_, HashMap<u32, (Arc<Page>, u64)>> {
        self.channels.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Página do aparelho. Uma sessão nunca muda de dono.
    pub fn page(&self, device: &str, id: &str) -> Option<Arc<Page>> {
        if id.len() < 16 || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let mut pages = self.pages();
        pages.retain(|_, p| {
            let log = p.log.lock().unwrap_or_else(|e| e.into_inner());
            log.seen.elapsed() < FORGET
        });
        let page = pages.entry(id.into()).or_insert_with(|| {
            Arc::new(Page {
                device: device.into(),
                log: Mutex::new(Log {
                    first: 1,
                    messages: VecDeque::new(),
                    seen: Instant::now(),
                }),
                news: Notify::new(),
            })
        });
        (page.device == device).then(|| page.clone())
    }

    pub fn forget_device(&self, device: &str) {
        self.pages().retain(|_, p| p.device != device);
    }

    pub fn clear(&self) {
        self.pages().clear();
    }
}

/// Mensagens de canais abertos pelo celular vão para ele, e não para a janela.
pub fn intercept(
    webview: &Webview<Wry>,
    channel: CallbackFn,
    index: usize,
    body: &InvokeResponseBody,
) -> bool {
    let Some(bridge) = webview.try_state::<Bridge>() else {
        return false;
    };
    let Some((page, remote)) = bridge.channels().get(&channel.0).cloned() else {
        return false;
    };
    page.push(json!({ "canal": remote, "index": index, "message": value(body) }));
    true
}

fn value(body: &InvokeResponseBody) -> Value {
    match body {
        InvokeResponseBody::Json(text) => serde_json::from_str(text).unwrap_or_default(),
        InvokeResponseBody::Raw(bytes) => json!(bytes),
    }
}

/// Troca os canais do celular por canais próprios e anota os pares.
fn adopt(args: &mut Value, page: &Arc<Page>, bridge: &Bridge, opened: &mut Vec<u32>) {
    match args {
        Value::String(text) => {
            let Some(remote) = text
                .strip_prefix("__CHANNEL__:")
                .and_then(|id| id.parse::<u64>().ok())
            else {
                return;
            };
            let own = NEXT.fetch_add(1, Ordering::Relaxed);
            bridge.channels().insert(own, (page.clone(), remote));
            opened.push(own);
            *text = format!("__CHANNEL__:{own}");
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|v| adopt(v, page, bridge, opened)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|v| adopt(v, page, bridge, opened)),
        _ => {}
    }
}

/// O celular não chama plugins nem muda quem tem acesso ao computador.
fn allowed(command: &str) -> bool {
    !command.starts_with("celular_")
        && !command.is_empty()
        && command
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
}

/// Executa um comando. A resposta chega pela página, com o número `call`.
pub fn invoke(app: &AppHandle, page: Arc<Page>, call: u64, command: &str, mut args: Value) {
    let refuse = |message: &str| {
        page.push(json!({ "pedido": call, "erro": { "code": "remote", "message": message } }));
    };
    if !allowed(command) {
        return refuse("Esta ação só pode ser feita no computador.");
    }
    let Some(webview) = app.get_webview_window("main") else {
        return refuse("A janela do Vortex está fechada no computador.");
    };
    let webview: Webview<Wry> = webview.as_ref().clone();
    let Ok(url) = webview.url() else {
        return refuse("O Vortex ainda está abrindo no computador.");
    };
    let bridge = app.state::<Bridge>();
    let mut opened = vec![];
    adopt(&mut args, &page, &bridge, &mut opened);
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url,
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: app.invoke_key().into(),
    };
    let done = page.clone();
    webview.on_message(
        request,
        Box::new(move |webview, _, response, _, _| {
            let app = webview.app_handle().clone();
            done.push(match response {
                InvokeResponse::Ok(body) => json!({ "pedido": call, "ok": value(&body) }),
                InvokeResponse::Err(e) => json!({ "pedido": call, "erro": e.0 }),
            });
            tauri::async_runtime::spawn(async move {
                // Uma última mensagem pode estar a caminho.
                tokio::time::sleep(Duration::from_secs(10)).await;
                let bridge = app.state::<Bridge>();
                let mut channels = bridge.channels();
                opened.iter().for_each(|id| {
                    channels.remove(id);
                });
            });
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef";

    #[test]
    fn a_page_gets_what_it_missed_and_belongs_to_one_device() {
        let bridge = Bridge::default();
        let page = bridge.page("a", ID).unwrap();
        assert!(bridge.page("b", ID).is_none());
        assert!(bridge.page("a", "../x").is_none());
        for n in 0..3 {
            page.push(json!(n));
        }
        let all = page.since(0);
        assert_eq!(all.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [1, 2, 3]);
        // A página recebeu até a 2: a 3 vem de novo, com o mesmo número.
        let rest = page.since(3);
        assert_eq!((rest.len(), rest[0].0, &*rest[0].1), (1, 3, "2"));
        page.push(json!("nova"));
        assert_eq!(page.since(4)[0].0, 4);
        bridge.forget_device("a");
        assert!(bridge.page("b", ID).is_some());
    }

    #[test]
    fn channels_are_swapped_and_sensitive_commands_stay_out() {
        let bridge = Bridge::default();
        let page = bridge.page("a", ID).unwrap();
        let mut opened = vec![];
        let mut args = json!({ "onEvent": "__CHANNEL__:7", "text": "__CHANNEL__ é texto", "x": ["__CHANNEL__:8"] });
        adopt(&mut args, &page, &bridge, &mut opened);
        assert_eq!(opened.len(), 2);
        assert_eq!(args["onEvent"], format!("__CHANNEL__:{}", opened[0]));
        assert_eq!(args["text"], "__CHANNEL__ é texto");
        assert_eq!(bridge.channels()[&opened[1]].1, 8);
        assert!(allowed("send_message") && allowed("list_channels"));
        assert!(!allowed("celular_pair") && !allowed("plugin:dialog|open") && !allowed(""));
    }
}
