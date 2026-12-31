//! Uma referência com fala acelerada gera uma narração acelerada. Baixa cerca de 1,3 GB.
//!
//! `VORTEX_NARRATOR_DIR` guarda a instalação entre execuções.

use std::{fs, process::Command, sync::Arc, sync::Mutex};
use vortex_editorial::{Scene, ScriptDoc, Section};
use vortex_production::*;
use vortex_storage::*;
use vortex_video_analysis as video;

const TEXT: &str = "O gelo do Ártico recuou mais uma vez neste verão, e uma nova rota apareceu no mapa. \
Quem chegar primeiro controla a passagem entre a Ásia e a Europa, e isso muda o preço de tudo o que você compra.";

fn seconds(wav: &[u8]) -> f64 {
    // 48 kHz, estéreo, 16 bits.
    wav.len() as f64 / 192_000.0
}

#[tokio::test]
#[ignore = "baixa cerca de 600 MB e exige FFmpeg"]
async fn a_fast_reference_makes_a_fast_narration() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir =
        std::env::var_os("VORTEX_NARRATOR_DIR").map_or(tmp.path().join("narrator"), Into::into);
    fs::create_dir_all(&dir).unwrap();
    let narrator = Narrator::new(dir);
    let progress: Progress = Arc::new(|_, _| {});
    for (component, ready) in [
        (Component::Piper, narrator.status().piper),
        (Component::Listener, narrator.status().listener),
    ] {
        if !ready {
            narrator.install(component, &progress).await.unwrap();
        }
    }
    let voice = Voice {
        engine: VoiceEngine::Piper,
        model: "faber".into(),
    };
    for voice_id in ["faber", "cadu", "jeff"] {
        let voice = Voice {
            model: voice_id.into(),
            ..voice.clone()
        };
        let wav = speak_sample(&voice, &narrator, &progress).await.unwrap();
        assert!((1.5..6.0).contains(&seconds(&wav)), "{voice_id}");
    }

    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let identity = ChannelIdentity {
        name: "Canal".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap();
    let store = Mutex::new(store);
    let script = || {
        let doc = ScriptDoc {
            title: "A corrida pelo Ártico".into(),
            format: Format::Portrait,
            target_seconds: 10,
            summary: String::new(),
            scenes: vec![Scene {
                section: Section::Hook,
                narration: TEXT.into(),
                visual: "Mapa".into(),
                duration_seconds: 10.0,
                ..Default::default()
            }],
        };
        let mut store = store.lock().unwrap();
        let saved =
            vortex_editorial::save(&mut store, &channel.id, None, None, doc, Author::User, "");
        let script = saved.unwrap().script.id;
        vortex_editorial::create_video(&mut store, &channel.id, script).unwrap()
    };
    let speak = async |project: &Project| {
        let plan = load_or_create(&mut store.lock().unwrap(), &channel.id, &project.id);
        let pace = plan.unwrap().1.pace;
        let wav = narrate(
            &store,
            &narrator,
            &channel.id,
            &project.id,
            None,
            1,
            &voice,
            &progress,
        );
        (pace, wav.await.unwrap())
    };
    let (pace, natural) = speak(&script()).await;
    assert_eq!(pace, None);

    // A referência: a mesma voz, 45% mais rápida.
    let (wav, mp4) = (tmp.path().join("fala.wav"), tmp.path().join("ref.mp4"));
    fs::write(&wav, &natural).unwrap();
    let made = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=180x320:r=25",
            "-i",
        ])
        .arg(&wav)
        .args(["-af", "atempo=1.45", "-shortest", "-pix_fmt", "yuv420p"])
        .arg(&mp4)
        .status();
    assert!(made.unwrap().success());
    let id = video::add_file(&store, &channel.id, &mp4).await.unwrap().id;
    video::analyze(&store, &channel.id, id, &|_| {})
        .await
        .unwrap();
    let listener = narrator.listener().unwrap();
    video::listen(&store, &channel.id, id, &listener).await;
    {
        let mut store = store.lock().unwrap();
        let interpretation = video::Interpretation {
            techniques: vec![video::Technique {
                name: "Narração acelerada".into(),
                how: "Fala rápida, sem pausas.".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mold = video::save(
            &mut store,
            &channel.id,
            None,
            "Molde",
            &[id],
            interpretation,
            Author::Agent,
            "",
        )
        .unwrap();
        store.set_mold(&channel.id, mold.id).unwrap();
    }
    let (pace, fast) = speak(&script()).await;
    let gain = seconds(&natural) / seconds(&fast);
    println!(
        "ok: referência a {:.0} palavras por minuto; narração de {:.1} s para {:.1} s, {gain:.2} vezes",
        pace.unwrap(),
        seconds(&natural),
        seconds(&fast)
    );
    // O ganho máximo é 1,6; a duração arredondada dos wav pode passar um pouco disso.
    assert!((1.2..=1.62).contains(&gain), "{gain}");
    if let Some(dir) = std::env::var_os("VORTEX_KEEP") {
        let dir = std::path::PathBuf::from(dir);
        fs::write(dir.join("ritmo-natural.wav"), natural).unwrap();
        fs::write(dir.join("ritmo-acelerado.wav"), fast).unwrap();
    }

    // Um vídeo sem fala não atrapalha, e não é ouvido duas vezes.
    let made = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=180x320:r=25:d=2",
        ])
        .args(["-pix_fmt", "yuv420p"])
        .arg(tmp.path().join("mudo.mp4"))
        .status();
    assert!(made.unwrap().success());
    let mute = tmp.path().join("mudo.mp4");
    let id = video::add_file(&store, &channel.id, &mute);
    let id = id.await.unwrap().id;
    video::listen(&store, &channel.id, id, &listener).await;
    let found = store
        .lock()
        .unwrap()
        .get_video_ref(&channel.id, id)
        .unwrap();
    assert!(found.transcript.is_none());
}
