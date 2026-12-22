use std::fs;
use tempfile::TempDir;
use vortex_editorial::*;
use vortex_storage::*;

struct Fixture {
    _tmp: TempDir,
    store: Store,
    channel: Channel,
}

fn setup() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let identity = ChannelIdentity {
        name: "A".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap();
    Fixture {
        _tmp: tmp,
        store,
        channel,
    }
}

impl Fixture {
    fn source(&self, url: &str, kind: SourceKind) -> i64 {
        let new = NewSource {
            url: url.into(),
            title: "Relatório".into(),
            kind,
            ..Default::default()
        };
        self.store.save_source(&self.channel.id, &new).unwrap().id
    }
    fn save(&mut self, id: Option<i64>, doc: ScriptDoc) -> vortex_editorial::Result<SavedScript> {
        save(
            &mut self.store,
            &self.channel.id,
            id,
            None,
            doc,
            Author::User,
            "",
        )
    }
}

fn doc(claims: Vec<Claim>) -> ScriptDoc {
    let scene = Scene {
        section: Section::Hook,
        narration: "Em 2026 o gelo recuou.".into(),
        visual: "Mapa do Ártico".into(),
        duration_seconds: 10.0,
        claims,
        ..Default::default()
    };
    ScriptDoc {
        title: "Rota do Ártico".into(),
        format: Format::Portrait,
        target_seconds: 20,
        summary: String::new(),
        scenes: vec![
            scene.clone(),
            Scene {
                section: Section::Ending,
                ..scene
            },
        ],
    }
}

fn claim(status: ClaimStatus, sources: Vec<i64>) -> Claim {
    Claim {
        text: "O gelo recuou".into(),
        status,
        sources,
    }
}

#[test]
fn confirmed_facts_need_a_source_that_was_read() {
    let mut f = setup();
    let seen = f.source("https://a.org", SourceKind::Result);
    let read = f.source("https://b.org", SourceKind::Page);
    for bad in [
        claim(ClaimStatus::Confirmed, vec![]),
        claim(ClaimStatus::Confirmed, vec![seen]),
        claim(ClaimStatus::Uncertain, vec![999]),
    ] {
        assert_eq!(
            f.save(None, doc(vec![bad])).unwrap_err().code(),
            "script_problems"
        );
    }
    assert!(f.store.list_scripts(&f.channel.id).unwrap().is_empty());
    let saved = f
        .save(None, doc(vec![claim(ClaimStatus::Confirmed, vec![read])]))
        .unwrap();
    assert!(saved.issues.is_empty(), "{:?}", saved.issues);
    f.save(None, doc(vec![claim(ClaimStatus::Uncertain, vec![seen])]))
        .unwrap();
}

#[test]
fn warnings_do_not_block() {
    let mut f = setup();
    let mut d = doc(vec![]);
    d.target_seconds = 300;
    d.scenes[0].section = Section::Intro;
    d.scenes[1].narration = "palavra ".repeat(100);
    let issues = f.save(None, d).unwrap().issues;
    let text = issues
        .iter()
        .map(Issue::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "somam 20 s",
        "gancho",
        "Cena 1: A narração cita números",
        "Cena 2: A narração leva cerca de 40 s",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
}

#[test]
fn files_follow_the_current_version_and_the_video() {
    let mut f = setup();
    let read = f.source("https://b.org", SourceKind::Page);
    let first = f
        .save(None, doc(vec![claim(ClaimStatus::Confirmed, vec![read])]))
        .unwrap()
        .script;
    let root = f.channel.dir_path.clone();
    let folder = root.join("Scripts").join(&first.dir_name);
    let md = fs::read_to_string(folder.join("script.md")).unwrap();
    assert!(md.contains("Confirmado: O gelo recuou [1]") && md.contains("https://b.org"));

    let project = create_video(&mut f.store, &f.channel.id, first.id).unwrap();
    assert_eq!(project.format, Format::Portrait);
    assert!(create_video(&mut f.store, &f.channel.id, first.id).is_err());

    // Uma edição feita à mão no arquivo não se perde.
    fs::write(folder.join("script.md"), "minhas notas").unwrap();
    let mut next = load(&f.store, &f.channel.id, first.id).unwrap();
    assert!(f.save(Some(first.id), next.clone()).is_err(), "nada mudou");
    next.scenes.remove(0);
    let second = f.save(Some(first.id), next).unwrap().script;
    assert_eq!(second.version, 2);
    let backups = root.join("History/versions/Scripts").join(&first.dir_name);
    let kept = fs::read_dir(backups)
        .unwrap()
        .any(|e| fs::read_to_string(e.unwrap().path()).unwrap() == "minhas notas");
    assert!(kept);

    let board = root
        .join("Projects")
        .join(&project.dir_name)
        .join("storyboard.json");
    let board: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(board).unwrap()).unwrap();
    assert_eq!(board["schema"], "vortex.storyboard/1");
    assert_eq!(board["script_version"], 2);
    assert_eq!(board["scenes"][0]["number"], 1);
    assert_eq!(board["scenes"].as_array().unwrap().len(), 1);
    assert_eq!(
        load_version(&f.store, &f.channel.id, first.id, 1)
            .unwrap()
            .scenes
            .len(),
        2
    );
}

#[test]
fn scripts_stay_in_their_channel_and_survive_missing_folder() {
    let mut f = setup();
    let other = f
        .store
        .create_channel(
            &ChannelIdentity {
                name: "B".into(),
                ..Default::default()
            },
            f._tmp.path(),
        )
        .unwrap();
    let script = f.save(None, doc(vec![])).unwrap().script;
    assert_eq!(
        load(&f.store, &other.id, script.id).unwrap_err().code(),
        "not_found"
    );
    fs::rename(&f.channel.dir_path, f._tmp.path().join("movido")).unwrap();
    let mut next = doc(vec![]);
    next.title = "Outro".into();
    let saved = f.save(Some(script.id), next).unwrap();
    assert!(saved
        .issues
        .iter()
        .any(|i| i.message.contains("cópia em arquivo falhou")));
}
