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

pub fn reregister_shortcuts(app: &tauri::AppHandle, fb: &config::FloatingBarConfig) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    for s in [
        fb.hotkey.as_str(),
        fb.toggle_mic_hotkey.as_str(),
        fb.switch_language_hotkey.as_str(),
        fb.toggle_mute_hotkey.as_str(),
    ] {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Err(err) = gs.register(trimmed) {
            #[cfg(debug_assertions)]
            eprintln!("[nava-shortcut] failed to register '{trimmed}': {err}");
            let _ = tauri::Emitter::emit(
                app,
                "shortcut-error",
                format!("ثبت میانبر «{}» ناموفق بود: {err}", trimmed.replace("CommandOrControl", "Ctrl")),
            );
        }
    }
}

fn handle_global_shortcut(app: &tauri::AppHandle, shortcut_str: &str) {
    use tauri_plugin_global_shortcut::Shortcut;
    let state = app.state::<AppState>();
    let (fb_cfg, selected_lang) = match state.config.lock() {
        Ok(c) => (c.floating_bar.clone(), c.selected_language.clone()),
        Err(_) => return,
    };

    let matches_hotkey = |configured: &str| -> bool {
        let trimmed = configured.trim();
        if trimmed.is_empty() {
            return false;
        }
        if let (Ok(a), Ok(b)) = (trimmed.parse::<Shortcut>(), shortcut_str.parse::<Shortcut>()) {
            a.id() == b.id()
        } else {
            trimmed.eq_ignore_ascii_case(shortcut_str)
        }
    };

    // 1. Ctrl+Shift+Space (or configured visibility hotkey): strictly Show / Hide Nava Bar.
    if matches_hotkey(&fb_cfg.hotkey) {
        let exists = app
            .get_webview_window(floating_window::FLOATING_WINDOW_LABEL)
            .is_some();
        let app_clone = app.clone();
        if exists {
            if let Ok(mut guard) = state.config.lock() {
                guard.floating_bar.enabled = false;
                let _ = config::save_config(&guard);
            }
            let _ = app.run_on_main_thread(move || {
                let _ = floating_window::destroy_floating_window(&app_clone);
            });
        } else {
            let mut next_fb = fb_cfg.clone();
            next_fb.enabled = true;
            if let Ok(mut guard) = state.config.lock() {
                guard.floating_bar.enabled = true;
                let _ = config::save_config(&guard);
            }
            let _ = app.run_on_main_thread(move || {
                let _ = floating_window::create_floating_window(&app_clone, &next_fb);
            });
        }
        return;
    }

    // 2. Toggle Microphone shortcut (empty by default).
    if matches_hotkey(&fb_cfg.toggle_mic_hotkey) {
        if let Ok(mut mic_guard) = state.mic.lock() {
            if mic_guard.is_recording() {
                mic_guard.stop();
                typer::play_cue(CueKind::Pause, fb_cfg.sound_enabled);
            } else {
                let snap = mic_guard.snapshot();
                let lang = if !selected_lang.trim().is_empty() {
                    selected_lang
                } else if !snap.language.trim().is_empty() {
                    snap.language
                } else {
                    "fa".to_string()
                };
                let _ = mic::start_dictation_loop(
                    app.clone(),
                    &mut mic_guard,
                    snap.device_name,
                    lang,
                    fb_cfg.sound_enabled,
                    true,
                );
            }
        }
        return;
    }

    // 3. Switch Language shortcut: cycles installed ASR models in order.
    if matches_hotkey(&fb_cfg.switch_language_hotkey) {
        let langs: Vec<String> = state
            .cached_models
            .lock()
            .ok()
            .map(|list| {
                list.iter()
                    .filter(|m| {
                        m.installed
                            && m.kind == models::ModelKind::Language
                            && m.status == models::ModelStatus::Ok
                    })
                    .map(|m| m.code.split('-').next().unwrap_or("").to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if langs.is_empty() {
            return;
        }
        let next_lang = match langs.iter().position(|l| l == &selected_lang) {
            Some(idx) => langs[(idx + 1) % langs.len()].clone(),
            None => langs[0].clone(),
        };
        if let Ok(mut guard) = state.config.lock() {
            guard.selected_language = next_lang;
            if let Ok(saved) = config::save_config(&guard) {
                *guard = saved.clone();
                let _ = tauri::Emitter::emit_to(
                    app,
                    floating_window::FLOATING_WINDOW_LABEL,
                    floating_window::FLOATING_CONFIG_UPDATED_EVENT,
                    &saved,
                );
            }
        }
        return;
    }

    // 4. Mute / Unmute shortcut.
    if matches_hotkey(&fb_cfg.toggle_mute_hotkey) {
        if let Ok(mic_guard) = state.mic.lock() {
            let _muted = mic_guard.toggle_mute();
            let snap = mic_guard.snapshot();
            let _ = tauri::Emitter::emit(app, mic::DICTATION_STATE_EVENT, &snap);
        }
    }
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
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        handle_global_shortcut(app, &shortcut.to_string());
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
            commands::set_floating_interactive_regions,
            commands::get_floating_direction,
            commands::save_session_audio_as,
            commands::download_silero_vad,
            commands::export_diagnostic_report,
            commands::get_loopback_capabilities,
            commands::list_capturable_windows,
            commands::list_recordings,
            commands::clear_recordings,
            commands::delete_recordings,
            commands::set_mic_gain,
            commands::set_mic_dsp_settings,
            commands::set_mic_monitor,
            commands::switch_capture_source,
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
            reregister_shortcuts(app.handle(), &initial_floating);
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
