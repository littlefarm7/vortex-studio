use std::{fs, path::Path};
use tempfile::TempDir;
use vortex_storage::*;

fn setup() -> (TempDir, Store) {
    let tmp = TempDir::new().unwrap();
    let store = Store::open(&tmp.path().join("db/vortex.db")).unwrap();
    (tmp, store)
}

fn identity(name: &str) -> ChannelIdentity {
    ChannelIdentity {
        name: name.into(),
        niche: "Geopolítica e documentários".into(),
        platforms: vec!["YouTube".into(), "TikTok".into(), "YouTube".into()],
        ..Default::default()
    }
}

fn entries(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, |d| d.count())
}

#[test]
fn channel_survives_reopening_with_its_folder() {
    let (tmp, mut store) = setup();
    let ch = store
        .create_channel(
            &identity(" Geopolítica Oculta "),
            &tmp.path().join("Channels"),
        )
        .unwrap();
    drop(store);

    let store = Store::open(&tmp.path().join("db/vortex.db")).unwrap();
    let again = store.get_channel(&ch.id).unwrap();
    assert_eq!(again.identity.name, "Geopolítica Oculta");
    assert_eq!(again.identity.platforms, ["YouTube", "TikTok"]);
    assert_eq!(again.folder_status, FolderStatus::Available);
    assert!(again.dir_path.ends_with("Channels/Geopolitica-Oculta"));
    for sub in ["Identity", "Assets/Fonts", "Exports/Metadata", "Logs"] {
        assert!(again.dir_path.join(sub).is_dir(), "{sub}");
    }
    let saved: ChannelIdentity =
        serde_json::from_slice(&fs::read(again.dir_path.join("Identity/identity.json")).unwrap())
            .unwrap();
    assert_eq!(saved, again.identity);
    // A verificação de escrita não deixa resíduos.
    assert!(!fs::read_dir(&again.dir_path).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains("write-test")));
}

#[test]
fn invalid_or_duplicate_names_leave_nothing_behind() {
    let (tmp, mut store) = setup();
    let root = tmp.path().join("Channels");
    assert_eq!(
        store
            .create_channel(&identity("  "), &root)
            .unwrap_err()
            .code(),
        "invalid"
    );
    assert_eq!(
        store
            .create_channel(&identity("X"), Path::new("relativo"))
            .unwrap_err()
            .code(),
        "invalid"
    );
    store.create_channel(&identity("Ação"), &root).unwrap();
    let err = store.create_channel(&identity("AÇÃO"), &root).unwrap_err();
    assert_eq!(err.code(), "duplicate_name");
    assert_eq!(entries(&root), 1);
    assert_eq!(store.list_channels().unwrap().len(), 1);
}

#[test]
fn existing_folder_is_never_reused() {
    let (tmp, mut store) = setup();
    let taken = tmp.path().join("Meu-Canal");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("importante.txt"), "x").unwrap();
    let ch = store
        .create_channel(&identity("Meu Canal"), tmp.path())
        .unwrap();
    assert!(ch.dir_path.ends_with("Meu-Canal-2"));
    assert_eq!(entries(&taken), 1);
}

#[test]
fn projects_are_numbered_and_isolated_per_channel() {
    let (tmp, mut store) = setup();
    let a = store.create_channel(&identity("A"), tmp.path()).unwrap();
    let b = store.create_channel(&identity("B"), tmp.path()).unwrap();
    let a1 = store
        .create_project(&a.id, "Um", Format::Landscape)
        .unwrap();
    // Pasta que o usuário criou por conta própria não é tomada.
    fs::create_dir(a.dir_path.join("Projects/Video-002")).unwrap();
    let a3 = store
        .create_project(&a.id, "Três", Format::Portrait)
        .unwrap();
    let b1 = store
        .create_project(&b.id, "Um", Format::Landscape)
        .unwrap();
    assert_eq!((a1.number, a3.number, b1.number), (1, 3, 1));

    let dir = store.project_dir(&a3.id).unwrap();
    assert!(dir.starts_with(&a.dir_path));
    assert!(dir.join("final").is_dir());
    assert_eq!(entries(&b.dir_path.join("Projects")), 1);
    let events = store.list_events(&b.id, 50).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, "project_created");
}

