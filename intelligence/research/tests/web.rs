//! Servidor local com respostas no formato dos serviços reais.

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use vortex_research::*;

const ARTICLE: &str = include_str!("article.html");

async fn serve() -> (Web, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut limited = false;
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0; 8192];
            let n = socket.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..n]).into_owned();
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, extra, kind, body) = if path.starts_with("/news")
                && path.contains("invalida")
            {
                (
                    "200 OK",
                    "",
                    "text/html",
                    "The specified phrase is too short.".into(),
                )
            } else if path.starts_with("/news") {
                assert!(
                    path.contains("sourcelang%3Aportuguese") && path.contains("timespan=3d"),
                    "{path}"
                );
                ("200 OK", "", "application/json", r#"{"articles":[
                    {"url":"https://ex.org/1","title":"Gelo recua","seendate":"20261220T101500Z","domain":"ex.org"},
                    {"url":"https://copia.org/1","title":"Gelo Recua","seendate":"20261220T101500Z","domain":"copia.org"},
                    {"url":"javascript:alert(1)","title":"Ruim","seendate":"","domain":""}]}"#.to_string())
            } else if path.starts_with("/pt/w/api.php") && path.contains("limite") {
                (
                    "429 Too Many Requests",
                    "retry-after: 90\r\n",
                    "text/plain",
                    String::new(),
                )
            } else if path.starts_with("/pt/w/api.php") && !std::mem::replace(&mut limited, true) {
                (
                    "429 Too Many Requests",
                    "retry-after: 0\r\n",
                    "text/plain",
                    String::new(),
                )
            } else if path.starts_with("/pt/w/api.php") {
                ("200 OK", "", "application/json", r#"{"query":{"search":[{"title":"Rota do Ártico","snippet":"A <span>rota</span>"}]}}"#.to_string())
            } else if path.starts_with("/brave") {
                assert!(request
                    .to_lowercase()
                    .contains("x-subscription-token: chave"));
                ("200 OK", "", "application/json", r#"{"web":{"results":[{"title":"A","url":"https://a.org","description":"<strong>b</strong>","meta_url":{"hostname":"a.org"}}]}}"#.to_string())
            } else if path.starts_with("/oembed") {
                assert!(path.contains("format=json"));
                (
                    "200 OK",
                    "",
                    "application/json",
                    r#"{"title":"Um vídeo","author_name":"Autora"}"#.to_string(),
                )
            } else if path == "/ir" {
                (
                    "302 Found",
                    "location: /artigo\r\n",
                    "text/html",
                    String::new(),
                )
            } else if path == "/volta" {
                (
                    "302 Found",
                    "location: /volta\r\n",
                    "text/html",
                    String::new(),
                )
            } else if path == "/artigo" {
                (
                    "200 OK",
                    "",
                    "text/html; charset=utf-8",
                    ARTICLE.to_string(),
                )
            } else if path == "/vazia" {
                (
                    "200 OK",
                    "",
                    "text/html",
                    "<html><body><div id=root></div></body></html>".into(),
                )
            } else {
                ("404 Not Found", "", "text/html", String::new())
            };
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all(head.as_bytes()).await.unwrap();
            socket.write_all(body.as_bytes()).await.unwrap();
        }
    });
    let web = Web::for_tests(Endpoints {
        news: format!("{base}/news"),
        encyclopedia: format!("{base}/{{lang}}/w/api.php"),
        web: format!("{base}/brave"),
        video: Some(format!("{base}/oembed")),
    });
    (web.unwrap(), base)
}

fn query(kind: SearchKind, text: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        kind,
        language: "pt".into(),
        days: 3,
    }
}

#[tokio::test]
async fn searches_each_service() {
    let (web, base) = serve().await;
    let news = web
        .search(&query(SearchKind::News, "ártico"), None)
        .await
        .unwrap();
    assert_eq!(news.len(), 1, "sem repetidas nem endereços inválidos");
    assert_eq!(
        (news[0].date.as_str(), news[0].publisher.as_str()),
        ("2026-12-20", "ex.org")
    );
    let err = web
        .search(&query(SearchKind::News, "invalida"), None)
        .await
        .unwrap_err();
    assert!(err.message.contains("too short"));

    let wiki = web
        .search(&query(SearchKind::Encyclopedia, "ártico"), None)
        .await
        .unwrap();
    assert_eq!(wiki[0].url, format!("{base}/wiki/Rota_do_%C3%81rtico"));
    assert_eq!(
        wiki[0].snippet, "A rota",
        "tenta de novo depois de aguardar"
    );
    let err = web
        .search(&query(SearchKind::Encyclopedia, "limite"), None)
        .await
        .unwrap_err();
    assert!(err.code == "rate_limit" && err.message.contains("90"));

    let missing = web
        .search(&query(SearchKind::Web, "x"), None)
        .await
        .unwrap_err();
    assert_eq!(missing.code, "missing_key");
    let found = web
        .search(&query(SearchKind::Web, "x"), Some("chave"))
        .await
        .unwrap();
    assert_eq!(found[0].snippet, "b");
}

#[tokio::test]
async fn video_links_are_identified() {
    let (web, _) = serve().await;
    let info = web
        .video_info("https://youtu.be/abc")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (info.title.as_str(), info.author.as_str()),
        ("Um vídeo", "Autora")
    );
    let real = Web::new().unwrap();
    assert_eq!(
        real.video_info("https://exemplo.com/v").await.unwrap(),
        None
    );
    assert_eq!(
        real.video_info("file:///x").await.unwrap_err().code,
        "invalid"
    );
}

#[tokio::test]
async fn reads_the_article_and_reports_failures() {
    let (web, base) = serve().await;
    let page = web.read(&format!("{base}/ir")).await.unwrap();
    assert_eq!(page.url, format!("{base}/artigo"));
    assert_eq!(page.title, "O gelo do Ártico recua");
    assert!(page.date.starts_with("2026-12-20"));
    assert!(page.text.contains("menor extensão"));
    assert!(
        !page.text.contains("Assine já"),
        "menu e propaganda ficam de fora"
    );
    for (path, code) in [
        ("/vazia", "no_text"),
        ("/nada", "provider"),
        ("/volta", "provider"),
    ] {
        assert_eq!(
            web.read(&format!("{base}{path}")).await.unwrap_err().code,
            code,
            "{path}"
        );
    }
}
