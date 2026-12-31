//! Usa vídeos sintéticos gerados pelo FFmpeg, com cortes, cores e som conhecidos.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
use tempfile::TempDir;
use vortex_skill_factory::Skills;
use vortex_storage::*;
use vortex_video_analysis::*;

fn ffmpeg(args: &[&str], out: &Path) {
    let status = Command::new("ffmpeg")
        .args(["-y", "-v", "error"])
        .args(args)
        .arg(out)
        .status()
        .unwrap();
    assert!(status.success());
}

/// Vermelho 2 s, azul 3 s, padrão em movimento 2 s. Tom até 4 s e silêncio depois.
fn video(dir: &Path) -> PathBuf {
    let path = dir.join("Meu vídeo, teste.mp4");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=red:s=320x180:d=2:r=25",
            "-f",
            "lavfi",
            "-i",
            "color=blue:s=320x180:d=3:r=25",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:d=2:r=25",
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=4",
            "-filter_complex",
            "[0][1][2]concat=n=3:v=1[v];[3]apad=whole_dur=7[a]",
            "-map",
            "[v]",
            "-map",
            "[a]",
            "-pix_fmt",
            "yuv420p",
        ],
        &path,
    );
    path
}

struct Fixture {
    tmp: TempDir,
    store: Mutex<Store>,
    channel: Channel,
}

fn setup() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let channel = store
        .create_channel(
            &ChannelIdentity {
                name: "A".into(),
                ..Default::default()
            },
            tmp.path(),
        )
        .unwrap();
    Fixture {
        tmp,
        store: Mutex::new(store),
        channel,
    }
}