#[test]
fn moved_folder_is_reported_and_can_be_located() {
    let (tmp, mut store) = setup();
    let ch = store
        .create_channel(&identity("Canal"), tmp.path())
        .unwrap();
    let other = store
        .create_channel(&identity("Outro"), tmp.path())
        .unwrap();
    let project = store
        .create_project(&ch.id, "V", Format::Landscape)
        .unwrap();

    let moved = tmp.path().join("outro-disco");
    fs::rename(&ch.dir_path, &moved).unwrap();
    assert_eq!(
        store.get_channel(&ch.id).unwrap().folder_status,
        FolderStatus::Missing
    );
    let err = store
        .create_project(&ch.id, "W", Format::Landscape)
        .unwrap_err();
    assert_eq!(err.code(), "folder_missing");
    assert!(!ch.dir_path.exists(), "não recria a pasta no lugar antigo");

    // A identidade ainda pode ser editada e chega ao disco depois.
    let mut edited = ch.identity.clone();
    edited.niche = "Novo nicho".into();
    store.update_channel(&ch.id, &edited).unwrap();

    let err = store.relocate_channel(&ch.id, &other.dir_path).unwrap_err();
    assert_eq!(err.code(), "folder_mismatch");
    let ok = store.relocate_channel(&ch.id, &moved).unwrap();
    assert_eq!(ok.folder_status, FolderStatus::Available);
    assert!(store.project_dir(&project.id).unwrap().starts_with(&moved));
    let json = fs::read_to_string(moved.join("Identity/identity.json")).unwrap();
    assert!(json.contains("Novo nicho"));
}

#[test]
fn renaming_keeps_folder_and_rejects_taken_name() {
    let (tmp, mut store) = setup();
    let ch = store
        .create_channel(&identity("Antigo"), tmp.path())
        .unwrap();
    store
        .create_channel(&identity("Ocupado"), tmp.path())
        .unwrap();
    let renamed = store.update_channel(&ch.id, &identity("Novo")).unwrap();
    assert_eq!(renamed.dir_path, ch.dir_path);
    let err = store
        .update_channel(&ch.id, &identity("ocupado"))
        .unwrap_err();
    assert_eq!(err.code(), "duplicate_name");
    // Mudar só maiúsculas do próprio nome é permitido.
    store.update_channel(&ch.id, &identity("NOVO")).unwrap();
}

#[test]
fn archiving_deletes_nothing() {
    let (tmp, mut store) = setup();
    let ch = store
        .create_channel(&identity("Canal"), tmp.path())
        .unwrap();
    assert!(store
        .set_archived(&ch.id, true)
        .unwrap()
        .archived_at
        .is_some());
    assert!(ch.dir_path.join(MARKER).is_file());
    assert!(store
        .set_archived(&ch.id, false)
        .unwrap()
        .archived_at
        .is_none());
}

#[test]
fn storage_root_persists_and_newer_database_is_refused() {
    let (tmp, store) = setup();
    assert!(store.storage_root().unwrap().is_none());
    let root = tmp.path().join("HD Externo");
    store.set_storage_root(&root).unwrap();
    drop(store);
    let db = tmp.path().join("db/vortex.db");
    assert_eq!(
        Store::open(&db).unwrap().storage_root().unwrap(),
        Some(root)
    );

    rusqlite::Connection::open(&db)
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    assert_eq!(Store::open(&db).err().unwrap().code(), "database_too_new");
}

#[test]
fn conversations_and_memories_stay_in_their_channel() {
    let (tmp, mut store) = setup();
    let a = store.create_channel(&identity("A"), tmp.path()).unwrap();
    let b = store.create_channel(&identity("B"), tmp.path()).unwrap();
    let conv = store.create_conversation(&a.id, "Olá").unwrap();
    let msg = serde_json::json!({"role": "user", "text": "Olá"});
    store.append_message(&a.id, &conv.id, &msg).unwrap();
    assert_eq!(
        store.list_messages(&a.id, &conv.id).unwrap()[0].content,
        msg
    );
    for err in [
        store.append_message(&b.id, &conv.id, &msg).unwrap_err(),
        store.list_messages(&b.id, &conv.id).unwrap_err(),
    ] {
        assert_eq!(err.code(), "not_found");
    }

    let memory = store.add_memory(&a.id, " Prefere mapas ").unwrap();
    assert!(store.list_memories(&b.id).unwrap().is_empty());
    assert!(store.delete_memory(&b.id, memory.id).is_err());
    store.delete_memory(&a.id, memory.id).unwrap();
    assert!(store.add_memory(&a.id, "").is_err());
}

