//! O modelo aqui é um roteiro fixo: estes testes verificam o agente, não a IA.

use async_trait::async_trait;
use serde_json::json;
use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};
use tempfile::TempDir;
use vortex_agent::*;
use vortex_model_router::*;
use vortex_research::{Endpoints, Web};
use vortex_skill_factory::Skills;
use vortex_storage::{ChannelIdentity, Store};

type Seen = Arc<Mutex<Vec<(String, Vec<ChatMessage>)>>>;

struct Script {
    tools: Arc<Mutex<usize>>,
    steps: Mutex<VecDeque<StepOutput>>,
    seen: Seen,
    context: usize,
}

#[async_trait]
impl ChatModel for Script {
    async fn step(&self, r: StepRequest<'_>, on_text: TextSink) -> Result<StepOutput, ModelError> {
        *self.tools.lock().unwrap() = r
            .tools
            .iter()
            .map(|t| t.name.len() + t.description.len() + t.schema.to_string().len())
            .sum();
        self.seen
            .lock()
            .unwrap()
            .push((r.system.into(), r.messages.to_vec()));
        let out = self.steps.lock().unwrap().pop_front();
        let out = out.ok_or_else(|| ModelError::new("unreachable", "sem conexão"))?;
        on_text(&out.turn.text);
        Ok(out)
    }
    async fn context_tokens(&self) -> usize {
        self.context
    }
    async fn look(&self, prompt: &str, images: Vec<Vec<u8>>) -> Result<String, ModelError> {
        assert!(
            prompt.contains("quadros 1, 2") && images.iter().all(|i| i.starts_with(&[0xff, 0xd8]))
        );
        Ok("Quadro 1: vermelho. Quadro 2: azul.".into())
    }
}

struct Answer(bool);

#[async_trait]
impl Permissions for Answer {
    async fn ask(&self, _: &PermissionRequest) -> bool {
        self.0
    }
}

struct Never;

#[async_trait]
impl Permissions for Never {
    async fn ask(&self, _: &PermissionRequest) -> bool {
        std::future::pending().await
    }
}

fn say(text: &str) -> StepOutput {
    StepOutput {
        turn: AssistantTurn::new(text, vec![]),
        finish: Finish::Complete,
    }
}

fn call(name: &str, input: serde_json::Value) -> StepOutput {
    let call = ToolCall {
        id: format!("id-{name}"),
        name: name.into(),
        input,
    };
    StepOutput {
        turn: AssistantTurn::new("", vec![call]),
        finish: Finish::Complete,
    }
}

struct Fixture {
    tmp: TempDir,
    channel: String,
    dir: PathBuf,
    seen: Seen,
    events: Arc<Mutex<Vec<AgentEvent>>>,
    endpoints: Endpoints,
    tools: Arc<Mutex<usize>>,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
        let identity = ChannelIdentity {
            name: "Geopolítica Oculta".into(),
            niche: "Geopolítica".into(),
            ..Default::default()
        };
        let ch = store.create_channel(&identity, tmp.path()).unwrap();
        Self {
            channel: ch.id,
            dir: ch.dir_path,
            tmp,
            seen: Default::default(),
            events: Default::default(),
            endpoints: Endpoints::default(),
            tools: Default::default(),
        }
    }
    fn store(&self) -> Store {
        Store::open(&self.tmp.path().join("v.db")).unwrap()
    }
    fn agent(&self, steps: Vec<StepOutput>, permissions: impl Permissions + 'static) -> Agent {
        let events = self.events.clone();
        Agent::new(
            self.store(),
            Skills::new(self.store(), self.tmp.path().join("global")),
            Research {
                web: Web::for_tests(self.endpoints.clone()).unwrap(),
                key: None,
            },
            Box::new(Script {
                steps: Mutex::new(steps.into()),
                tools: self.tools.clone(),
                seen: self.seen.clone(),
                context: 32768,
            }),
            Arc::new(permissions),
            Arc::new(move |e| events.lock().unwrap().push(e)),
        )
    }
    async fn run(&self, steps: Vec<StepOutput>, allow: bool) {
        self.agent(steps, Answer(allow))
            .run(&self.channel, None, "Faça")
            .await
            .unwrap();
    }
    fn asked(&self) -> usize {
        let is = |e: &&AgentEvent| matches!(e, AgentEvent::PermissionNeeded(_));
        self.events.lock().unwrap().iter().filter(is).count()
    }
    fn last_result(&self) -> ToolResult {
        let seen = self.seen.lock().unwrap();
        match seen.last().unwrap().1.last().unwrap() {
            ChatMessage::ToolResults { results } => results[0].clone(),
            other => panic!("{other:?}"),
        }
    }
    fn conversation(&self) -> String {
        self.store().list_conversations(&self.channel).unwrap()[0]
            .id
            .clone()
    }
    fn stored(&self) -> usize {
        self.store()
            .list_messages(&self.channel, &self.conversation())
            .unwrap()
            .len()
    }
}

