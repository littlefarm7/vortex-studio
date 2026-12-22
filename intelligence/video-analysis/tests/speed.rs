//! `VORTEX_VIDEO=arquivo.mp4 cargo test -p vortex-video-analysis --test speed -- --ignored --nocapture`

use std::{sync::Mutex, time::Instant};
use vortex_storage::{ChannelIdentity, Store};
use vortex_video_analysis::{add_file, analyze};

#[tokio::test]
#[ignore = "mede um vídeo indicado em VORTEX_VIDEO"]
async fn measures_a_given_video() {
    let video = std::env::var("VORTEX_VIDEO").expect("defina VORTEX_VIDEO");
    let tmp = tempfile::TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let identity = ChannelIdentity {
        name: "A".into(),
        ..Default::default()
    };
    let channel = store.create_channel(&identity, tmp.path()).unwrap().id;
    let store = Mutex::new(store);
    let r = add_file(&store, &channel, video.as_ref()).await.unwrap();
    let started = Instant::now();
    let m = analyze(&store, &channel, r.id, &|step| {
        println!("{:>6.1} s  {step}", started.elapsed().as_secs_f32())
    })
    .await
    .unwrap();
    println!("{:>6.1} s  fim", started.elapsed().as_secs_f32());
    println!(
        "{:.0} s de vídeo, {} planos, {:.1} cortes por minuto, {:?} LUFS",
        m.duration,
        m.shots.len(),
        m.cuts_per_minute(),
        m.loudness
    );
}
