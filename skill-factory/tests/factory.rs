use std::{collections::BTreeMap, fs, path::PathBuf};
use tempfile::TempDir;
use vortex_skill_factory::*;
use vortex_storage::{Author, ChannelIdentity, Store, VersionStatus};

struct Fixture {
    tmp: TempDir,
    skills: Skills,
    a: String,
    b: String,
    a_dir: PathBuf,
}

fn setup() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let mut channel = |name: &str| {
        let identity = ChannelIdentity {
            name: name.into(),
            ..Default::default()
        };
        store.create_channel(&identity, tmp.path()).unwrap()
    };
    let (a, b) = (channel("A"), channel("B"));
    let skills = Skills::new(store, tmp.path().join("global"));
    Fixture {
        tmp,
        skills,
        a: a.id,
        b: b.id,
        a_dir: a.dir_path,
    }
}

fn package(name: &str, instructions: &str) -> Package {
    Package {
        manifest: Manifest {
            name: name.into(),
            description: "Use para mapas.".into(),
            ..Default::default()
        },
        instructions: instructions.into(),
        files: BTreeMap::new(),
    }
}

fn scripted(test_body: &str) -> Package {
    let mut p = package("Mapas Animados", "Execute scripts/soma.py para calcular.");
    p.files.insert(
        "scripts/soma.py".into(),
        b"def soma(a, b):\n    return a + b\n".to_vec(),
    );
    p.files.insert("tests/test.py".into(), test_body.into());
    p.manifest.test = Some("tests/test.py".into());
    p
}

const GOOD: &str = "import sys, pathlib\nsys.path.insert(0, 'scripts')\nfrom soma import soma\npathlib.Path('lixo.txt').write_text('x')\nassert soma(1, 2) == 3\n";