#[tokio::test]
async fn agente_exclui_videos_so_com_autorizacao_e_restaura_da_lixeira() {
    let f = Fixture::new();
    let project = f
        .store()
        .create_project(
            &f.channel,
            "Vídeo para excluir",
            vortex_storage::Format::Landscape,
        )
        .unwrap();
    // Sem autorização, a exclusão é recusada e nada muda.
    f.run(
        vec![
            call(
                "video_manage",
                json!({"action": "delete", "ids": [project.id]}),
            ),
            say("Não autorizado"),
        ],
        false,
    )
    .await;
    assert_eq!(f.store().list_projects().unwrap().len(), 1);
    assert_eq!(f.asked(), 1);
    assert_eq!(
        f.last_result().content,
        "O usuário não autorizou esta operação. Nada foi alterado."
    );

    // Com autorização, o vídeo vai para a lixeira e pode ser restaurado.
    let f2 = Fixture::new();
    let project2 = f2
        .store()
        .create_project(
            &f2.channel,
            "Outro vídeo",
            vortex_storage::Format::Landscape,
        )
        .unwrap();
    f2.run(
        vec![
            call(
                "video_manage",
                json!({"action": "delete", "ids": [project2.id]}),
            ),
            call("trash_manage", json!({"action": "list"})),
            say("Excluído"),
        ],
        true,
    )
    .await;
    assert!(f2.store().list_projects().unwrap().is_empty());
    let items = f2.store().list_trash().unwrap();
    assert_eq!(items.len(), 1);
    assert!(f2.last_result().content.contains("Outro vídeo"));
    let restored = f2.store().restore_trash(items[0].id).unwrap();
    assert_eq!(restored.item.kind, "video");
    assert_eq!(f2.store().list_projects().unwrap().len(), 1);
}

#[tokio::test]
async fn writes_new_file_without_asking_and_records_it() {
    let f = Fixture::new();
    let input = json!({"path": "Scripts/a.md", "content": "Olá"});
    f.run(vec![call("write_file", input), say("Pronto")], true)
        .await;
    assert_eq!(
        fs::read_to_string(f.dir.join("Scripts/a.md")).unwrap(),
        "Olá"
    );
    assert_eq!(f.asked(), 0);
    assert_eq!(f.stored(), 4);
    assert!(f.seen.lock().unwrap()[0].0.contains("Nicho: Geopolítica"));
    let events = f.store().list_events(&f.channel, 10).unwrap();
    assert_eq!(events[0].kind, "file_created");
}

#[tokio::test]
async fn replacing_and_commands_need_permission() {
    let f = Fixture::new();
    fs::write(f.dir.join("Scripts/a.md"), "original").unwrap();
    let replace = || {
        call(
            "write_file",
            json!({"path": "Scripts/a.md", "content": "novo"}),
        )
    };
    f.run(vec![replace(), say("ok")], false).await;
    assert_eq!(
        fs::read_to_string(f.dir.join("Scripts/a.md")).unwrap(),
        "original"
    );
    assert!(f.last_result().is_error);
    f.run(vec![replace(), say("ok")], true).await;
    assert_eq!(
        fs::read_to_string(f.dir.join("Scripts/a.md")).unwrap(),
        "novo"
    );

    let cargo = || {
        call(
            "run_command",
            json!({"program": "cargo", "args": ["--version"]}),
        )
    };
    f.run(vec![cargo(), say("ok")], false).await;
    assert!(f.last_result().content.contains("não autorizou"));
    f.run(vec![cargo(), say("ok")], true).await;
    assert!(f.last_result().content.contains("código 0"));
    assert_eq!(f.asked(), 4);
}

