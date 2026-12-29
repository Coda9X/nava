mod commands;
mod config;
mod model_catalog;
mod models;
mod storage;
mod system_stats;
mod tray;
mod window_manager;

use config::AppConfig;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Manager, RunEvent};

pub struct AppState {
    pub quitting: AtomicBool,
    pub config: Mutex<AppConfig>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config();
    let launch_minimized = initial_config.launch_minimized;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            quitting: AtomicBool::new(false),
            config: Mutex::new(initial_config),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_stats,
            commands::scan_models,
            commands::fetch_remote_models,
            commands::download_model,
            commands::import_manual_model,
            commands::get_storage_stats,
            commands::get_config,
            commands::save_config,
            commands::get_models_dir,
            commands::get_app_version,
            commands::minimize_window,
            commands::close_to_tray,
            commands::check_for_updates,
        ])
        .setup(move |app| {
            let _ = config::ensure_app_directories();
            tray::setup_tray(app.handle())?;
            if !launch_minimized {
                window_manager::create_main_window(app.handle())?;
            }
            system_stats::start_stats_monitor(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Nava application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            let state = app_handle.state::<AppState>();
            if !state.quitting.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
    });
}
