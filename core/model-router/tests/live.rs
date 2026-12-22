//! `VORTEX_LIVE_VISION=modelo cargo test -p vortex-model-router --test live -- --ignored --nocapture`

use vortex_model_router::{Connection, ProviderKind};

#[tokio::test]
#[ignore = "exige o Ollama aberto, um modelo com visão e o FFmpeg"]
async fn real_model_sees_an_image() {
    let model = std::env::var("VORTEX_LIVE_VISION").expect("defina VORTEX_LIVE_VISION");
    let out = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=384x384:d=1",
            "-frames:v",
            "1",
        ])
        .args(["-f", "image2pipe", "-c:v", "mjpeg", "-"])
        .output()
        .unwrap();
    let connection = Connection::new(ProviderKind::Ollama, None, None).unwrap();
    let answer = connection
        .open(&model)
        .unwrap()
        .look(
            "What is the main color of this image? Answer with one word.",
            vec![out.stdout],
        )
        .await
        .unwrap();
    println!("resposta: {answer}");
    assert!(answer.to_lowercase().contains("red"));
}