#[tokio::test]
async fn bad_calls_return_to_the_model_as_errors() {
    let f = Fixture::new();
    for bad in [
        call("read_file", json!({"path": "../v.db"})),
        call("read_file", json!({})),
        call("apagar_tudo", json!({})),
        call(
            "run_command",
            json!({"program": "ls", "args": [], "folder": "../"}),
        ),
        call(
            "write_file",
            json!({"path": ".vortex-channel.json", "content": "x"}),
        ),
    ] {
        f.run(vec![bad, say("ok")], true).await;
        assert!(f.last_result().is_error);
    }
    assert_eq!(f.asked(), 0, "um pedido inválido não chega ao usuário");
}

#[tokio::test]
async fn incomplete_answers_never_run_tools() {
    let f = Fixture::new();
    let mut step = call("write_file", json!({"path": "x.md", "content": "cort"}));
    step.finish = Finish::Truncated;
    f.run(vec![step], true).await;
    assert!(!f.dir.join("x.md").exists());
    let events = f.events.lock().unwrap();
    assert!(matches!(events.last(), Some(AgentEvent::Notice { .. })));
}

#[tokio::test]
async fn cancelled_turn_can_be_continued() {
    let f = Fixture::new();
    let agent = f.agent(
        vec![call("run_command", json!({"program": "cargo", "args": []}))],
        Never,
    );
    let turn = agent.run(&f.channel, None, "Execute");
    assert!(tokio::time::timeout(Duration::from_millis(200), turn)
        .await
        .is_err());

    let id = f.conversation();
    f.agent(vec![say("Continuando")], Answer(true))
        .run(&f.channel, Some(&id), "E agora?")
        .await
        .unwrap();
    let seen = f.seen.lock().unwrap();
    let sent = &seen.last().unwrap().1;
    assert_eq!(sent.len(), 4);
    assert!(matches!(&sent[2], ChatMessage::ToolResults { results } if results[0].is_error));
}

#[tokio::test]
async fn failed_model_keeps_the_message_and_retry_merges_it() {
    let f = Fixture::new();
    let err = f
        .agent(vec![], Answer(true))
        .run(&f.channel, None, "Um")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "unreachable");
    let id = f.conversation();
    f.agent(vec![say("Oi")], Answer(true))
        .run(&f.channel, Some(&id), "Dois")
        .await
        .unwrap();
    let seen = f.seen.lock().unwrap();
    assert_eq!(
        seen.last().unwrap().1,
        [ChatMessage::User {
            text: "Um\n\nDois".into()
        }]
    );
}

#[tokio::test]
async fn old_messages_are_trimmed_with_a_notice() {
    let f = Fixture::new();
    f.run(vec![say(&"a".repeat(120_000))], true).await;
    let id = f.conversation();
    f.agent(vec![say("ok")], Answer(true))
        .run(&f.channel, Some(&id), "Nova")
        .await
        .unwrap();
    assert_eq!(f.seen.lock().unwrap().last().unwrap().1.len(), 1);
    assert_eq!(f.stored(), 4, "o histórico gravado continua completo");
}

#[tokio::test]
async fn the_same_error_again_and_again_stops_the_agent() {
    let f = Fixture::new();
    let bad = || call("read_file", json!({"path": "Scripts/nada.md"}));
    f.run((0..50).map(|_| bad()).collect(), true).await;
    assert_eq!(f.seen.lock().unwrap().len(), 4);
    // Um erro diferente no meio mostra que o modelo ainda está tentando.
    let f = Fixture::new();
    let other = || call("read_file", json!({"path": "Scripts/outro.md"}));
    f.run(
        vec![bad(), bad(), bad(), other(), bad(), bad(), say("ok")],
        true,
    )
    .await;
    assert_eq!(f.seen.lock().unwrap().len(), 7);
}

