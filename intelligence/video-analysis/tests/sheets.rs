//! Grava as imagens que o agente vê de um vídeo, para conferir a olho:
//! `VORTEX_VIDEO=video.mp4 VORTEX_OUT=pasta cargo test -p vortex-video-analysis --test sheets -- --ignored --nocapture`

use std::{path::PathBuf, sync::Mutex};
use vortex_storage::{ChannelIdentity, Store};
use vortex_video_analysis::*;

#[tokio::test]
#[ignore = "usa um vídeo indicado em VORTEX_VIDEO"]
async fn writes_what_the_agent_sees() {
    let path = |name: &str| PathBuf::from(std::env::var(name).unwrap());
    let (video, out) = (path("VORTEX_VIDEO"), path("VORTEX_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let tmp = tempfile::TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let identity = ChannelIdentity {
        name: "Teste".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap().id;
    let store = Mutex::new(store);
    let id = add_file(&store, &channel, &video).await.unwrap().id;
    let started = std::time::Instant::now();
    analyze(&store, &channel, id, &|_| {}).await.unwrap();
    println!("análise: {:.1?}", started.elapsed());
    let reference = store.lock().unwrap().get_video_ref(&channel, id).unwrap();
    let m: Measurements = serde_json::from_value(reference.measurements.unwrap()).unwrap();
    println!("{m:#?}");
    let started = std::time::Instant::now();
    let (sheet, numbers) = overview(&store, &channel, id, 20).await.unwrap();
    println!("visão geral: {:.1?}, {numbers:?}", started.elapsed());
    std::fs::write(out.join("geral.jpg"), sheet).unwrap();
    for at in [0.0, m.duration / 3.0, m.duration * 2.0 / 3.0] {
        let started = std::time::Instant::now();
        let (strip, times) = motion(&store, &channel, id, at, 1.5).await.unwrap();
        println!("tira de {at:.1} s: {:.1?}, {times:.2?}", started.elapsed());
        std::fs::write(out.join(format!("tira-{at:.0}.jpg")), strip).unwrap();
    }
}