fn interpretation() -> Interpretation {
    Interpretation {
        techniques: vec![Technique {
            name: "Cor chapada".into(),
            how: "Fundo de cor única por plano.".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn measures_known_video() {
    let f = setup();
    let source = video(f.tmp.path());
    let id = &f.channel.id;
    let r = add_file(&f.store, id, &source).await.unwrap();
    assert_eq!(r.file.as_deref(), Some("video.mp4"));
    let steps = Mutex::new(vec![]);
    let m = analyze(&f.store, id, r.id, &|s| {
        steps.lock().unwrap().push(s.to_string())
    })
    .await
    .unwrap();

    assert_eq!((m.width, m.height), (320, 180));
    assert!((m.duration - 7.0).abs() < 0.1 && (m.fps - 25.0).abs() < 0.1);
    let cuts: Vec<f64> = m.shots.iter().map(|s| s.start).collect();
    assert_eq!(cuts.len(), 3, "{cuts:?}");
    assert!((cuts[1] - 2.0).abs() < 0.1 && (cuts[2] - 5.0).abs() < 0.1);
    assert!(
        (m.silence_share - 3.0 / 7.0).abs() < 0.05,
        "{}",
        m.silence_share
    );
    assert!(m.loudness.unwrap() < -10.0, "{:?}", m.loudness);
    assert!(m.loudness_curve.len() >= 7, "{:?}", m.loudness_curve);
    assert!(
        // A conversão de cor varia um pouco entre versões do FFmpeg.
        m.palette.iter().any(|s| {
            let channel = |i: usize| u8::from_str_radix(&s.hex[i..i + 2], 16).unwrap();
            channel(1) > 245 && channel(3) < 10 && channel(5) < 10
        }),
        "{:?}",
        m.palette
    );
    assert!(steps.lock().unwrap().len() >= 4);

    let store = f.store.lock().unwrap();
    let jpeg = frame(&store, id, r.id, m.shots[1].frame.unwrap()).unwrap();
    assert_eq!(&jpeg[..2], [0xff, 0xd8]);
    assert!(frame(&store, id, r.id, 99).is_err());
    assert!(source.is_file(), "o original continua no lugar");
}

#[tokio::test]
async fn silent_and_single_shot_videos_work() {
    let f = setup();
    let path = f.tmp.path().join("mudo.mov");
    ffmpeg(
        &["-f", "lavfi", "-i", "color=gray:s=180x320:d=1:r=10"],
        &path,
    );
    let r = add_file(&f.store, &f.channel.id, &path).await.unwrap();
    let m = analyze(&f.store, &f.channel.id, r.id, &|_| {})
        .await
        .unwrap();
    assert_eq!((m.shots.len(), m.loudness, m.silence_share), (1, None, 1.0));
    assert_eq!(m.cuts_per_minute(), 0.0);
}

#[tokio::test]
async fn bad_files_are_refused() {
    let f = setup();
    let fake = f.tmp.path().join("falso.mp4");
    fs::write(&fake, "não é vídeo").unwrap();
    let audio = f.tmp.path().join("som.mkv");
    ffmpeg(&["-f", "lavfi", "-i", "sine=d=1"], &audio);
    for bad in [fake, audio, f.tmp.path().join("v.db")] {
        assert_eq!(
            add_file(&f.store, &f.channel.id, &bad)
                .await
                .unwrap_err()
                .code(),
            "invalid_video"
        );
    }
    let waiting = {
        let mut store = f.store.lock().unwrap();
        assert!(store.list_video_refs(&f.channel.id).unwrap().is_empty());
        store
            .add_video_ref(&f.channel.id, "Só link", "", "https://x.org")
            .unwrap()
            .id
    };
    assert_eq!(
        analyze(&f.store, &f.channel.id, waiting, &|_| {})
            .await
            .unwrap_err()
            .code(),
        "missing_file"
    );
}

#[tokio::test]
async fn agent_cannot_describe_what_was_not_observed() {
    let f = setup();
    let ch = f.channel.id.clone();
    let r = add_file(&f.store, &ch, &video(f.tmp.path())).await.unwrap();
    let attempt = |i: Interpretation, author| {
        save(
            &mut f.store.lock().unwrap(),
            &ch,
            None,
            "Estilo",
            &[r.id],
            i,
            author,
            "",
        )
    };
    assert_eq!(
        attempt(interpretation(), Author::Agent).unwrap_err().code(),
        "not_analyzed"
    );
    analyze(&f.store, &ch, r.id, &|_| {}).await.unwrap();
    attempt(interpretation(), Author::Agent).unwrap();

    let mut seen = interpretation();
    seen.visual.composition = "Centralizada".into();
    seen.sound.narration = "Grave".into();
    let err = attempt(seen.clone(), Author::Agent).unwrap_err();
    assert!(err.code() == "no_evidence" && err.to_string().contains("view_frames"));
    let mut shot = interpretation();
    shot.shots = vec![ShotNote {
        time: "0:00–0:02".into(),
        description: "Fundo vermelho chapado".into(),
        base: "código".into(),
        confidence: "alta".into(),
        evidence: "fundo liso sem textura".into(),
        remake: "fill #ff0000".into(),
        ..Default::default()
    }];
    let err = attempt(shot.clone(), Author::Agent).unwrap_err();
    assert!(
        err.code() == "no_evidence" && err.to_string().contains("shots"),
        "{err}"
    );
    let srt = "1\n00:00:00,000 --> 00:00:02,000\num dois três quatro cinco\n";
    import_transcript(&f.store, &ch, r.id, srt).unwrap();
    f.store
        .lock()
        .unwrap()
        .mark_frames_viewed(&ch, r.id)
        .unwrap();
    attempt(seen.clone(), Author::Agent).unwrap();
    attempt(shot.clone(), Author::Agent).unwrap();
    let mut incomplete = shot;
    incomplete.shots[0].base.clear();
    let err = attempt(incomplete, Author::User).unwrap_err();
    assert!(
        err.code() == "invalid" && err.to_string().contains("shots"),
        "{err}"
    );
    seen.sound.music = "Orquestral".into();
    assert!(
        attempt(seen.clone(), Author::Agent).is_err(),
        "o agente não ouve"
    );
    attempt(seen, Author::User).unwrap();
}

#[tokio::test]
async fn blueprint_becomes_a_versioned_production_skill() {
    let f = setup();
    let ch = f.channel.id.clone();
    let r = add_file(&f.store, &ch, &video(f.tmp.path())).await.unwrap();
    analyze(&f.store, &ch, r.id, &|_| {}).await.unwrap();
    let skills = Skills::new(
        Store::open(&f.tmp.path().join("v.db")).unwrap(),
        f.tmp.path().join("global"),
    );
    let save = |id, i| {
        save(
            &mut f.store.lock().unwrap(),
            &ch,
            id,
            "Cores Fortes",
            &[r.id],
            i,
            Author::User,
            "",
        )
        .unwrap()
    };
    let b = save(None, interpretation());
    let first = create_skill(&f.store, &skills, &ch, b.id, Author::User)
        .await
        .unwrap();
    assert_eq!(first.status, VersionStatus::Valid, "{:?}", first.report);
    let loaded = skills.load(&ch, "producao-cores-fortes").unwrap();
    assert!(loaded.package.instructions.contains("Fundo de cor única"));
    assert!(loaded
        .package
        .instructions
        .contains("manual de produção do molde"));
    assert!(loaded
        .package
        .instructions
        .contains("Como montar cada cena"));
    assert!(loaded
        .package
        .instructions
        .contains("Critérios de aceitação"));
    assert!(loaded.package.files.contains_key("blueprint.json"));
    assert!(
        create_skill(&f.store, &skills, &ch, b.id, Author::User)
            .await
            .is_err(),
        "nada mudou"
    );

    let mut next = interpretation();
    next.rhythm = "Cortes no tempo da fala.".into();
    next.shots = vec![ShotNote {
        time: "0:00–0:02".into(),
        description: "Fundo vermelho chapado".into(),
        base: "código".into(),
        confidence: "alta".into(),
        evidence: "fundo liso, sem textura".into(),
        remake: "fill #ff0000".into(),
        ..Default::default()
    }];
    next.materials = vec!["Foto do produto com fundo limpo".into()];
    save(Some(b.id), next);
    let second = create_skill(&f.store, &skills, &ch, b.id, Author::User)
        .await
        .unwrap();
    assert_eq!(
        (second.skill_id == first.skill_id, second.version),
        (true, 2)
    );
    let md = f
        .channel
        .dir_path
        .join("Blueprints")
        .join(&b.dir_name)
        .join("blueprint.md");
    let markdown = fs::read_to_string(md).unwrap();
    assert!(markdown.contains("Cortes no tempo da fala"));
    assert!(markdown.contains("## Planos") && markdown.contains("Fundo vermelho chapado"));
    assert!(markdown.contains("## Materiais reais para fornecer"));
    let second_skill = skills.load(&ch, "producao-cores-fortes").unwrap();
    assert_eq!(second_skill.version, 2);
    assert!(second_skill
        .package
        .instructions
        .contains("Fundo vermelho chapado"));
    assert!(second_skill
        .package
        .instructions
        .contains("Foto do produto com fundo limpo"));
    assert!(second_skill
        .package
        .instructions
        .contains("Materiais reais que o usuário precisa fornecer"));
}

/// Programas falsos no lugar do yt-dlp e do Whisper: verifica como o aplicativo os usa.
#[cfg(unix)]
#[tokio::test]
async fn external_programs_are_used_correctly() {
    use std::os::unix::fs::PermissionsExt;
    let f = setup();
    let bin = f.tmp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let source = video(f.tmp.path());
    let script = |name: &str, body: String| {
        fs::write(bin.join(name), body).unwrap();
        fs::set_permissions(bin.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    };
    script("yt-dlp", format!("#!/bin/sh\nfor a; do last=$a; done\n[ \"$1\" = --ignore-config ] || exit 9\ncase $last in *bom*) cp '{}' video.mp4; printf 'WEBVTT\\n\\n00:00.000 --> 00:01.000\\noi\\n' > video.pt.vtt; exit 1;; esac\necho 'ERROR: indisponível' >&2; exit 1\n", source.display()));
    script("whisper", "#!/bin/sh\necho '{\"segments\":[{\"start\":0,\"end\":2,\"text\":\"fala nova\"}]}' > video.json\n".into());
    let path = std::env::var("PATH").unwrap();
    std::env::set_var("PATH", format!("{}:{path}", bin.display()));

    let ch = &f.channel.id;
    let add = |url: &str| {
        f.store
            .lock()
            .unwrap()
            .add_video_ref(ch, "Link", "", url)
            .unwrap()
            .id
    };
    let (good, bad) = (add("https://x.org/bom"), add("https://x.org/ruim"));
    let r = download(&f.store, ch, good).await.unwrap();
    assert!(r.file.is_some() && r.transcript.unwrap().to_string().contains("oi"));
    let err = download(&f.store, ch, bad).await.unwrap_err();
    assert!(err.to_string().contains("indisponível"), "{err}");
    let t = transcribe(&f.store, ch, good, None).await.unwrap();
    assert_eq!(t.segments[0].text, "fala nova");
}