#[tokio::test]
async fn endless_tool_loop_stops() {
    let f = Fixture::new();
    f.run(
        (0..50).map(|_| call("list_files", json!({}))).collect(),
        true,
    )
    .await;
    assert_eq!(f.seen.lock().unwrap().len(), 50);
}

#[tokio::test]
async fn memory_reaches_the_next_conversation() {
    let f = Fixture::new();
    f.run(
        vec![
            call("save_memory", json!({"content": "Vídeos de 8 minutos"})),
            say("ok"),
        ],
        true,
    )
    .await;
    f.run(vec![say("ok")], true).await;
    assert!(f
        .seen
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .0
        .contains("Vídeos de 8 minutos"));
}

#[tokio::test]
async fn agent_creates_tests_and_uses_a_skill() {
    let f = Fixture::new();
    let skill = || {
        call(
            "save_skill",
            json!({
                "skill": "contagem",
                "name": "Contagem",
                "description": "Conta palavras de um roteiro.",
                "instructions": "Execute scripts/conta.py com o caminho do roteiro.",
                "files": [
                    {"path": "scripts/conta.py", "content": "import sys\ndef conta(t):\n    return len(t.split())\nif __name__ == '__main__':\n    print(conta(open(sys.argv[1]).read()))\n"},
                    {"path": "tests/test.py", "content": "import sys\nsys.path.insert(0, 'scripts')\nfrom conta import conta\nassert conta('a b') == 2\n"}
                ],
                "test": "tests/test.py"
            }),
        )
    };
    f.run(vec![skill(), say("ok")], false).await;
    assert!(
        !f.dir.join("Skills/contagem").exists(),
        "negada não grava nada"
    );

    f.run(vec![skill(), say("ok")], true).await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);

    fs::write(f.dir.join("Scripts/a.md"), "um dois três").unwrap();
    let script =
        json!({"skill": "contagem", "script": "scripts/conta.py", "args": ["Scripts/a.md"]});
    f.run(
        vec![
            call("load_skill", json!({"skill": "contagem"})),
            call("run_skill_script", script.clone()),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(
        f.last_result().content.contains("Saída:\n3"),
        "{}",
        f.last_result().content
    );
    assert!(f
        .seen
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .0
        .contains("- contagem: Contagem."));
    // Executar não altera a versão: ela continua carregando.
    f.run(vec![call("run_skill_script", script), say("ok")], true)
        .await;
    assert!(!f.last_result().is_error);

    // Atualização parcial mantém o resto; reprovada não substitui a boa.
    let broken = json!({"skill": "contagem", "files": [{"path": "scripts/conta.py", "content": "def conta(t):\n    return 0\n"}]});
    f.run(vec![call("save_skill", broken), say("ok")], true)
        .await;
    assert!(f.last_result().content.contains("reprovada"));
    f.run(
        vec![call("load_skill", json!({"skill": "contagem"})), say("ok")],
        true,
    )
    .await;
    assert!(f.last_result().content.contains("(versão 1)"));
}

#[tokio::test]
async fn skill_tools_stay_inside_the_skill() {
    let f = Fixture::new();
    for bad in [
        call("load_skill", json!({"skill": "inexistente"})),
        call(
            "write_file",
            json!({"path": "Skills/x/v1/SKILL.md", "content": "x"}),
        ),
        call(
            "save_skill",
            json!({"skill": "fuga", "description": "d", "instructions": "Instruções longas o suficiente.", "files": [{"path": "../../x", "content": ""}]}),
        ),
    ] {
        f.run(vec![bad, say("ok")], true).await;
        assert!(f.last_result().is_error);
    }
    assert!(!f.dir.join("x").exists());
}

/// Serve uma busca de notícias com um resultado e a página dele.
async fn news_site() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let url = base.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 4096];
            let n = socket.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..n]).into_owned();
            let (kind, body) = if request.starts_with("GET /news") {
                let body = json!({"articles": [{"url": format!("{url}/artigo"), "title": "Gelo recua", "seendate": "20261220T000000Z", "domain": "ex.org"}]});
                ("application/json", body.to_string())
            } else {
                let text =
                    "O gelo recuou neste ano, segundo este texto fictício de teste. ".repeat(8);
                ("text/html", format!("<html><head><title>Gelo recua</title></head><body><article><p>{text}</p><p>{text}</p></article></body></html>"))
            };
            let head = format!("HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            socket.write_all((head + &body).as_bytes()).await.unwrap();
        }
    });
    base
}

