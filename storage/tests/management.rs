use std::fs;
use tempfile::TempDir;
use vortex_storage::*;

fn setup() -> (TempDir, Store) {
    let tmp = TempDir::new().unwrap();
    let store = Store::open(&tmp.path().join("db/vortex.db")).unwrap();
    (tmp, store)
}

fn channel(store: &mut Store, root: &std::path::Path, name: &str) -> Channel {
    store
        .create_channel(
            &ChannelIdentity {
                name: name.into(),
                ..Default::default()
            },
            root,
        )
        .unwrap()
}

#[test]
fn exclude_channel_salva_ou_move_arquivos_e_restaura() {
    let (tmp, mut store) = setup();
    let root = tmp.path().join("Canais");
    let ch = channel(&mut store, &root, "História");
    let project = store
        .create_project(&ch.id, "Episódio", Format::Landscape)
        .unwrap();
    let pdir = store.project_dir(&project.id).unwrap();
    fs::write(pdir.join("final/video.mp4"), b"video").unwrap();
    store.add_memory(&ch.id, "Falar devagar").unwrap();
    store
        .save_blueprint(
            &ch.id,
            None,
            "Molde",
            &serde_json::json!({"v":1}),
            Author::User,
            "",
        )
        .unwrap();

    // Só o cadastro: os arquivos continuam onde estavam, mas o canal sai das listas.
    let item = store
        .delete_channel(&ch.id, ChannelDeleteMode::KeepOnly)
        .unwrap()
        .unwrap();
    assert!(store.list_channels().unwrap().is_empty());
    assert!(pdir.join("final/video.mp4").exists());
    assert_eq!(store.list_projects().unwrap().len(), 0);
    assert_eq!(store.list_trash().unwrap().len(), 1);

    store.restore_trash(item).unwrap();
    let restored = store.get_channel(&ch.id).unwrap();
    assert_eq!(restored.identity.name, "História");
    assert_eq!(store.list_projects().unwrap().len(), 1);
    assert_eq!(store.list_memories(&ch.id).unwrap().len(), 1);
    assert!(pdir.join("final/video.mp4").exists());

    // Com todo o conteúdo: a pasta vai para a lixeira e volta ao restaurar.
    let item = store
        .delete_channel(&ch.id, ChannelDeleteMode::Trash)
        .unwrap()
        .unwrap();
    assert!(!ch.dir_path.exists());
    assert!(store.list_trash().unwrap()[0].size >= 5);
    store.restore_trash(item).unwrap();
    assert!(pdir.join("final/video.mp4").exists());

    // Remover definitivamente não deixa arquivo nem bancos órfãos.
    let item = store
        .delete_channel(&ch.id, ChannelDeleteMode::Full)
        .unwrap()
        .unwrap();
    store.purge_trash(item).unwrap();
    assert!(!ch.dir_path.exists());
    assert!(store.list_trash().unwrap().is_empty());
    assert!(store.list_projects().unwrap().is_empty());
}

#[test]
fn excluir_video_em_lote_preserva_partes_nao_selecionadas() {
    let (tmp, mut store) = setup();
    let ch = channel(&mut store, &tmp.path().join("Canais"), "Canal");
    let a = store
        .create_project(&ch.id, "Um", Format::Landscape)
        .unwrap();
    let b = store
        .create_project(&ch.id, "Dois", Format::Portrait)
        .unwrap();
    let adir = store.project_dir(&a.id).unwrap();
    let bdir = store.project_dir(&b.id).unwrap();
    fs::write(adir.join("final/um.mp4"), b"um").unwrap();
    fs::write(adir.join("source/roteiro.md"), b"texto").unwrap();
    fs::write(bdir.join("final/dois.mp4"), b"dois").unwrap();
    let options = DeleteOptions {
        final_file: true,
        source: false,
        ..Default::default()
    };
    let items = store
        .delete_projects(&[a.id.clone(), b.id.clone()], &options)
        .unwrap();
    assert_eq!(items.len(), 2);
    assert!(store.list_projects().unwrap().is_empty());
    assert!(!adir.join("final").exists());
    assert!(adir.join("source/roteiro.md").exists());
    assert!(!bdir.join("final").exists());

    store.restore_trash(items[0]).unwrap();
    assert!(adir.join("final/um.mp4").exists());
    assert_eq!(store.list_projects().unwrap().len(), 1);
}

#[test]
fn moldes_duplicam_transferem_versionam_e_vao_para_lixeira() {
    let (tmp, mut store) = setup();
    let root = tmp.path().join("Canais");
    let a = channel(&mut store, &root, "A");
    let b = channel(&mut store, &root, "B");
    let mold = store
        .save_blueprint(
            &a.id,
            None,
            "Clássico",
            &serde_json::json!({"v":1}),
            Author::User,
            "inicial",
        )
        .unwrap();
    store
        .save_blueprint(
            &a.id,
            Some(mold.id),
            "Clássico",
            &serde_json::json!({"v":2}),
            Author::User,
            "segunda",
        )
        .unwrap();
    let copy = store.duplicate_blueprint(&a.id, mold.id, None).unwrap();
    assert_eq!(copy.title, "Clássico (cópia)");
    assert_eq!(store.get_blueprint(&a.id, copy.id).unwrap().version, 2);
    store.restore_blueprint_version(&a.id, mold.id, 1).unwrap();
    let restored = store.get_blueprint(&a.id, mold.id).unwrap();
    assert_eq!(restored.version, 3);
    assert_eq!(store.blueprint_content(&a.id, mold.id, 3).unwrap()["v"], 1);
    store.transfer_blueprint(&a.id, copy.id, &b.id).unwrap();
    assert_eq!(store.list_blueprints(&b.id).unwrap().len(), 1);
    let item = store.delete_blueprint(&a.id, mold.id).unwrap();
    assert!(store.get_blueprint(&a.id, mold.id).is_err());
    store.restore_trash(item).unwrap();
    assert_eq!(store.get_blueprint(&a.id, mold.id).unwrap().version, 3);
}

