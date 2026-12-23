//! Detecção dos programas externos. Nada é instalado nem alterado.

use serde::Serialize;
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(8);

struct Program {
    id: &'static str,
    /// Nomes possíveis do executável, em ordem de preferência.
    commands: &'static [&'static str],
    /// Vazio: só confere se está no PATH, para programas lentos de abrir.
    version_arg: &'static str,
}

const PROGRAMS: &[Program] = &[
    Program {
        id: "ffmpeg",
        commands: &["ffmpeg"],
        version_arg: "-version",
    },
    Program {
        id: "ffprobe",
        commands: &["ffprobe"],
        version_arg: "-version",
    },
    Program {
        id: "node",
        commands: &["node"],
        version_arg: "--version",
    },
    Program {
        id: "python",
        commands: &["python3", "python"],
        version_arg: "--version",
    },
    Program {
        id: "yt-dlp",
        commands: &["yt-dlp"],
        version_arg: "--version",
    },
    Program {
        id: "whisper",
        commands: &["whisper"],
        version_arg: "",
    },
    Program {
        id: "claude",
        commands: &["claude"],
        version_arg: "--version",
    },
    Program {
        id: "ollama",
        commands: &["ollama"],
        version_arg: "--version",
    },
    Program {
        id: "llama.cpp",
        commands: &["llama-server"],
        version_arg: "--version",
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatus {
    pub id: &'static str,
    /// Primeira linha da saída de versão; `None` se o programa não respondeu.
    pub version: Option<String>,
}

/// Consulta todos os programas em paralelo.
pub fn detect_tools() -> Vec<ToolStatus> {
    thread::scope(|s| {
        let handles: Vec<_> = PROGRAMS
            .iter()
            .map(|p| {
                s.spawn(|| ToolStatus {
                    id: p.id,
                    version: p.commands.iter().find_map(|c| version_of(c, p.version_arg)),
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// Primeiro comando da lista que responde a `--version`.
pub fn first_working(commands: &[&'static str]) -> Option<&'static str> {
    commands
        .iter()
        .copied()
        .find(|c| version_of(c, "--version").is_some())
}

/// Procura o programa no PATH, sem executá-lo.
pub fn is_installed(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| find_in(program, std::env::split_paths(&path)).is_some())
}

/// Caminho do programa, no PATH ou na pasta pessoal de programas, que o Windows
/// nem sempre coloca no PATH.
pub fn find_program(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let own = home.map(|h| PathBuf::from(h).join(".local").join("bin"));
    find_in(program, std::env::split_paths(&path).chain(own))
}

fn find_in(program: &str, dirs: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    if program.is_empty() || program.contains(['/', '\\']) {
        return None;
    }
    let extensions: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    dirs.flat_map(|dir| {
        extensions
            .iter()
            .map(move |e| dir.join(format!("{program}{e}")))
    })
    .find(|file| file.is_file())
}

fn version_of(command: &str, arg: &str) -> Option<String> {
    if arg.is_empty() {
        return is_installed(command).then(|| "Instalado".into());
    }
    let mut cmd = Command::new(command);
    cmd.arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in crate::environment::outside_appimage() {
        match value {
            Some(value) => cmd.env(name, value),
            None => cmd.env_remove(name),
        };
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    if out.trim().is_empty() {
        child.stderr.take()?.read_to_string(&mut out).ok()?;
    }
    // O Ollama imprime um aviso antes da versão quando o servidor está parado.
    let line = out
        .lines()
        .map(str::trim)
        .find(|l| l.contains(|c: char| c.is_ascii_digit()))?;
    let line = line.split(" Copyright").next().unwrap_or(line);
    Some(line.chars().take(120).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_program_is_not_reported_as_installed() {
        assert_eq!(version_of("vortex-programa-inexistente", "--version"), None);
    }

    #[test]
    fn programs_are_found_without_running_them() {
        assert!(is_installed("cargo"));
        assert!(!is_installed("vortex-programa-inexistente"));
        assert!(
            !is_installed("/bin/sh"),
            "caminhos não são nomes de programa"
        );
    }

    #[test]
    fn failing_program_is_not_reported_as_installed() {
        assert_eq!(version_of("cargo", "--opcao-inexistente"), None);
    }

    #[test]
    fn installed_program_reports_its_version() {
        assert!(version_of("cargo", "--version")
            .unwrap()
            .starts_with("cargo"));
    }
}
