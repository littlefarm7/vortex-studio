use crate::{error, Web, WebError};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    #[default]
    News,
    Encyclopedia,
    Web,
}

#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    pub text: String,
    pub kind: SearchKind,
    /// Código de duas ou três letras, como `pt`. Vazio busca em qualquer idioma
    /// nas notícias e em português na enciclopédia.
    pub language: String,
    /// Só para notícias: últimos dias.
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub publisher: String,
    /// Como informada pelo serviço. Nas notícias, é quando o GDELT viu a página.
    pub date: String,
    pub snippet: String,
}

const LIMIT: usize = 12;
/// Maior espera, em segundos, quando um serviço pede para aguardar.
const MAX_WAIT: u64 = 30;

impl Web {
    /// `web_key` é a chave do Brave Search, usada só na busca geral.
    pub async fn search(
        &self,
        query: &SearchQuery,
        web_key: Option<&str>,
    ) -> Result<Vec<SearchResult>, WebError> {
        let text = query.text.trim();
        if text.is_empty() || text.chars().count() > 300 {
            return error("invalid", "A busca deve ter de 1 a 300 caracteres.");
        }
        let language = query.language.trim().to_lowercase();
        if !language.is_empty()
            && !((2..=3).contains(&language.len())
                && language.chars().all(|c| c.is_ascii_lowercase()))
        {
            return error(
                "invalid",
                "Informe o idioma com duas letras, como pt ou en.",
            );
        }
        let mut results = match query.kind {
            SearchKind::News => self.news(text, &language, query.days).await?,
            SearchKind::Encyclopedia => self.encyclopedia(text, &language).await?,
            SearchKind::Web => self.web(text, &language, web_key).await?,
        };
        results.retain(|r| r.url.starts_with("http://") || r.url.starts_with("https://"));
        results.truncate(LIMIT);
        Ok(results)
    }

    async fn news(
        &self,
        text: &str,
        language: &str,
        days: u32,
    ) -> Result<Vec<SearchResult>, WebError> {
        let name = match language {
            "pt" => "portuguese",
            "en" => "english",
            "es" => "spanish",
            "fr" => "french",
            "de" => "german",
            "it" => "italian",
            "ru" => "russian",
            "ar" => "arabic",
            "zh" => "chinese",
            _ => "",
        };
        let mut query = text.to_string();
        if !name.is_empty() {
            query.push_str(&format!(" sourcelang:{name}"));
        }
        let days = if days == 0 { 7 } else { days.min(90) };
        self.wait_for_news_turn().await;
        let body = self
            .json(
                "GDELT",
                &self.endpoints.news,
                &[
                    ("query", query.as_str()),
                    ("mode", "artlist"),
                    ("format", "json"),
                    ("sort", "hybridrel"),
                    ("maxrecords", "25"),
                    ("timespan", &format!("{days}d")),
                ],
                None,
            )
            .await?;
        // Sem resultados, o GDELT devolve um objeto vazio.
        let mut seen = std::collections::HashSet::new();
        Ok(items(&body, "/articles")
            .iter()
            .map(|a| SearchResult {
                title: field(a, "title"),
                url: field(a, "url"),
                publisher: field(a, "domain"),
                date: gdelt_date(&field(a, "seendate")),
                snippet: String::new(),
            })
            // A mesma notícia costuma sair em vários sites com o mesmo título.
            .filter(|r| !r.title.is_empty() && seen.insert(r.title.to_lowercase()))
            .collect())
    }

    async fn encyclopedia(
        &self,
        text: &str,
        language: &str,
    ) -> Result<Vec<SearchResult>, WebError> {
        let language = if language.is_empty() { "pt" } else { language };
        let endpoint = self.endpoints.encyclopedia.replace("{lang}", language);
        let body = self
            .json(
                "Wikipédia",
                &endpoint,
                &[
                    ("action", "query"),
                    ("list", "search"),
                    ("srsearch", text),
                    ("srlimit", "10"),
                    ("format", "json"),
                ],
                None,
            )
            .await?;
        Ok(items(&body, "/query/search")
            .iter()
            .filter_map(|p| {
                let title = field(p, "title");
                let mut url = Url::parse(&endpoint).ok()?;
                url.path_segments_mut()
                    .ok()?
                    .clear()
                    .push("wiki")
                    .push(&title.replace(' ', "_"));
                Some(SearchResult {
                    title,
                    url: url.into(),
                    publisher: "Wikipédia".into(),
                    date: String::new(),
                    snippet: strip_tags(&field(p, "snippet")),
                })
            })
            .collect())
    }

