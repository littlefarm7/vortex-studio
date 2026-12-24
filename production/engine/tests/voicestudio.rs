//! Fala com o VoiceStudio de verdade, aberto neste computador:
//! `VORTEX_OUT=pasta cargo test -p vortex-production --test voicestudio -- --ignored --nocapture`

use std::{path::PathBuf, sync::Arc, time::Instant};
use vortex_production::*;

#[tokio::test]
#[ignore = "exige o VoiceStudio aberto, com um motor que fale português"]
async fn every_voice_of_an_engine_speaks() {
    let out = PathBuf::from(std::env::var("VORTEX_OUT").unwrap());
    let engine = std::env::var("VORTEX_VOICE_ENGINE").unwrap_or_default();
    let narrator = Narrator::new(out.clone());
    let status = narrator.voicestudio_status().await.unwrap();
    println!("{status:#?}");
    assert_eq!(status.state, VoiceStudioState::Running);
    let progress: Progress = Arc::new(|_, _| {});
    let mut spoken = 0;
    for voice in status.voices.iter().filter(|v| v.id.starts_with(&engine)) {
        let started = Instant::now();
        let choice = Voice {
            engine: VoiceEngine::Voicestudio,
            model: voice.id.clone(),
        };
        let wav = speak_sample(&choice, &narrator, &progress).await.unwrap();
        assert!(
            wav.starts_with(b"RIFF") && wav.len() > 100_000,
            "{}",
            voice.name
        );
        println!("ok: {}, {:.1?}", voice.name, started.elapsed());
        std::fs::write(out.join(format!("{}.wav", voice.name)), wav).unwrap();
        spoken += 1;
    }
    assert!(spoken > 0);
}