#[tokio::test]
async fn versions_are_kept_and_can_be_restored() {
    let f = setup();
    let first = f
        .skills
        .create(
            Some(&f.a),
            package("Mapas", "Primeira forma de fazer mapas."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    assert_eq!(first.status, VersionStatus::Valid);
    let id = first.skill_id;
    let same = package("Mapas", "Primeira forma de fazer mapas.");
    assert!(f
        .skills
        .update(&id, same, Author::User, "", false)
        .await
        .is_err());
    let mut next = package("Mapas 2", "Segunda forma de fazer mapas.");
    next.manifest.id = "outro".into();
    let second = f
        .skills
        .update(&id, next, Author::User, "Mudou", false)
        .await
        .unwrap();
    assert_eq!(second.version, 2);

    let detail = f.skills.detail(&id).unwrap();
    assert_eq!(
        (detail.skill.slug.as_str(), detail.skill.active_version),
        ("mapas", Some(2))
    );
    assert_eq!(detail.skill.name, "Mapas 2");
    f.skills.restore(&id, 1).unwrap();
    let loaded = f.skills.load(&f.a, "mapas").unwrap();
    assert_eq!(loaded.version, 1);
    assert!(loaded.package.instructions.starts_with("Primeira"));
    assert_eq!(f.skills.detail(&id).unwrap().versions.len(), 2);
    assert!(f.a_dir.join("Skills/mapas/v2/SKILL.md").is_file());
}

#[tokio::test]
async fn own_test_decides_and_runs_in_a_copy() {
    let f = setup();
    let pending = f
        .skills
        .create(Some(&f.a), scripted(GOOD), Author::Agent, "", false)
        .await
        .unwrap();
    assert_eq!(pending.status, VersionStatus::Pending);
    let id = pending.skill_id;
    assert!(
        f.skills.available(&f.a).unwrap().is_empty(),
        "sem teste não fica disponível"
    );
    assert!(
        f.skills.restore(&id, 1).is_err(),
        "restaurar não pula a validação"
    );

    let ok = f.skills.validate(&id, 1, true).await.unwrap();
    assert_eq!(ok.status, VersionStatus::Valid, "{:?}", ok.report);
    assert!(!f.a_dir.join("Skills/mapas-animados/v1/lixo.txt").exists());
    assert_eq!(f.skills.available(&f.a).unwrap().len(), 1);

    // Uma atualização reprovada não tira a versão boa de uso.
    let bad = f
        .skills
        .update(
            &id,
            scripted("assert False, 'quebrou'"),
            Author::Agent,
            "",
            true,
        )
        .await
        .unwrap();
    assert_eq!(bad.status, VersionStatus::Invalid);
    assert!(bad.report.iter().any(|c| c.message.contains("quebrou")));
    assert_eq!(f.skills.load(&f.a, "mapas-animados").unwrap().version, 1);
}

#[tokio::test]
async fn bad_packages_are_refused() {
    let f = setup();
    let mut no_test = scripted(GOOD);
    no_test.manifest.test = None;
    let err = f
        .skills
        .create(Some(&f.a), no_test.clone(), Author::Agent, "", true)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("teste próprio"));
    let mut escape = package("Fuga", "Instruções com tamanho suficiente.");
    escape.files.insert("../fora.txt".into(), vec![]);
    let mut json = package("Json", "Instruções com tamanho suficiente.");
    json.files.insert("dados.json".into(), b"{".to_vec());
    for p in [
        escape,
        json,
        package("", "Instruções com tamanho suficiente."),
        package("Curta", "oi"),
    ] {
        assert_eq!(
            f.skills
                .create(Some(&f.a), p, Author::User, "", true)
                .await
                .unwrap_err()
                .code(),
            "invalid"
        );
    }
    assert!(f.skills.list(Some(&f.a)).unwrap().is_empty());
    assert!(!f.a_dir.join("Skills/fora.txt").exists());

    // O usuário pode importar scripts sem teste, com aviso; erro de sintaxe reprova.
    let warned = f
        .skills
        .create(Some(&f.a), no_test.clone(), Author::User, "", false)
        .await
        .unwrap();
    assert_eq!(warned.status, VersionStatus::Valid);
    assert!(warned.report.iter().any(|c| c.level == Level::Warning));
    no_test
        .files
        .insert("scripts/soma.py".into(), b"def soma(:".to_vec());
    let broken = f
        .skills
        .update(&warned.skill_id, no_test, Author::User, "", false)
        .await
        .unwrap();
    assert_eq!(broken.status, VersionStatus::Invalid);
}

#[tokio::test]
async fn scopes_are_isolated_and_channel_overrides_global() {
    let f = setup();
    let own = f
        .skills
        .create(
            Some(&f.a),
            package("Mapas", "Versão própria do canal A."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    assert!(f.skills.available(&f.b).unwrap().is_empty());
    assert!(f.skills.load(&f.b, "mapas").is_err());

    let global = f.skills.copy(&own.skill_id, None, false).await.unwrap();
    assert!(f.tmp.path().join("global/mapas/v1/skill.json").is_file());
    assert!(f.skills.available(&f.b).unwrap()[0].global);
    f.skills
        .update(
            &global.skill_id,
            package("Mapas", "Versão global que mudou depois."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    assert!(f
        .skills
        .load(&f.b, "mapas")
        .unwrap()
        .package
        .instructions
        .starts_with("Versão global"));
    assert!(f
        .skills
        .load(&f.a, "mapas")
        .unwrap()
        .package
        .instructions
        .starts_with("Versão própria"));
    assert_eq!(f.skills.available(&f.a).unwrap().len(), 1);

    f.skills.set_enabled(&global.skill_id, false).unwrap();
    assert!(f.skills.available(&f.b).unwrap().is_empty());
}

#[tokio::test]
async fn changed_files_block_use_until_restored() {
    let f = setup();
    let s = f
        .skills
        .create(
            Some(&f.a),
            package("Mapas", "Primeira forma de fazer mapas."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    f.skills
        .update(
            &s.skill_id,
            package("Mapas", "Segunda forma de fazer mapas."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    fs::write(f.a_dir.join("Skills/mapas/v2/extra.py"), "x").unwrap();
    assert_eq!(
        f.skills.load(&f.a, "mapas").err().unwrap().code(),
        "skill_tampered"
    );
    assert_eq!(
        f.skills.restore(&s.skill_id, 2).unwrap_err().code(),
        "skill_tampered"
    );
    assert!(!f.skills.view(&s.skill_id, 2).unwrap().intact);
    f.skills.restore(&s.skill_id, 1).unwrap();
    assert!(f.skills.load(&f.a, "mapas").is_ok());
}

#[tokio::test]
async fn imports_agent_skills_folder() {
    let f = setup();
    let src = f.tmp.path().join("externa");
    fs::create_dir_all(src.join("scripts")).unwrap();
    fs::create_dir_all(src.join(".git")).unwrap();
    fs::write(src.join(".git/config"), "x").unwrap();
    fs::write(src.join("SKILL.md"), "---\nname: Legendas Rápidas\ndescription: Cria legendas.\n---\nPasso a passo das legendas.").unwrap();
    fs::write(src.join("scripts/a.mjs"), "console.log(1)").unwrap();
    let package = Package::import(&src).unwrap();
    assert_eq!(package.manifest.id, "legendas-rapidas");
    assert_eq!(package.files.len(), 1);
    let saved = f
        .skills
        .create(None, package, Author::User, "", false)
        .await
        .unwrap();
    assert_eq!(saved.status, VersionStatus::Valid, "{:?}", saved.report);
    assert!(Package::import(&f.tmp.path().join("global")).is_err());
}

#[tokio::test]
async fn builtin_skills_are_installed_once_and_respect_the_user() {
    let f = setup();
    f.skills.install_builtin().await.unwrap();
    f.skills.install_builtin().await.unwrap();
    let skills = f.skills.list(None).unwrap();
    let slugs: Vec<_> = skills.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs,
        [
            "channel-research",
            "code-scenes",
            "content-packaging",
            "rea-video",
            "generated-media",
            "scriptwriting",
            "video-blueprint",
            "video-production"
        ]
    );
    let rea = f.skills.load(&f.a, "rea-video").unwrap();
    assert!(rea.package.files.contains_key("references/taxonomia.md"));
    assert!(rea.package.files.contains_key("references/saida.md"));
    assert!(rea.package.files.contains_key("LICENSE"));
    let id = &skills
        .iter()
        .find(|s| s.slug == "scriptwriting")
        .unwrap()
        .id;
    let detail = f.skills.detail(id).unwrap();
    assert_eq!(
        (detail.versions.len(), detail.versions[0].author),
        (1, Author::App)
    );
    assert_eq!(
        detail.versions[0].status,
        VersionStatus::Valid,
        "{:?}",
        detail.versions[0].report
    );

    f.skills
        .update(
            id,
            package("Meu jeito", "Escreva do meu jeito, em três atos."),
            Author::User,
            "",
            false,
        )
        .await
        .unwrap();
    f.skills.install_builtin().await.unwrap();
    assert_eq!(f.skills.load(&f.a, "scriptwriting").unwrap().version, 2);
}
