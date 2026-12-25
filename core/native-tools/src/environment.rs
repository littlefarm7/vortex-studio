//! Ajustes do ambiente quando o aplicativo é aberto pelo ícone, sem terminal.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Acrescenta ao PATH as pastas onde os programas costumam ser instalados. O
/// macOS não as informa a aplicativos abertos pelo ícone, e FFmpeg e Node.js
/// não seriam encontrados. Chame no início, antes de criar outras threads.
///
/// Os programas instalados pelo próprio Vortex vêm primeiro: ele os instala quando o do
/// sistema falta ou é antigo. A pasta entra na lista mesmo vazia, para uma instalação
/// valer sem reiniciar.
pub fn include_common_programs() {
    if let Some(dir) = own_programs() {
        let node = dir.join("node");
        let own = [
            dir.join("bin"),
            if cfg!(windows) {
                node
            } else {
                node.join("bin")
            },
        ];
        let current = std::env::var_os("PATH").unwrap_or_default();
        let dirs = own.into_iter().chain(std::env::split_paths(&current));
        if let Ok(path) = std::env::join_paths(dirs) {
            std::env::set_var("PATH", path);
        }
    }
    if cfg!(windows) {
        return;
    }
    let mut extra = vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        extra.push(Path::new(&home).join(".local/bin"));
    }
    extra.retain(|dir| dir.is_dir());
    let current = std::env::var_os("PATH").unwrap_or_default();
    if let Some(path) = extended(&current, extra) {
        std::env::set_var("PATH", path);
    }
}

/// Pasta dos programas instalados pelo Vortex, dentro dos dados do aplicativo.
pub fn own_programs() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let data = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(data.join("studio.vortex.desktop").join("programas"))
}

/// As pastas novas vão para o fim: o que o usuário configurou tem preferência.
fn extended(current: &OsString, extra: Vec<PathBuf>) -> Option<OsString> {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(current).collect();
    let before = dirs.len();
    for dir in extra {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    (dirs.len() > before)
        .then(|| std::env::join_paths(dirs).ok())
        .flatten()
}

/// Ambiente para programas externos quando o aplicativo roda como AppImage. O
/// pacote aponta bibliotecas, Python e temas para dentro dele, e isso quebraria
/// o navegador, o FFmpeg e outros. `None` retira a variável.
pub(crate) fn outside_appimage() -> Vec<(OsString, Option<OsString>)> {
    match std::env::var("APPDIR") {
        Ok(dir) if dir.len() > 1 => std::env::vars_os()
            .filter_map(|(name, value)| Some((name, without(value.to_str()?, &dir)?)))
            .collect(),
        _ => vec![],
    }
}

/// Retira de uma lista os caminhos do pacote. Devolve `None` se não há nenhum.
fn without(value: &str, dir: &str) -> Option<Option<OsString>> {
    if !value.contains(dir) {
        return None;
    }
    let kept: Vec<&str> = value
        .split(':')
        .filter(|part| !part.is_empty() && !part.contains(dir))
        .collect();
    Some((!kept.is_empty()).then(|| kept.join(":").into()))
}

/// Abre uma pasta ou página no programa padrão do Linux, com o ambiente do sistema.
#[cfg(target_os = "linux")]
pub fn open_external(target: &str) -> std::io::Result<()> {
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    for (name, value) in outside_appimage() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    let mut child = command.spawn()?;
    // Só recolhe o processo: o navegador continua aberto.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn common_folders_go_last_and_only_once() {
        let path = |s: &str| OsString::from(s);
        let extra = || vec!["/opt/homebrew/bin".into(), "/usr/local/bin".into()];
        assert_eq!(
            extended(&path("/usr/bin:/usr/local/bin"), extra()),
            Some(path("/usr/bin:/usr/local/bin:/opt/homebrew/bin"))
        );
        assert_eq!(
            extended(&path("/opt/homebrew/bin:/usr/local/bin"), extra()),
            None
        );
    }

    #[test]
    fn package_paths_do_not_reach_other_programs() {
        let dir = "/tmp/.mount_vortex";
        assert_eq!(without("/usr/bin:/bin", dir), None);
        assert_eq!(
            without("/tmp/.mount_vortex/usr/bin:/usr/bin:/home/a/bin", dir),
            Some(Some("/usr/bin:/home/a/bin".into()))
        );
        assert_eq!(without("/tmp/.mount_vortex/usr/lib/:", dir), Some(None));
    }
}
