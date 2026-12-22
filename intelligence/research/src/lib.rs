//! Busca na internet e leitura de páginas públicas.
//!
//! Sem chave: notícias pelo GDELT e enciclopédia pela Wikipédia. A busca geral
//! na web usa o Brave Search, que é opcional e exige uma chave do usuário.

mod page;
mod search;

use std::{net::IpAddr, sync::Once, time::Duration};
use tokio::{sync::Mutex, time::Instant};

pub use page::Page;
pub use search::{SearchKind, SearchQuery, SearchResult, VideoInfo};

#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct WebError {
    pub code: &'static str,
    pub message: String,
}

pub(crate) fn error<T>(code: &'static str, message: impl Into<String>) -> Result<T, WebError> {
    Err(WebError {
        code,
        message: message.into(),
    })
}

/// Endereços dos serviços. `{lang}` é trocado pelo idioma.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub news: String,
    pub encyclopedia: String,
    pub web: String,
    /// Só para testes: substitui o oEmbed de todos os sites.
    pub video: Option<String>,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            news: "https://api.gdeltproject.org/api/v2/doc/doc".into(),
            encyclopedia: "https://{lang}.wikipedia.org/w/api.php".into(),
            web: "https://api.search.brave.com/res/v1/web/search".into(),
            video: None,
        }
    }
}

pub struct Web {
    http: reqwest::Client,
    endpoints: Endpoints,
    allow_private: bool,
}

/// O GDELT aceita um pedido a cada 5 segundos. Vale para todo o aplicativo.
static LAST_NEWS: Mutex<Option<Instant>> = Mutex::const_new(None);
const NEWS_INTERVAL: Duration = Duration::from_secs(5);

impl Web {
    pub fn new() -> Result<Self, WebError> {
        Self::build(Endpoints::default(), false)
    }

    /// Para testes: outros serviços e acesso a endereços locais.
    pub fn for_tests(endpoints: Endpoints) -> Result<Self, WebError> {
        Self::build(endpoints, true)
    }

    fn build(endpoints: Endpoints, allow_private: bool) -> Result<Self, WebError> {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "VortexStudio/",
                env!("CARGO_PKG_VERSION"),
                " (desktop app; user-initiated)"
            ))
            .timeout(Duration::from_secs(25))
            // Cada redirecionamento é conferido em `page`.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .or_else(|e| error("internal", e.to_string()))?;
        Ok(Self {
            http,
            endpoints,
            allow_private,
        })
    }

    /// Título e autor de um vídeo público, pelo oEmbed do próprio site.
    pub async fn video_info(&self, url: &str) -> Result<Option<VideoInfo>, WebError> {
        search::video_info(self, url).await
    }

    async fn wait_for_news_turn(&self) {
        let mut last = LAST_NEWS.lock().await;
        if let (Some(at), false) = (*last, self.allow_private) {
            tokio::time::sleep_until(at + NEWS_INTERVAL).await;
        }
        *last = Some(Instant::now());
    }
}

/// Endereços do próprio computador ou da rede local. Uma página da internet não
/// pode levar o agente a ler o roteador ou um serviço interno.
pub(crate) fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || a == 0
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4() {
                return is_private(v4.into());
            }
            let first = ip.segments()[0];
            ip.is_multicast() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses_are_recognized() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.1",
            "172.16.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_private(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "2606:4700::1111", "172.32.0.1"] {
            assert!(!is_private(ip.parse().unwrap()), "{ip}");
        }
    }
}
