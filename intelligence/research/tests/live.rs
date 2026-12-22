//! Consulta os serviços reais: `cargo test -p vortex-research --test live -- --ignored --nocapture`

use vortex_research::*;

fn query(kind: SearchKind, text: &str, language: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        kind,
        language: language.into(),
        days: 30,
    }
}

#[tokio::test]
#[ignore = "usa a internet"]
async fn wikipedia_answers() {
    let web = Web::new().unwrap();
    let query = query(SearchKind::Encyclopedia, "Passagem do Nordeste", "pt");
    let wiki = web.search(&query, None).await.unwrap();
    println!("{:#?}", &wiki[..wiki.len().min(2)]);
    assert_eq!(wiki[0].title, "Passagem do Nordeste");
}

#[tokio::test]
#[ignore = "usa a internet"]
async fn gdelt_answers() {
    let web = Web::new().unwrap();
    let query = query(SearchKind::News, "arctic shipping", "en");
    let news = web.search(&query, None).await.unwrap();
    println!("{:#?}", &news[..news.len().min(3)]);
    assert!(!news.is_empty());
}

#[tokio::test]
#[ignore = "usa a internet"]
async fn real_page_is_read() {
    let web = Web::new().unwrap();
    let url = "https://pt.wikipedia.org/wiki/Passagem_do_Nordeste";
    let page = web.read(url).await.unwrap();
    println!("{} | {} | {}", page.title, page.publisher, page.date);
    println!("{}", page.text.chars().take(500).collect::<String>());
    assert!(page.text.contains("Oceano"));
}