#[tokio::test]
async fn research_becomes_topic_script_and_video() {
    let mut f = Fixture::new();
    let base = news_site().await;
    f.endpoints.news = format!("{base}/news");
    let scene = |status: &str| {
        json!({
            "section": "hook", "narration": "O gelo recuou.", "visual": "Mapa", "duration_seconds": 5,
            "claims": [{"text": "O gelo recuou", "status": status, "sources": [1]}]
        })
    };
    let script = |status: &str| {
        call(
            "save_script",
            json!({"title": "Ártico", "format": "9:16", "target_seconds": 10, "topic_id": 1, "scenes": [scene(status), scene(status)]}),
        )
    };

    f.run(
        vec![
            call("web_search", json!({"query": "ártico", "kind": "news"})),
            say("ok"),
        ],
        false,
    )
    .await;
    assert!(
        f.last_result().content.contains("[1] Gelo recua"),
        "{}",
        f.last_result().content
    );
    f.run(
        vec![
            call("save_topic", json!({"title": "Gelo", "sources": [1]})),
            script("confirmed"),
            say("ok"),
        ],
        false,
    )
    .await;
    assert!(f
        .last_result()
        .content
        .contains("nenhuma fonte dela foi lida"));

    // O endereço veio da busca: não precisa de autorização.
    f.run(
        vec![
            call("fetch_page", json!({"url": format!("{base}/artigo")})),
            script("confirmed"),
            say("ok"),
        ],
        false,
    )
    .await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);
    assert_eq!(f.asked(), 0);

    // Um id inventado não impede criar, mas não serve para editar.
    f.run(
        vec![
            call("save_script", json!({"id": 99, "notes": "x"})),
            say("ok"),
        ],
        false,
    )
    .await;
    assert!(f.last_result().content.contains("sem id"));
    let invented = json!({"id": 99, "title": "Novo", "format": "16:9", "target_seconds": 5, "scenes": [scene("uncertain")]});
    f.run(vec![call("save_script", invented), say("ok")], false)
        .await;
    assert!(f
        .last_result()
        .content
        .contains("Roteiro 2 gravado, versão 1"));

    let edit = json!({"id": 1, "scenes": [{"number": 2, "section": "ending", "narration": "Fim.", "visual": "Mar", "duration_seconds": 5}, {"section": "ending", "narration": "Extra.", "visual": "Céu", "duration_seconds": 2}], "remove_scenes": [1]});
    f.run(
        vec![
            call("save_script", edit),
            call("create_video_from_script", json!({"script_id": 1})),
            say("ok"),
        ],
        false,
    )
    .await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);
    let board = fs::read_to_string(f.dir.join("Projects/Video-001/storyboard.json")).unwrap();
    let board: serde_json::Value = serde_json::from_str(&board).unwrap();
    let narration: Vec<_> = board["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["narration"].as_str().unwrap())
        .collect();
    assert_eq!(narration, ["Fim.", "Extra."]);
}

#[tokio::test]
async fn unknown_addresses_need_permission() {
    let f = Fixture::new();
    let base = news_site().await;
    let url = format!("{base}/artigo?dados=segredo");
    f.run(
        vec![call("fetch_page", json!({"url": url})), say("ok")],
        false,
    )
    .await;
    assert!(f.last_result().content.contains("não autorizou"));
    assert_eq!(f.asked(), 1);
    let agent = f.agent(
        vec![call("fetch_page", json!({"url": url})), say("ok")],
        Answer(false),
    );
    agent
        .run(&f.channel, None, &format!("Leia ({url})."))
        .await
        .unwrap();
    assert!(!f.last_result().is_error, "o usuário escreveu o endereço");
    assert_eq!(f.asked(), 1);
}