#[test]
fn phase_one_database_is_upgraded_without_losing_data() {
    let (tmp, mut store) = setup();
    let ch = store
        .create_channel(&identity("Antigo"), tmp.path())
        .unwrap();
    drop(store);
    // Volta o banco ao formato da fase 1.
    let db = tmp.path().join("db/vortex.db");
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch(
            "DROP TABLE resource_versions; DROP TABLE resources;
             DROP TABLE management_log; DROP TABLE trash;
             DROP TABLE renders; DROP TABLE project_docs;
             DROP TABLE blueprint_versions; DROP TABLE blueprints; DROP TABLE video_refs;
             DROP TABLE script_versions; DROP TABLE scripts; DROP TABLE topics; DROP TABLE sources;
             DROP TABLE skill_events; DROP TABLE skill_versions; DROP TABLE skills;
             DROP TABLE messages; DROP TABLE conversations; DROP TABLE memories;
             PRAGMA user_version = 1;",
        )
        .unwrap();
    let store = Store::open(&db).unwrap();
    assert_eq!(store.get_channel(&ch.id).unwrap().identity.name, "Antigo");
    store.create_conversation(&ch.id, "Nova").unwrap();
}

#[test]
fn sources_are_never_downgraded_and_stay_in_their_channel() {
    let (tmp, mut store) = setup();
    let a = store.create_channel(&identity("A"), tmp.path()).unwrap();
    let b = store.create_channel(&identity("B"), tmp.path()).unwrap();
    let new = |kind, title: &str, content: &str| NewSource {
        url: "https://ex.org/a".into(),
        title: title.into(),
        kind,
        content: content.into(),
        ..Default::default()
    };
    let read = store
        .save_source(&a.id, &new(SourceKind::Page, "Título", "texto lido"))
        .unwrap();
    let again = store
        .save_source(&a.id, &new(SourceKind::Result, "Outro", "trecho"))
        .unwrap();
    assert_eq!((again.id, again.kind), (read.id, SourceKind::Page));
    assert_eq!(store.source_content(&a.id, read.id).unwrap(), "texto lido");
    assert!(store.source_content(&b.id, read.id).is_err());

    let topic = TopicInput {
        title: "Pauta".into(),
        priority: 2,
        sources: vec![read.id],
        ..Default::default()
    };
    assert!(
        store.save_topic(&b.id, None, &topic).is_err(),
        "fonte de outro canal"
    );
    let saved = store.save_topic(&a.id, None, &topic).unwrap();
    assert!(store
        .save_topic(
            &b.id,
            Some(saved.id),
            &TopicInput {
                sources: vec![],
                ..topic.clone()
            }
        )
        .is_err());
    assert!(store.list_topics(&b.id).unwrap().is_empty());
}

#[test]
fn only_one_blueprint_is_the_mold_of_a_channel() {
    let (tmp, mut store) = setup();
    let a = store.create_channel(&identity("A"), tmp.path()).unwrap();
    let b = store.create_channel(&identity("B"), tmp.path()).unwrap();
    let content = serde_json::json!({"n": 1});
    let mut new = |ch: &str| {
        store
            .save_blueprint(ch, None, "Estilo", &content, Author::User, "")
            .unwrap()
            .id
    };
    let (one, two, other) = (new(&a.id), new(&a.id), new(&b.id));
    for id in [one, two] {
        store.set_mold(&a.id, id).unwrap();
    }
    store.set_mold(&b.id, other).unwrap();
    assert!(store.set_mold(&b.id, one).is_err());
    let molds = |ch: &str| -> Vec<i64> {
        store
            .list_blueprints(ch)
            .unwrap()
            .iter()
            .filter(|b| b.is_mold)
            .map(|b| b.id)
            .collect()
    };
    assert_eq!((molds(&a.id), molds(&b.id)), (vec![two], vec![other]));
    assert!(store.blueprint_content(&b.id, one, 1).is_err());
}
