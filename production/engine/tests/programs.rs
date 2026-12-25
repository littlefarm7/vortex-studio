//! Baixa e instala os programas de verdade, em uma pasta temporária.

use std::{process::Command, sync::Arc};
use vortex_production::{install_program, Program, Progress};

#[tokio::test]
#[ignore = "baixa cerca de 150 MB"]
async fn programs_are_installed_and_run() {
    let tmp = tempfile::TempDir::new().unwrap();
    let progress: Progress = Arc::new(|step, percent| {
        if percent.is_none_or(|p| p % 50 == 0) {
            println!("{step} {percent:?}");
        }
    });
    let bin = tmp.path().join("bin");
    let node = tmp.path().join("node");
    let node = if cfg!(windows) {
        node
    } else {
        node.join("bin")
    };
    let old = std::env::var_os("PATH").unwrap();
    let path = std::env::join_paths(
        [bin.clone(), node.clone()]
            .into_iter()
            .chain(std::env::split_paths(&old)),
    )
    .unwrap();
    let exe = std::env::consts::EXE_SUFFIX;
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    for (program, files, arg) in [
        (
            Program::Ffmpeg,
            vec![
                bin.join(format!("ffmpeg{exe}")),
                bin.join(format!("ffprobe{exe}")),
            ],
            "-version",
        ),
        (
            Program::Node,
            vec![node.join(format!("node{exe}")), node.join(npm)],
            "--version",
        ),
        (
            Program::YtDlp,
            vec![bin.join(format!("yt-dlp{exe}"))],
            "--version",
        ),
    ] {
        // Instalar de novo troca o que já existe.
        for _ in 0..if program == Program::Node { 2 } else { 1 } {
            install_program(tmp.path(), program, &progress)
                .await
                .unwrap();
        }
        for file in files {
            let out = Command::new(&file)
                .arg(arg)
                .env("PATH", &path)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", file.display());
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            println!("ok: {}", text.lines().next().unwrap_or_default());
        }
    }
    // Não sobra nada pela metade nem pacotes baixados.
    let left: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "{left:?}");
}
