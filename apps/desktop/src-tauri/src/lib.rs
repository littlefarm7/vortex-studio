//! Ponte entre a interface e os módulos em Rust. Sem regra de negócio aqui.

mod agent;
mod celular;
mod commands;
mod editorial;
mod management;
mod media;
mod models;
mod production;
mod skills;
mod video;

use std::sync::Mutex;
use tauri::Manager;
use vortex_storage::Store;

pub(crate) struct AppState {
    chatgpt: std::sync::Arc<vortex_model_router::ChatGptAccount>,
    /// Conta do OpenCode, usada pela assinatura Go.
    opencode: std::sync::Arc<vortex_model_router::OpencodeAccount>,
    /// Se o banco não abrir, a janela ainda abre e mostra o motivo.
    store: Mutex<Result<Store, commands::CommandError>>,
    runs: agent::Runs,
    jobs: video::Jobs,
    /// Mantém a gravação do log viva até o app fechar.
    _log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
}

pub fn run() {
    vortex_native_tools::include_common_programs();
    tauri::Builder::default()
        .channel_interceptor(celular::intercept)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let log_guard = app.path().app_log_dir().ok().and_then(|dir| init_log(&dir));
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "aplicativo iniciado");
            let mut store = commands::database_path(app.handle())
                .and_then(|path| Store::open(&path).map_err(Into::into));
            if let Ok(store) = &mut store {
                management::prepare_store(app.handle(), store);
            }
            if let Err(e) = &store {
                tracing::error!(code = e.code, "banco indisponível: {}", e.message);
            }
            if store.is_ok() {
                let installed = skills::factory(app.handle()).and_then(|skills| {
                    tauri::async_runtime::block_on(skills.install_builtin()).map_err(Into::into)
                });
                if let Err(e) = installed {
                    tracing::error!(code = e.code, "Skills do aplicativo: {}", e.message);
                }
            }
            let media = media::start(app.handle())
                .inspect_err(|e| tracing::error!("servidor de mídia: {e}"))
                .ok();
            app.manage(media);
            app.manage(AppState {
                chatgpt: std::sync::Arc::new(models::chatgpt_account()),
                opencode: std::sync::Arc::new(models::opencode_account()),
                store: Mutex::new(store),
                runs: agent::Runs::default(),
                jobs: video::Jobs::default(),
                _log_guard: log_guard,
            });
            app.manage(celular::Bridge::default());
            app.manage(celular::Celular::default());
            celular::restore(app.handle());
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
            management::manage_channel_summary,
            management::manage_delete_channel,
            management::manage_duplicate_channel,
            management::manage_delete_projects,
            management::manage_update_project,
            management::manage_duplicate_project,
            management::manage_delete_blueprint,
            management::manage_blueprint_dependencies,
            management::manage_duplicate_blueprint,
            management::manage_update_blueprint,
            management::manage_archive_blueprint,
            management::manage_transfer_blueprint,
            management::manage_restore_blueprint_version,
            management::manage_export_blueprint,
            management::manage_import_blueprint,
            management::manage_list_resources,
            management::manage_save_resource,
            management::manage_duplicate_resource,
            management::manage_archive_resource,
            management::manage_delete_resource,
            management::manage_delete_reference,
            management::manage_delete_script,
            management::manage_delete_memory,
            management::manage_delete_render,
            management::manage_delete_file,
            management::manage_list_trash,
            management::manage_restore_trash,
            management::manage_purge_trash,
            management::manage_empty_trash,
            management::manage_get_retention,
            management::manage_set_retention,
            management::manage_purge_expired,
            management::manage_history,
            management::manage_storage,
            management::manage_managed_files,
            management::manage_cleanup,
            management::manage_project_summary,
            management::manage_skill_catalog,
            management::manage_delete_skill,
            management::manage_reset_builtin_skill,
            management::manage_export_skill,
            models::local_ai_status,
            models::install_local_ai,
            models::use_local_ai,
            models::remove_local_ai,
            models::list_providers,
            models::opencode_sign_in,
            models::opencode_sign_out,
            models::claude_sign_in,
            models::chatgpt_sign_in,
            models::chatgpt_sign_out,
            models::chatgpt_models,
            models::chatgpt_usage,
            models::save_provider_url,
            models::save_provider_key,
            models::remove_provider_key,
            models::list_models,
            models::get_model,
            models::set_model,
            media::media_base,
            production::engine_status,
            production::install_engine,
            production::get_voice,
            production::set_voice,
            production::speak_sample,
            production::speak_scene,
            production::get_generator,
            production::set_generator,
            production::save_generator_key,
            production::test_generator,
            production::setup_status,
            production::install_program,
            production::narrator_status,
            production::voicestudio_status,
            production::open_voicestudio,
            production::install_narrator,
            production::uninstall_narrator,
            production::create_voice,
            production::delete_voice,
            production::list_assets,
            production::import_assets,
            production::get_production,
            production::save_production,
            production::refresh_production,
            production::preview_scenes,
            production::render_video,
            production::cancel_production,
            production::get_package,
            production::save_package,
            production::draw_thumbnail,
            production::export_video,
            video::list_references,
            video::add_reference_link,
            video::add_reference_file,
            video::attach_reference_file,
            video::download_reference,
            video::analyze_reference,
            video::cancel_reference_job,
            video::transcribe_reference,
            video::import_reference_transcript,
            video::reference_frame,
            video::list_blueprints,
            video::get_blueprint,
            video::save_blueprint,
            video::set_channel_mold,
            video::create_blueprint_skill,
            skills::list_skills,
            skills::get_skill,
            skills::view_skill_version,
            skills::read_skill_file,
            skills::create_skill,
            skills::update_skill,
            skills::import_skill,
            skills::validate_skill,
            skills::restore_skill,
            skills::set_skill_enabled,
            skills::copy_skill,
            skills::open_skill_folder,
            editorial::web_search,
            editorial::read_page,
            editorial::list_sources,
            editorial::source_content,
            editorial::list_topics,
            editorial::save_topic,
            editorial::list_scripts,
            editorial::get_script,
            editorial::get_storyboard,
            editorial::open_script_storyboard,
            editorial::save_script,
            editorial::create_script_video,
            editorial::get_search_key,
            editorial::save_search_key,
            editorial::remove_search_key,
            agent::list_conversations,
            agent::list_messages,
            agent::list_memories,
            agent::delete_memory,
            agent::send_message,
            agent::get_autonomy,
            agent::set_autonomy,
            agent::cancel_message,
            agent::answer_permission,
            agent::run_state,
            agent::queue_messages,
            agent::clear_queue,
            agent::watch_run,
            celular::celular_status,
            celular::celular_enable,
            celular::celular_pair,
            celular::celular_remove,
        ])
        .build(tauri::generate_context!())
        .expect("falha ao iniciar o Vortex Studio")
        .run(|_, event| {
            // Programas iniciados pelo agente não continuam sem o aplicativo.
            if matches!(event, tauri::RunEvent::Exit) {
                vortex_native_tools::kill_all();
            }
        });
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
