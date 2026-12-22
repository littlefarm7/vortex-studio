use crate::{error, is_private, Web, WebError};
use dom_smoothie::{Config, Readability, TextMode};
use reqwest::{header, Url};
use serde::Serialize;
use std::net::IpAddr;

const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const MIN_TEXT: usize = 200;

/// Texto principal de uma página.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    /// Endereço final, depois dos redirecionamentos.
    pub url: String,
    pub title: String,
    pub publisher: String,
    /// Data de publicação informada pela página, se houver.
    pub date: String,
    pub text: String,
}

impl Web {
    pub async fn read(&self, address: &str) -> Result<Page, WebError> {
        let mut url = match Url::parse(address.trim()) {
            Ok(url) => url,
            Err(_) => {
                return error(
                    "invalid",
                    "Informe um endereço completo, começando com https://.",
                )
            }
        };
        for _ in 0..=MAX_REDIRECTS {
            self.check_address(&url).await?;
            let host = url.host_str().unwrap_or_default().to_string();
            let request = self
                .http
                .get(url.clone())
                .header(header::ACCEPT, "text/html,text/plain;q=0.8");
            let Ok(response) = request.send().await else {
                return error("unreachable", format!("Não foi possível acessar {host}."));
            };
            let status = response.status();
            if status.is_redirection() {
                let next = response
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|l| l.to_str().ok())
                    .and_then(|l| url.join(l).ok());
                match next {
                    Some(next) => url = next,
                    None => return error("provider", format!("{host} redirecionou sem destino.")),
                }
                continue;
            }
            if !status.is_success() {
                return error(
                    "provider",
                    format!("{host} respondeu com o erro {}.", status.as_u16()),
                );
            }
            return self.extract(url, response).await;
        }
        error("provider", "A página redirecionou vezes demais.")
    }

    async fn extract(&self, url: Url, mut response: reqwest::Response) -> Result<Page, WebError> {
        let kind = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/html")
            .to_lowercase();
        let html = kind.contains("html");
        if !html && !kind.starts_with("text/plain") {
            return error(
                "unsupported",
                format!("Este endereço não é uma página de texto ({kind})."),
            );
        }
        let mut bytes = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => bytes.extend_from_slice(&chunk),
                Ok(None) => break,
                Err(_) => return error("unreachable", "A página foi interrompida antes do fim."),
            }
            if bytes.len() > MAX_BYTES {
                return error("too_large", "A página passa de 5 MB.");
            }
        }
        let body = decode(&bytes, &kind);
        let publisher = url
            .host_str()
            .unwrap_or_default()
            .trim_start_matches("www.")
            .to_string();
        if !html {
            return Ok(Page {
                title: publisher.clone(),
                url: url.into(),
                publisher,
                date: String::new(),
                text: body.trim().into(),
            });
        }
        let config = Config {
            text_mode: TextMode::Formatted,
            ..Default::default()
        };
        let article =
            Readability::new(body, Some(url.as_str()), Some(config)).and_then(|mut r| r.parse());
        let article = match article {
            Ok(a) if a.text_content.trim().chars().count() >= MIN_TEXT => a,
            _ => {
                return error(
                    "no_text",
                    "A página não tem texto legível. Ela pode exigir login ou só funcionar em um navegador.",
                )
            }
        };
        Ok(Page {
            url: url.into(),
            title: article.title.trim().into(),
            publisher: article.site_name.unwrap_or(publisher),
            date: article.published_time.unwrap_or_default(),
            text: article.text_content.trim().into(),
        })
    }

    async fn check_address(&self, url: &Url) -> Result<(), WebError> {
        if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() {
            return error("invalid", "Só é possível ler endereços http e https.");
        }
        let host = url
            .host_str()
            .unwrap_or_default()
            .trim_matches(['[', ']'])
            .to_string();
        if host.is_empty() {
            return error("invalid", "O endereço não tem um site.");
        }
        if self.allow_private {
            return Ok(());
        }
        let private = match host.parse::<IpAddr>() {
            Ok(ip) => is_private(ip),
            // Sem resposta do DNS, a conexão falha adiante ou passa por um proxy.
            Err(_) => {
                host == "localhost"
                    || tokio::net::lookup_host((host.as_str(), 443))
                        .await
                        .is_ok_and(|mut found| found.any(|a| is_private(a.ip())))
            }
        };
        if private {
            return error("forbidden", format!("{host} é um endereço da rede local."));
        }
        Ok(())
    }
}

/// Usa a codificação do cabeçalho ou da própria página. Sites antigos ainda usam
/// ISO-8859-1, que lida como UTF-8 perde os acentos.
fn decode(bytes: &[u8], content_type: &str) -> String {
    let label = |text: &str| {
        let rest = text.split_once("charset=")?.1;
        let rest = rest.trim_start_matches(['"', '\'']);
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && !"-_:".contains(c))
            .unwrap_or(rest.len());
        encoding_rs::Encoding::for_label(&rest.as_bytes()[..end])
    };
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_lowercase();
    let encoding = label(content_type)
        .or_else(|| label(&head))
        .unwrap_or(encoding_rs::UTF_8);
    encoding.decode(bytes).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_encodings_keep_accents() {
        assert_eq!(
            decode(b"a\xe7\xe3o", "text/html; charset=ISO-8859-1"),
            "ação"
        );
        let html = b"<meta charset=\"windows-1252\">a\xe7\xe3o";
        assert!(decode(html, "text/html").ends_with("ação"));
        assert_eq!(decode("ação".as_bytes(), "text/html"), "ação");
    }

    #[tokio::test]
    async fn local_network_is_refused() {
        let web = Web::new().unwrap();
        for bad in [
            "http://127.0.0.1/",
            "http://localhost:8080",
            "http://[::1]/",
            "http://192.168.0.1",
            "http://2130706433/",
        ] {
            assert_eq!(web.read(bad).await.unwrap_err().code, "forbidden", "{bad}");
        }
        for bad in [
            "file:///etc/passwd",
            "exemplo.com",
            "https://a:b@exemplo.com",
        ] {
            assert_eq!(web.read(bad).await.unwrap_err().code, "invalid", "{bad}");
        }
    }
}
