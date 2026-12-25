//! Instala os narradores e gera falas reais. Baixa alguns GB.
//!
//! `VORTEX_NARRATOR_DIR` guarda a instalação entre execuções. Defina
//! `VORTEX_DESIGNER=1` para incluir o criador de vozes.

use std::sync::Arc;
use vortex_production::{speak_sample, Component, Narrator, Progress, Voice, VoiceEngine};

#[tokio::test]
#[ignore = "baixa alguns GB e exige FFmpeg"]
async fn natural_voices_speak() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = std::env::var_os("VORTEX_NARRATOR_DIR").map_or(tmp.path().into(), Into::into);
    std::fs::create_dir_all(&dir).unwrap();
    let narrator = Narrator::new(dir);
    let progress: Progress = Arc::new(|step, percent| {
        if percent.is_none_or(|p| p % 25 == 0) {
            println!("{step} {percent:?}");
        }
    });
    let mut components = vec![Component::Voicebox, Component::Kokoro, Component::Qwen];
    if std::env::var_os("VORTEX_DESIGNER").is_some() {
        components.push(Component::Designer);
    }
    for component in components {
        let status = serde_json::to_value(narrator.status()).unwrap();
        let name = serde_json::to_value(component).unwrap();
        if status[name.as_str().unwrap()] != true {
            narrator.install(component, &progress).await.unwrap();
        }
    }
    let status = narrator.status();
    assert!(status.voicebox && status.kokoro && status.qwen);

    let mut voices = vec![];
    if status.designer {
        let created = narrator
            .create_voice(
                "Suspense",
                "Voz masculina de 50 anos, grave e misteriosa, ritmo lento",
                &progress,
            )
            .await
            .unwrap();
        voices.push((VoiceEngine::Voicebox, created.id));
    }
    voices.push((VoiceEngine::Voicebox, "narrador".to_string()));
    voices.push((VoiceEngine::Voicebox, "narradora".to_string()));
    voices.push((VoiceEngine::Kokoro, "pm_alex".to_string()));
    voices.push((VoiceEngine::Qwen, "documentario".to_string()));
    for (engine, model) in voices {
        let voice = Voice { engine, model };
        let started = std::time::Instant::now();
        let wav = speak_sample(&voice, &narrator, &progress).await.unwrap();
        // 48 kHz, estéreo, 16 bits.
        let seconds = wav.len() as f64 / 192_000.0;
        println!("{voice:?}: {seconds:.1} s em {:.0?}", started.elapsed());
        assert!((1.5..8.0).contains(&seconds), "{seconds}");
        if let Some(dir) = std::env::var_os("VORTEX_KEEP") {
            let file = format!("{:?}-{}.wav", voice.engine, voice.model);
            std::fs::write(std::path::Path::new(&dir).join(file), wav).unwrap();
        }
    }
    for voice in narrator.status().voices.iter().filter(|v| v.custom) {
        narrator.delete_voice(&voice.id).unwrap();
    }
    assert!(narrator.status().voices.iter().all(|v| !v.custom));
}