#[tokio::test]
async fn reference_becomes_blueprint_and_skill() {
    let f = Fixture::new();
    let clip = f.tmp.path().join("clipe.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=160x90:d=1",
            "-f",
            "lavfi",
            "-i",
            "color=blue:s=160x90:d=1",
        ])
        .args(["-filter_complex", "concat=n=2:v=1", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(made.success());
    let store = Mutex::new(f.store());
    vortex_video_analysis::add_file(&store, &f.channel, &clip)
        .await
        .unwrap();

    let blueprint = json!({"title": "Cores", "references": [1], "interpretation": {
        "visual": {"colors": "Fundos chapados"},
        "techniques": [{"name": "Fundo", "how": "Uma cor por plano"}]
    }});
    f.run(
        vec![
            call("analyze_reference", json!({"id": 1})),
            call("save_blueprint", blueprint.clone()),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(
        f.last_result().content.contains("view_frames"),
        "{}",
        f.last_result().content
    );
    f.run(
        vec![
            call(
                "view_frames",
                json!({"id": 1, "frames": [1, 2], "question": "Cores?"}),
            ),
            call("save_blueprint", blueprint),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);
    assert_eq!(f.asked(), 0);

    // Uma atualização parcial mantém o que já estava escrito.
    let more = json!({"id": 1, "interpretation": {"visual": {"camera": "Fixa"}}});
    f.run(
        vec![
            call("save_blueprint", more),
            call("get_blueprint", json!({"id": 1})),
            say("ok"),
        ],
        true,
    )
    .await;
    let text = f.last_result().content;
    assert!(
        text.contains("Fundos chapados")
            && text.contains("Câmera: Fixa")
            && text.contains("Uma cor por plano")
    );

    // Cada gravação atualizou a Skill, sem pedir nada, e o primeiro molde já é o do canal.
    let mold = f.store().list_blueprints(&f.channel).unwrap().remove(0);
    assert!(mold.is_mold && mold.skill_id.is_some());
    f.run(
        vec![
            call("load_skill", json!({"skill": "producao-cores"})),
            say("ok"),
        ],
        true,
    )
    .await;
    let skill = f.last_result().content;
    assert!(skill.contains("Uma cor por plano") && skill.contains("Fixa"));
    assert_eq!(f.asked(), 0);
}

/// Conta as consultas. As seis primeiras só respondem quando todas estiverem abertas.
struct Looks {
    total: AtomicUsize,
    together: tokio::sync::Barrier,
}

struct Vision(Arc<Looks>);

#[async_trait]
impl ChatModel for Vision {
    async fn step(&self, _: StepRequest<'_>, _: TextSink) -> Result<StepOutput, ModelError> {
        unreachable!()
    }
    async fn context_tokens(&self) -> usize {
        8_000
    }
    async fn look(&self, _: &str, images: Vec<Vec<u8>>) -> Result<String, ModelError> {
        assert!(images.iter().all(|i| i.starts_with(&[0xff, 0xd8])));
        if self.0.total.fetch_add(1, SeqCst) < 6 {
            let wait = std::time::Duration::from_secs(60);
            tokio::time::timeout(wait, self.0.together.wait())
                .await
                .expect("as consultas saem juntas, e não uma depois da outra");
        }
        Ok("Fundo chapado.".into())
    }
}

#[tokio::test]
async fn references_are_seen_once_and_all_together() {
    let f = Fixture::new();
    let clip = f.tmp.path().join("clipe.mp4");
    let filter = "testsrc=s=160x90:d=3[a];color=blue:s=160x90:d=2[b];[a][b]concat=n=2:v=1";
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-filter_complex", filter])
        .args(["-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(made.success());
    let store = Mutex::new(f.store());
    for _ in 0..2 {
        vortex_video_analysis::add_file(&store, &f.channel, &clip)
            .await
            .unwrap();
    }
    let looks = Arc::new(Looks {
        total: AtomicUsize::new(0),
        together: tokio::sync::Barrier::new(6),
    });
    let study = || call("study_references", json!({"ids": [1, 2, 1]}));
    let ask = || {
        call(
            "view_frames",
            json!({"id": 1, "seconds": [1.0], "question": "Cor?"}),
        )
    };
    let run = |steps| {
        let agent = f
            .agent(steps, Answer(false))
            .with_vision(Some(Box::new(Vision(looks.clone()))));
        let channel = f.channel.clone();
        async move { agent.run(&channel, None, "Faça").await.unwrap() }
    };
    run(vec![study(), say("ok")]).await;
    let text = f.last_result().content;
    for part in [
        "[1]",
        "[2]",
        "## Movimento",
        "## Detalhes",
        "Planos",
        "save_blueprint",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // Três consultas por vídeo, todas abertas juntas.
    assert_eq!(looks.total.load(SeqCst), 6);

    // Em outro pedido, nada é visto de novo, nem pela visão geral.
    let whole = call("view_frames", json!({"id": 1, "question": "Estilo?"}));
    run(vec![study(), whole, say("ok")]).await;
    assert!(f.last_result().content.contains("## Movimento"));
    assert_eq!(looks.total.load(SeqCst), 6);

    // Dúvidas têm limite.
    run(vec![ask(), ask(), ask(), say("ok")]).await;
    assert!(f.last_result().is_error && f.last_result().content.contains("save_blueprint"));
    assert_eq!(looks.total.load(SeqCst), 8);

    // Sem números, entram todas as do canal, e nenhuma some do molde, mesmo que o modelo esqueça.
    let blueprint = json!({"title": "Completo", "references": [1], "interpretation": {
        "techniques": [{"name": "Fundo", "how": "Uma cor por plano"}]
    }});
    run(vec![
        call("study_references", json!({})),
        call("save_blueprint", blueprint),
        say("ok"),
    ])
    .await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);
    assert_eq!(looks.total.load(SeqCst), 8);
    let mold = f.store().list_blueprints(&f.channel).unwrap().remove(0);
    let doc = vortex_video_analysis::load(&f.store(), &f.channel, mold.id).unwrap();
    assert_eq!(doc.measured.references.len(), 2);

    // Outro arquivo pede outro estudo.
    let other = f.tmp.path().join("outro.mp4");
    std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&clip)
        .args(["-t", "4", "-pix_fmt", "yuv420p"])
        .arg(&other)
        .status()
        .unwrap();
    vortex_video_analysis::attach_file(&store, &f.channel, 1, &other)
        .await
        .unwrap();
    run(vec![study(), say("ok")]).await;
    assert_eq!(looks.total.load(SeqCst), 11);
}

#[tokio::test]
async fn agent_plans_the_scenes_of_a_video() {
    let f = Fixture::new();
    let scene = json!({"section": "hook", "narration": "O gelo recuou.", "visual": "Mapa", "duration_seconds": 5});
    let script =
        json!({"title": "Ártico", "format": "16:9", "target_seconds": 5, "scenes": [scene]});
    f.run(
        vec![
            call("save_script", script),
            call("create_video_from_script", json!({"script_id": 1})),
            call("get_production", json!({"video": 1})),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(
        f.last_result().content.contains("Só tem fundo"),
        "{}",
        f.last_result().content
    );

    let plan = |layer: serde_json::Value| {
        call(
            "save_production",
            json!({"video": 1, "style": {"accent": "#00aa88"}, "scenes": [{"number": 1, "layers": [layer]}]}),
        )
    };
    f.run(
        vec![
            plan(json!({"type": "map", "center": [60, 70], "highlight": ["Rússia"]})),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(f.last_result().content.contains("código de país"));
    f.run(
        vec![
            plan(json!({"type": "map", "center": [60, 70], "highlight": ["RUS"]})),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(!f.last_result().is_error, "{}", f.last_result().content);
    let saved = fs::read_to_string(f.dir.join("Projects/Video-001/production.json")).unwrap();
    assert!(saved.contains("#00aa88") && saved.contains("RUS") && saved.contains("O gelo recuou."));

    // Sem o motor, a falta dele é informada, e o pacote é gravado mesmo assim.
    f.run(
        vec![call("render_video", json!({"video": 1})), say("ok")],
        true,
    )
    .await;
    assert!(f.last_result().is_error);
    f.run(
        vec![
            call(
                "save_package",
                json!({"video": 1, "title": "Quem controla o Ártico?", "tags": ["ártico"]}),
            ),
            say("ok"),
        ],
        true,
    )
    .await;
    assert!(f.last_result().content.contains("não foi desenhada"));
    assert!(f
        .dir
        .join("Projects/Video-001/final/metadata.json")
        .is_file());
    f.run(
        vec![call("get_production", json!({"video": 9})), say("ok")],
        true,
    )
    .await;
    assert!(f.last_result().is_error);
}

/// O contexto fixo cresce a cada ferramenta: este limite evita surpresas em modelos locais.
#[tokio::test]
async fn fixed_context_stays_small() {
    let f = Fixture::new();
    f.run(vec![say("ok")], true).await;
    let tools = *f.tools.lock().unwrap();
    println!("ferramentas: {tools} caracteres");
    assert!(tools < 26_000, "{tools}");
}

#[tokio::test]
async fn autonomous_agent_never_asks_and_records_what_it_did() {
    let f = Fixture::new();
    fs::create_dir_all(f.dir.join("Scripts")).unwrap();
    fs::write(f.dir.join("Scripts/a.md"), "original").unwrap();
    let steps = vec![
        call(
            "write_file",
            json!({"path": "Scripts/a.md", "content": "novo"}),
        ),
        call(
            "run_command",
            json!({"program": "cargo", "args": ["--version"]}),
        ),
        say("ok"),
    ];
    // `Answer(false)` negaria qualquer pergunta.
    f.agent(steps, Answer(false))
        .with_autonomy(true)
        .run(&f.channel, None, "Faça")
        .await
        .unwrap();
    assert_eq!(f.asked(), 0);
    assert_eq!(
        fs::read_to_string(f.dir.join("Scripts/a.md")).unwrap(),
        "novo"
    );
    assert!(f.last_result().content.contains("código 0"));
    let events = f.store().list_events(&f.channel, 50).unwrap();
    assert_eq!(
        events.iter().filter(|e| e.kind == "auto_approved").count(),
        2
    );
    assert!(f.seen.lock().unwrap()[0].0.contains("Não faça perguntas"));
}

/// Responde muito, e resume quando pedem.
struct Wordy;

#[async_trait]
impl ChatModel for Wordy {
    async fn step(&self, _: StepRequest<'_>, _: TextSink) -> Result<StepOutput, ModelError> {
        unreachable!()
    }
    async fn context_tokens(&self) -> usize {
        8_000
    }
    async fn look(&self, _: &str, images: Vec<Vec<u8>>) -> Result<String, ModelError> {
        Ok(if images.is_empty() {
            "Ficha curta.".into()
        } else {
            "Detalhe do estilo. ".repeat(300)
        })
    }
}

#[tokio::test]
async fn many_references_all_reach_the_mold() {
    let f = Fixture::new();
    let clip = f.tmp.path().join("clipe.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=160x90:d=2"])
        .args(["-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(made.success());
    let store = Mutex::new(f.store());
    for _ in 0..9 {
        vortex_video_analysis::add_file(&store, &f.channel, &clip)
            .await
            .unwrap();
    }
    // Uma só com link: fica de fora, e o usuário é avisado.
    f.store()
        .add_video_ref(&f.channel, "Sem arquivo", "", "https://exemplo.com/v")
        .unwrap();
    f.agent(
        vec![call("study_references", json!({})), say("ok")],
        Answer(false),
    )
    .with_vision(Some(Box::new(Wordy)))
    .run(&f.channel, None, "Faça")
    .await
    .unwrap();
    let text = f.last_result().content;
    assert_eq!(text.matches("Ficha curta.").count(), 9, "{text}");
    assert!(text.contains("9 referências") && text.contains("Sem arquivo"));
}