    async fn web(
        &self,
        text: &str,
        language: &str,
        key: Option<&str>,
    ) -> Result<Vec<SearchResult>, WebError> {
        let Some(key) = key.filter(|k| !k.trim().is_empty()) else {
            return error(
                "missing_key",
                "A busca geral na web exige uma chave do Brave Search, em Configurações. Notícias e enciclopédia funcionam sem chave.",
            );
        };
        let mut params = vec![("q", text), ("count", "12")];
        if !language.is_empty() {
            params.push((
                "search_lang",
                if language == "pt" { "pt-br" } else { language },
            ));
        }
        let body = self
            .json("Brave Search", &self.endpoints.web, &params, Some(key))
            .await?;
        Ok(items(&body, "/web/results")
            .iter()
            .map(|r| SearchResult {
                title: strip_tags(&field(r, "title")),
                url: field(r, "url"),
                publisher: r
                    .pointer("/meta_url/hostname")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                date: field(r, "age"),
                snippet: strip_tags(&field(r, "description")),
            })
            .collect())
    }

    async fn json(
        &self,
        service: &str,
        endpoint: &str,
        params: &[(&str, &str)],
        key: Option<&str>,
    ) -> Result<Value, WebError> {
        let url = Url::parse_with_params(endpoint, params)
            .or_else(|e| error("internal", e.to_string()))?;
        let mut waited = false;
        let response = loop {
            let mut request = self
                .http
                .get(url.clone())
                .header("accept", "application/json");
            if let Some(key) = key {
                request = request.header("X-Subscription-Token", key.trim());
            }
            let Ok(response) = request.send().await else {
                return error(
                    "unreachable",
                    format!(
                        "Não foi possível acessar {service}. Verifique sua conexão com a internet."
                    ),
                );
            };
            if response.status().as_u16() != 429 {
                break response;
            }
            // Espera o tempo pedido pelo serviço, uma única vez e só se for curto.
            let seconds = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                .unwrap_or(6);
            if waited || seconds > MAX_WAIT {
                return error(
                    "rate_limit",
                    format!("{service} está limitando os pedidos desta rede. Tente de novo em {seconds} s."),
                );
            }
            waited = true;
            tokio::time::sleep(Duration::from_secs(seconds + 1)).await;
        };
        match response.status().as_u16() {
            200 => {}
            401 | 403 | 422 if key.is_some() => {
                return error(
                    "authentication",
                    format!("{service} recusou o pedido. Confira a chave em Configurações."),
                )
            }
            status => {
                return error(
                    "provider",
                    format!("{service} respondeu com o erro {status}."),
                )
            }
        }
        let body = response.text().await.unwrap_or_default();
        serde_json::from_str(&body).or_else(|_| {
            // O GDELT explica consultas inválidas em texto simples, com código 200.
            let reason: String = body.trim().chars().take(200).collect();
            error(
                "provider",
                format!("{service} não aceitou a busca: {reason}"),
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VideoInfo {
    pub title: String,
    pub author: String,
}

/// `None` se o site não oferece oEmbed conhecido.
pub(crate) async fn video_info(web: &Web, url: &str) -> Result<Option<VideoInfo>, WebError> {
    let parsed = match Url::parse(url.trim()) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => u,
        _ => {
            return error(
                "invalid",
                "Informe um endereço completo, começando com https://.",
            )
        }
    };
    let host = parsed.host_str().unwrap_or_default();
    let is = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    let endpoint = match &web.endpoints.video {
        Some(test) => test.as_str(),
        None if is("youtube.com") || is("youtu.be") => "https://www.youtube.com/oembed",
        None if is("vimeo.com") => "https://vimeo.com/api/oembed.json",
        None if is("tiktok.com") => "https://www.tiktok.com/oembed",
        None => return Ok(None),
    };
    let params = [("url", parsed.as_str()), ("format", "json")];
    let body = web.json(host, endpoint, &params, None).await?;
    Ok(Some(VideoInfo {
        title: field(&body, "title"),
        author: field(&body, "author_name"),
    }))
}

fn items<'a>(body: &'a Value, pointer: &str) -> &'a [Value] {
    body.pointer(pointer)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn field(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .into()
}

/// `20261222T101500Z` vira `2026-12-22`.
fn gdelt_date(raw: &str) -> String {
    match raw.get(..8) {
        Some(d) if d.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..])
        }
        _ => String::new(),
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    for (entity, c) in [
        ("&quot;", "\""),
        ("&#039;", "'"),
        ("&#x27;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        out = out.replace(entity, c);
    }
    out.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_cleaned() {
        assert_eq!(gdelt_date("20261222T101500Z"), "2026-12-22");
        assert_eq!(gdelt_date("ontem"), "");
        assert_eq!(
            strip_tags("O <span class=\"x\">Ártico</span> &amp; o mar"),
            "O Ártico & o mar"
        );
    }
}
