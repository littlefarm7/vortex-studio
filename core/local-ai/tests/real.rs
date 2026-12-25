//! Baixa o motor e o menor modelo, abre e responde de verdade. Baixa cerca de 3,5 GB.
//!
//! `VORTEX_LOCAL_AI_DIR` guarda a instalação entre execuções e `VORTEX_LOCAL_AI`
//! escolhe outro modelo.

use std::sync::Arc;
use vortex_local_ai::LocalAi;
use vortex_production::Progress;

#[tokio::test]
#[ignore = "baixa cerca de 3,5 GB"]
async fn a_local_model_is_installed_and_answers() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = std::env::var_os("VORTEX_LOCAL_AI_DIR").map_or(tmp.path().into(), Into::into);
    let id = std::env::var("VORTEX_LOCAL_AI").unwrap_or("equilibrado".into());
    let ai_dir: std::path::PathBuf = dir;
    let ai = LocalAi::new(ai_dir.clone());
    let progress: Progress = Arc::new(|step, percent| {
        if percent.is_none_or(|p| p % 50 == 0) {
            println!("{step} {percent:?}");
        }
    });
    println!("{:?}", ai.status().await.machine);
    let speed = ai.install(&id, &progress).await.unwrap();
    println!("ok: {id} a {speed} por segundo");
    let status = ai.status().await;
    let model = status.models.iter().find(|m| m.id == id).unwrap();
    assert!(model.installed && model.speed == Some(speed));
    // Já aberto: responde na hora, no mesmo endereço.
    let (a, b) = (ai.serve(&id).await.unwrap(), ai.serve(&id).await.unwrap());
    assert_eq!(a.url, b.url);

    // O que sobrou de um Vortex derrubado é encerrado, e o modelo abre de novo.
    let program = std::fs::read_dir(ai_dir.join("motor")).unwrap();
    let folder = program
        .flatten()
        .find(|e| e.path().is_dir())
        .unwrap()
        .path();
    let exe = folder.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
    let mut orphan = std::process::Command::new(exe)
        .args(["--port", "18777", "--host", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    LocalAi::close();
    ai.serve(&id).await.unwrap();
    let ended = orphan.try_wait().unwrap().is_some();
    let _ = orphan.kill();
    assert!(ended, "o servidor abandonado continuou aberto");
}
