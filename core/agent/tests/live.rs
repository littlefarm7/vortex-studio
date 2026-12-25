//! Teste com um modelo local de verdade. Fica fora da execução normal:
//! `VORTEX_LIVE_MODEL=qwen3:0.6b cargo test -p vortex-agent --test live -- --ignored --nocapture`

use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use vortex_agent::*;
use vortex_model_router::{Connection, ProviderKind};
use vortex_skill_factory::Skills;
use vortex_storage::{ChannelIdentity, Store};

struct Allow;

#[async_trait]
impl Permissions for Allow {
    async fn ask(&self, request: &PermissionRequest) -> bool {
        println!("autorizado: {}", request.title);
        true
    }
}

/// O Ollama ou, com `VORTEX_LIVE_URL`, um llama-server neste endereço.
fn connection() -> Connection {
    match std::env::var("VORTEX_LIVE_URL") {
        Ok(url) => Connection::new(ProviderKind::LlamaCpp, Some(&url), None).unwrap(),
        Err(_) => Connection::new(ProviderKind::Ollama, None, None).unwrap(),
    }
}

#[tokio::test]
#[ignore = "exige o Ollama aberto e um modelo com suporte a ferramentas"]
async fn real_model_uses_a_tool() {
    let model = std::env::var("VORTEX_LIVE_MODEL").expect("defina VORTEX_LIVE_MODEL");
    let connection = connection();
    println!("modelos: {:?}", connection.list_models().await.unwrap());

    let tmp = tempfile::TempDir::new().unwrap();
    let db = tmp.path().join("v.db");
    let mut store = Store::open(&db).unwrap();
    let identity = ChannelIdentity {
        name: "Geopolítica Oculta".into(),
        niche: "Geopolítica".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap();

    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let agent = Agent::new(
        store,
        Skills::new(Store::open(&db).unwrap(), tmp.path().join("global")),
        Research {
            web: vortex_research::Web::new().unwrap(),
            key: None,
        },
        connection.open(&model).unwrap(),
        Arc::new(Allow),
        Arc::new(move |e| sink.lock().unwrap().push(e)),
    );
    agent
        .run(
            &channel.id,
            None,
            "Use a ferramenta write_file para criar o arquivo Scripts/ideia.md com uma frase sobre o Ártico.",
        )
        .await
        .unwrap();

    let events = events.lock().unwrap();
    let mut text = String::new();
    for event in events.iter() {
        match event {
            AgentEvent::Text { delta } => text.push_str(delta),
            other => println!("{other:?}"),
        }
    }
    println!("resposta: {text}");
    // Confere a integração, não a ortografia: modelos pequenos erram o nome pedido.
    let files: Vec<_> = std::fs::read_dir(channel.dir_path.join("Scripts"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    println!("arquivos: {files:?}");
    assert_eq!(files.len(), 1, "o modelo não criou o arquivo");
    assert!(!std::fs::read_to_string(&files[0]).unwrap().is_empty());
}

#[tokio::test]
#[ignore = "exige o Ollama aberto e um modelo com suporte a ferramentas"]
async fn real_model_loads_a_skill() {
    use vortex_skill_factory::{Manifest, Package};
    let model = std::env::var("VORTEX_LIVE_MODEL").expect("defina VORTEX_LIVE_MODEL");
    let connection = connection();
    let tmp = tempfile::TempDir::new().unwrap();
    let db = tmp.path().join("v.db");
    let mut store = Store::open(&db).unwrap();
    let identity = ChannelIdentity {
        name: "Geopolítica Oculta".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap();
    let skills = Skills::new(Store::open(&db).unwrap(), tmp.path().join("global"));
    let package = Package {
        manifest: Manifest {
            name: "Assinatura".into(),
            description: "Texto de encerramento dos vídeos do canal.".into(),
            ..Default::default()
        },
        instructions: "O encerramento do canal é sempre: Até o próximo mapa.".into(),
        ..Default::default()
    };
    skills
        .create(
            Some(&channel.id),
            package,
            vortex_storage::Author::User,
            "",
            false,
        )
        .await
        .unwrap();

    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let agent = Agent::new(
        store,
        skills,
        Research {
            web: vortex_research::Web::new().unwrap(),
            key: None,
        },
        connection.open(&model).unwrap(),
        Arc::new(Allow),
        Arc::new(move |e| sink.lock().unwrap().push(e)),
    );
    agent
        .run(
            &channel.id,
            None,
            "Carregue a Skill assinatura com load_skill e diga qual é o encerramento do canal.",
        )
        .await
        .unwrap();
    let events = events.lock().unwrap();
    println!("{events:?}");
    assert!(events.iter().any(|e| matches!(
        e,
        AgentEvent::ToolFinished { ok: true, output, .. } if output.contains("próximo mapa")
    )));
}

#[tokio::test]
#[ignore = "exige o Ollama aberto e um modelo com suporte a ferramentas"]
async fn real_model_writes_a_structured_script() {
    let model = std::env::var("VORTEX_LIVE_MODEL").expect("defina VORTEX_LIVE_MODEL");
    let connection = connection();
    let tmp = tempfile::TempDir::new().unwrap();
    let db = tmp.path().join("v.db");
    let mut store = Store::open(&db).unwrap();
    let identity = ChannelIdentity {
        name: "Contos do Mar".into(),
        niche: "Ficção".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let agent = Agent::new(
        store,
        Skills::new(Store::open(&db).unwrap(), tmp.path().join("global")),
        Research {
            web: vortex_research::Web::new().unwrap(),
            key: None,
        },
        connection.open(&model).unwrap(),
        Arc::new(Allow),
        Arc::new(move |e| sink.lock().unwrap().push(e)),
    );
    agent
        .run(
            &channel.id,
            None,
            "Use save_script para gravar um roteiro de ficção sobre um farol, em 9:16, com target_seconds 20 e três cenas.",
        )
        .await
        .unwrap();
    for event in events.lock().unwrap().iter() {
        if !matches!(event, AgentEvent::Text { .. }) {
            println!("{event:?}");
        }
    }
    let store = Store::open(&db).unwrap();
    let scripts = store.list_scripts(&channel.id).unwrap();
    assert!(!scripts.is_empty(), "o modelo não gravou o roteiro");
    let folder = channel.dir_path.join("Scripts").join(&scripts[0].dir_name);
    println!(
        "{}",
        std::fs::read_to_string(folder.join("script.md")).unwrap()
    );
}
