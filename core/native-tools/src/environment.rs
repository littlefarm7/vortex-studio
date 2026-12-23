//! Ajustes do ambiente quando o aplicativo é aberto pelo ícone, sem terminal.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Variáveis que o AppImage define para si e que quebrariam outros programas:
/// eles carregariam as bibliotecas do pacote no lugar das do sistema.
const APPIMAGE_ONLY: &[&str] = &["LD_LIBRARY_PATH", "LD_PRELOAD", "PYTHONHOME", "PYTHONPATH"];

/// Acrescenta ao PATH as pastas onde os programas costumam ser instalados. O
/// macOS não as informa a aplicativos abertos pelo ícone, e FFmpeg e Node.js
/// não seriam encontrados. Chame no início, antes de criar outras threads.
pub fn include_common_programs() {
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

/// Variáveis a retirar dos programas externos.
pub(crate) fn unwanted() -> &'static [&'static str] {
    if std::env::var_os("APPIMAGE").is_some() {
        APPIMAGE_ONLY
    } else {
        &[]
    }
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
}
