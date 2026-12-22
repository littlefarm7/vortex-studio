//! Ponte entre a interface e os módulos em Rust. Sem regra de negócio aqui.

mod commands;

use std::sync::Mutex;
use tauri::Manager;
use vortex_storage::Store;

pub(crate) struct AppState {
    /// Se o banco não abrir, a janela ainda abre e mostra o motivo.
    store: Mutex<Result<Store, commands::CommandError>>,
    /// Mantém a gravação do log viva até o app fechar.
    _log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let log_guard = app.path().app_log_dir().ok().and_then(|dir| init_log(&dir));
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "aplicativo iniciado");
            let store = commands::database_path(app.handle())
                .and_then(|path| Store::open(&path).map_err(Into::into));
            if let Err(e) = &store {
                tracing::error!(code = e.code, "banco indisponível: {}", e.message);
            }
            app.manage(AppState {
                store: Mutex::new(store),
                _log_guard: log_guard,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_channels,
            commands::create_channel,
            commands::update_channel,
            commands::set_channel_archived,
            commands::relocate_channel,
            commands::open_channel_folder,
            commands::list_projects,
            commands::create_project,
            commands::open_project_folder,
            commands::list_events,
            commands::get_settings,
            commands::set_storage_root,
            commands::detect_tools,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o Vortex Studio");
}

fn init_log(dir: &std::path::Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let file = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("vortex")
        .filename_suffix("log")
        .max_log_files(14)
        .build(dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .ok()?;
    Some(guard)
}