#[test]
fn skill_essencial_nao_pode_ser_excluida() {
    let (_tmp, mut store) = setup();
    let skill = Skill {
        id: "core".into(),
        channel_id: None,
        slug: "rea-video".into(),
        name: "rea-video".into(),
        description: "canônica".into(),
        active_version: None,
        enabled: true,
        created_at: 1,
    };
    store.insert_skill(&skill).unwrap();
    let error = store.trash_skill("core", None).unwrap_err();
    assert!(error.to_string().contains("essencial"));
    assert!(store.get_skill("core").is_ok());
}

#[test]
fn recursos_tem_versoes_e_lixeira_e_retensao_configuravel() {
    let (tmp, mut store) = setup();
    let ch = channel(&mut store, &tmp.path().join("Canais"), "Estilo");
    let input = ResourceInput {
        kind: "style".into(),
        channel_id: ch.id.clone(),
        project_id: None,
        title: "Cinema escuro".into(),
        content: serde_json::json!({"paleta":"fria"}),
        file: None,
        notes: Some("v1".into()),
    };
    let style = store.save_resource(None, &input).unwrap();
    store
        .save_resource(
            Some(&style.id),
            &ResourceInput {
                title: "Cinema noturno".into(),
                content: serde_json::json!({"paleta":"azul"}),
                ..input
            },
        )
        .unwrap();
    assert_eq!(store.get_resource(&ch.id, &style.id).unwrap().version, 2);
    let copy = store.duplicate_resource(&ch.id, &style.id).unwrap();
    assert_eq!(copy.title, "Cinema noturno (cópia)");
    let item = store.trash_resource(&ch.id, &style.id).unwrap();
    assert!(store.get_resource(&ch.id, &style.id).is_err());
    store.restore_trash(item).unwrap();
    assert_eq!(store.get_resource(&ch.id, &style.id).unwrap().version, 2);
    assert_eq!(store.set_retention(7).unwrap().days, 7);
    assert_eq!(store.retention().days, 7);
}

#[test]
fn falha_ao_restaurar_preserva_lixeira_e_dados() {
    let (tmp, mut store) = setup();
    let ch = channel(&mut store, &tmp.path().join("Canais"), "Conflito");
    fs::write(ch.dir_path.join("Assets/original.txt"), b"guardo").unwrap();
    let item = store
        .delete_channel(&ch.id, ChannelDeleteMode::Trash)
        .unwrap()
        .unwrap();
    fs::create_dir_all(&ch.dir_path).unwrap();
    fs::write(ch.dir_path.join("novo.txt"), b"nao apagar").unwrap();
    let error = store.restore_trash(item).unwrap_err();
    assert!(error.to_string().contains("conflito"));
    // Nada foi perdido: o item e o arquivo movido continuam na lixeira.
    assert_eq!(store.list_trash().unwrap().len(), 1);
    assert_eq!(
        fs::read(ch.dir_path.join("novo.txt")).unwrap(),
        b"nao apagar"
    );
    let moved = std::fs::read_dir(tmp.path().join("db/trash").join(item.to_string()).join("0"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(
        moved.join("Assets/original.txt").exists()
            || moved.join("Conflito/Assets/original.txt").exists()
            || moved.is_file(),
        "{moved:?}"
    );
    // Depois de resolver o conflito, a restauração devolve tudo.
    fs::remove_dir_all(&ch.dir_path).unwrap();
    store.restore_trash(item).unwrap();
    assert_eq!(store.get_channel(&ch.id).unwrap().identity.name, "Conflito");
    assert_eq!(
        fs::read(ch.dir_path.join("Assets/original.txt")).unwrap(),
        b"guardo"
    );
}

#[test]
fn limpeza_de_orfao_nao_toca_fora_dos_canais() {
    let (tmp, mut store) = setup();
    let ch = channel(&mut store, &tmp.path().join("Canais"), "Gerenciado");
    fs::write(ch.dir_path.join("Projects/orfao.txt"), b"x").unwrap();
    let external = tmp.path().join("externo.txt");
    fs::write(&external, b"do usuario").unwrap();
    let report = store.storage_breakdown().unwrap();
    assert!(report.items.iter().any(|i| i.orphan));
    let (removed, _) = store.cleanup_storage("orphans").unwrap();
    assert!(removed >= 1);
    assert!(!ch.dir_path.join("Projects/orfao.txt").exists());
    assert!(external.exists());
}
