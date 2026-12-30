mod asr_engine;
mod audio_decoder;
mod audio_dsp;
mod commands;
mod config;
mod crash_handler;
mod floating_window;
mod loopback;
mod mic;
mod model_catalog;
mod model_validator;
mod models;
mod recordings;
mod stats;
mod storage;
mod system_stats;
mod tray;
mod typer;
mod window_manager;

use asr_engine::AsrEngine;
use config::AppConfig;
use mic::MicController;
use stats::AppStats;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Manager, RunEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use typer::{CueKind, TyperState};

pub struct AppState {
    pub quitting: AtomicBool,
    pub floating_busy: AtomicBool,
    pub scan_in_flight: AtomicBool,
    pub cached_models: Mutex<Vec<models::ModelInfo>>,
    pub config: Mutex<AppConfig>,
    pub asr_engine: Mutex<AsrEngine>,
    pub stats: Mutex<AppStats>,
    pub mic: Mutex<MicController>,
    pub typer: Mutex<TyperState>,
}

pub fn is_hardened_for_app(app: &tauri::AppHandle) -> bool {
    if cfg!(feature = "hardened") {
        return true;
    }
    app.state::<AppState>()
        .config
        .lock()
        .map(|c| c.disable_devtools)
        .unwrap_or(false)
}

pub fn apply_hardening(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        let _ = window.with_webview(move |webview| {
            use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
            use windows_core::Interface;
            unsafe {
                let controller = webview.controller();
                if let Ok(core) = controller.CoreWebView2() {
                    if let Ok(settings) = core.Settings() {
                        let _ = settings.SetAreDevToolsEnabled(false);
                        let _ = settings.SetAreDefaultContextMenusEnabled(false);
                        if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                            let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(false);
                        }
                    }
                }
            }
        });
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

pub fn run_model_validator_cli(path_str: &str, kind: &str) -> Result<(), String> {
    let path = std::path::Path::new(path_str);
    model_validator::validate_model_in_subprocess(path, kind)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config();
    let initial_stats = stats::load_stats();
    let launch_minimized = initial_config.launch_minimized;
    let initial_floating = initial_config.floating_bar.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let state = app.state::<AppState>();
                        let (sound_enabled, fallback_lang) = state
                            .config
                            .lock()
                            .ok()
                            .map(|c| {
                                let lang = c
                                    .custom_models
                                    .first()
                                    .map(|m| m.slug.clone())
                                    .unwrap_or_else(|| "fa".to_string());
                                (c.floating_bar.sound_enabled, lang)
                            })
                            .unwrap_or((true, "fa".to_string()));
                        if let Ok(mut mic_guard) = state.mic.lock() {
                            if mic_guard.is_recording() {
                                mic_guard.stop();
                                typer::play_cue(CueKind::Pause, sound_enabled);
                            } else {
                                let snap = mic_guard.snapshot();
                                let lang = if snap.language.trim().is_empty() {
                                    fallback_lang
                                } else {
                                    snap.language
                                };
                                let _ = mic::start_dictation_loop(
                                    app.clone(),
                                    &mut mic_guard,
                                    snap.device_name,
                                    lang,
                                    sound_enabled,
                                    true,
                                );
                            }
                        };
                    }
                })
                .build(),
        )
        .manage(AppState {
            quitting: AtomicBool::new(false),
            floating_busy: AtomicBool::new(false),
            scan_in_flight: AtomicBool::new(false),
            cached_models: Mutex::new(Vec::new()),
            config: Mutex::new(initial_config),
            asr_engine: Mutex::new(AsrEngine::default()),
            stats: Mutex::new(initial_stats),
            mic: Mutex::new(MicController::default()),
            typer: Mutex::new(TyperState::default()),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_stats,
            commands::scan_models,
            commands::list_installed_asr_models,
            commands::transcribe_audio_file,
            commands::get_stats,
            commands::reset_stats,
            commands::show_floating_bar,
            commands::hide_floating_bar,
            commands::floating_bar_ready,
            commands::apply_floating_config,
            commands::save_floating_position,
            commands::snap_floating_to_edge,
            commands::set_floating_dock_collapsed,
            commands::set_floating_menu_expanded,
            commands::save_session_audio_as,
            commands::download_silero_vad,
            commands::export_diagnostic_report,
            commands::get_loopback_capabilities,
            commands::list_capturable_windows,
            commands::list_recordings,
            commands::clear_recordings,
            commands::delete_recordings,
            commands::set_mic_gain,
            commands::set_mic_monitor,
            commands::get_logical_cpu_count,
            commands::list_mic_devices,
            commands::toggle_mic_mute,
            commands::start_dictation,
            commands::start_playground_stream,
            commands::pause_dictation,
            commands::get_dictation_state,
            commands::toggle_target_lock,
            commands::get_target_lock,
            commands::fetch_remote_models,
            commands::download_model,
            commands::import_manual_model,
            commands::get_storage_stats,
            commands::get_config,
            commands::save_config,
            commands::get_models_dir,
            commands::get_app_version,
            commands::minimize_window,
            commands::toggle_maximize_window,
            commands::close_to_tray,
            commands::check_for_updates,
        ])
        .setup(move |app| {
            crash_handler::install_panic_hook(app.handle().clone());
            let _ = config::ensure_app_directories();
            tray::setup_tray(app.handle())?;
            let _ = app
                .global_shortcut()
                .register(initial_floating.hotkey.as_str());
            if !launch_minimized {
                window_manager::create_main_window(app.handle())?;
            }
            if initial_floating.enabled {
                let _ = floating_window::create_floating_window(app.handle(), &initial_floating);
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
