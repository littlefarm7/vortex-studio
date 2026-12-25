//! Programas de que o Vortex precisa, instalados na pasta dele com um clique.
//!
//! Nada muda no sistema: não pede senha de administrador, e apagar a pasta desfaz tudo.
//! FFmpeg e Node.js têm versão e assinatura fixas. O yt-dlp muda sempre que os sites
//! mudam: vem na versão mais nova, conferida com a lista de assinaturas dela.

use crate::{
    fail,
    narrator::{client, download, hex, Remote},
    Progress, Result,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Program {
    Ffmpeg,
    Node,
    YtDlp,
}

type System = (&'static str, &'static str, &'static [Remote]);

const FFMPEG: &[System] = &[
    ("linux", "aarch64", &[
        Remote { path: "ffmpeg.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-arm64.gz", size: 25568691, sha256: "754a678672298bc68156adff58aa7385a592c2b30b1d0ae8750c45c915c4bac0" },
        Remote { path: "ffprobe.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-linux-arm64.gz", size: 25493573, sha256: "2ab6aba60ee84412dff9188720703376cb4e7aaf7e0b5e43aa8249f2acae5bf8" },
    ]),
    ("linux", "x86_64", &[
        Remote { path: "ffmpeg.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-x64.gz", size: 29354986, sha256: "bfe8a8fc511530457b528c48d77b5737527b504a3797a9bc4866aeca69c2dffa" },
        Remote { path: "ffprobe.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-linux-x64.gz", size: 29276839, sha256: "25d9b6ccb05e3d9de9e04e31e2506d8dd7f9f0418981965ac6df12e8d3afd067" },
    ]),
    ("macos", "aarch64", &[
        Remote { path: "ffmpeg.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-arm64.gz", size: 19246198, sha256: "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa" },
        Remote { path: "ffprobe.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-arm64.gz", size: 19207077, sha256: "d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be" },
    ]),
    ("macos", "x86_64", &[
        Remote { path: "ffmpeg.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-x64.gz", size: 25296431, sha256: "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106" },
        Remote { path: "ffprobe.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-x64.gz", size: 25239438, sha256: "d4da574d6e2e197bd259b47d69cf262df9e312af24ad960444f6d806d3d4c186" },
    ]),
    ("windows", "x86_64", &[
        Remote { path: "ffmpeg.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-win32-x64.gz", size: 29581307, sha256: "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77" },
        Remote { path: "ffprobe.gz", url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-win32-x64.gz", size: 29521644, sha256: "f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d" },
    ]),
];

const NODE_FOLDER: &str = "node-v22.24.0-";
const NODE: &[System] = &[
    (
        "macos",
        "aarch64",
        &[Remote {
            path: "node.tar.gz",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-darwin-arm64.tar.gz",
            size: 50034294,
            sha256: "3c50870c74752340f1413be9b5005f1b1d71dbbe8e1a890a9425568614a75b5b",
        }],
    ),
    (
        "macos",
        "x86_64",
        &[Remote {
            path: "node.tar.gz",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-darwin-x64.tar.gz",
            size: 51311203,
            sha256: "c31d8e8e0312aa534472f9bbc08745cc00df11ec32038a29a52c34a486478741",
        }],
    ),
    (
        "linux",
        "aarch64",
        &[Remote {
            path: "node.tar.gz",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-linux-arm64.tar.gz",
            size: 56725471,
            sha256: "c43161714546e5d65752727747aa2cec49248b03429bc26d406a8c1b097cee85",
        }],
    ),
    (
        "linux",
        "x86_64",
        &[Remote {
            path: "node.tar.gz",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-linux-x64.tar.gz",
            size: 56917695,
            sha256: "041b90ba23e6cdf953295aa9eb437e4eba1e161eb492d52b63c1860ae428a463",
        }],
    ),
    (
        "windows",
        "aarch64",
        &[Remote {
            path: "node.zip",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-win-arm64.zip",
            size: 31377385,
            sha256: "05f458a6f16a9f035b1ee8e007416892b081fc3e3ce89f8f60feba99a8efae61",
        }],
    ),
    (
        "windows",
        "x86_64",
        &[Remote {
            path: "node.zip",
            url: "https://nodejs.org/dist/v22.24.0/node-v22.24.0-win-x64.zip",
            size: 35732120,
            sha256: "4263b6f719b291ceec663d4416100e745429f3981e76eb97d362409e635e3366",
        }],
    ),
];

fn here(list: &'static [System]) -> Result<&'static [Remote]> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    match list.iter().find(|(o, a, _)| *o == os && *a == arch) {
        Some((.., files)) => Ok(files),
        None => fail(
            "unsupported",
            "O Vortex não tem este programa para o seu sistema. Instale-o pelo site oficial.",
        ),
    }
}

/// Instala em `dir`, a pasta que o aplicativo põe no caminho dos programas.
pub async fn install_program(dir: &Path, program: Program, progress: &Progress) -> Result<()> {
    fs::create_dir_all(dir)?;
    match program {
        Program::Ffmpeg => {
            let files = here(FFMPEG)?;
            download(files, dir, "Baixando o FFmpeg", progress).await?;
            progress("Instalando o FFmpeg", None);
            for file in files {
                let packed = dir.join(file.path);
                let name = file.path.trim_end_matches(".gz");
                let mut unpacked = flate2::read::GzDecoder::new(fs::File::open(&packed)?);
                let partial = dir.join(format!("{name}.parcial"));
                std::io::copy(&mut unpacked, &mut fs::File::create(&partial)?)?;
                ready(&partial, &dir.join("bin").join(executable(name)))?;
                fs::remove_file(packed)?;
            }
        }
        Program::Node => {
            let files = here(NODE)?;
            download(files, dir, "Baixando o Node.js", progress).await?;
            progress("Instalando o Node.js", None);
            let packed = dir.join(files[0].path);
            let tmp = tempfile::TempDir::new_in(dir)?;
            if cfg!(windows) {
                let broken = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
                zip::ZipArchive::new(fs::File::open(&packed)?)
                    .and_then(|mut z| z.extract(tmp.path()))
                    .map_err(broken)?;
            } else {
                let unpacked = flate2::read::GzDecoder::new(fs::File::open(&packed)?);
                tar::Archive::new(unpacked).unpack(tmp.path())?;
            }
            let inside = fs::read_dir(tmp.path())?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().starts_with(NODE_FOLDER));
            let Some(inside) = inside else {
                return fail("invalid", "O pacote do Node.js veio incompleto.");
            };
            let target = dir.join("node");
            if target.exists() {
                fs::remove_dir_all(&target)?;
            }
            fs::rename(inside.path(), target)?;
            fs::remove_file(packed)?;
        }
        Program::YtDlp => {
            let name = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("windows", _) => "yt-dlp.exe",
                ("macos", _) => "yt-dlp_macos",
                ("linux", "x86_64") => "yt-dlp_linux",
                ("linux", "aarch64") => "yt-dlp_linux_aarch64",
                _ => {
                    return fail(
                        "unsupported",
                        "O yt-dlp não tem um programa pronto para o seu sistema.",
                    )
                }
            };
            progress("Baixando o yt-dlp", None);
            let list = get("SHA2-256SUMS").await?;
            let list = String::from_utf8_lossy(&list).into_owned();
            let wanted = list.lines().find_map(|l| {
                let (sum, file) = l.split_once("  ")?;
                (file.trim() == name).then(|| sum.to_lowercase())
            });
            let bytes = get(name).await?;
            if wanted.as_deref() != Some(hex(&Sha256::digest(&bytes)).as_str()) {
                return fail(
                    "checksum",
                    "O yt-dlp baixado não confere com a assinatura dele. Tente de novo.",
                );
            }
            let partial = dir.join("yt-dlp.parcial");
            fs::File::create(&partial)?.write_all(&bytes)?;
            ready(&partial, &dir.join("bin").join(executable("yt-dlp")))?;
        }
    }
    Ok(())
}

async fn get(name: &str) -> Result<Vec<u8>> {
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{name}");
    let offline = "Sem conexão para baixar o yt-dlp. Tente de novo.";
    let Ok(answer) = client()?.get(url).send().await else {
        return fail("network", offline);
    };
    if !answer.status().is_success() {
        return fail(
            "network",
            format!("O servidor recusou o yt-dlp: {}.", answer.status()),
        );
    }
    match answer.bytes().await {
        Ok(bytes) => Ok(bytes.to_vec()),
        Err(_) => fail("network", offline),
    }
}

fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// Torna executável e põe no lugar, sem deixar um programa pela metade.
fn ready(partial: &Path, target: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(partial, fs::Permissions::from_mode(0o755))?;
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(partial, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_system_of_the_releases_is_covered() {
        for (os, arch) in [
            ("linux", "x86_64"),
            ("windows", "x86_64"),
            ("macos", "x86_64"),
            ("macos", "aarch64"),
        ] {
            for (list, count) in [(FFMPEG, 2), (NODE, 1)] {
                let found = list.iter().find(|(o, a, _)| *o == os && *a == arch);
                assert_eq!(found.unwrap().2.len(), count, "{os} {arch}");
            }
        }
    }
}
