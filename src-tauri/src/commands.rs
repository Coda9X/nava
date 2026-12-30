use crate::asr_engine::{resolve_model_for_language, TranscriptionResult};
use crate::audio_decoder::decode_audio_to_16k_mono;
use crate::config::{self, AppConfig, CustomModelMeta};
use crate::floating_window;
use crate::mic::{self, DictationStateSnapshot, MicDeviceInfo};
use crate::model_catalog::{self, RemoteCatalogResult};
use crate::models::{scan_models_in_dir_with_custom, ModelInfo, ModelKind, ModelStatus};
use crate::stats::{self, AppStats, StatsSummary};
use crate::typer::{self, CueKind, TargetLockInfo};
use crate::storage::{calculate_storage_stats, StorageStats};
use crate::system_stats::{read_current_stats, SystemStats};
use crate::window_manager::{destroy_main_window, minimize_main_window};
use crate::AppState;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub configured: bool,
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub message: String,
}

#[tauri::command]
pub async fn get_system_stats() -> Result<SystemStats, String> {
    tokio::task::spawn_blocking(read_current_stats)
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn scan_models(state: State<'_, AppState>) -> Result<Vec<ModelInfo>, String> {
    let dir = config::models_dir();
    let custom_models = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .custom_models
        .clone();
    tokio::task::spawn_blocking(move || scan_models_in_dir_with_custom(&dir, &custom_models))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn list_installed_asr_models(state: State<'_, AppState>) -> Result<Vec<ModelInfo>, String> {
    let dir = config::models_dir();
    let custom_models = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .custom_models
        .clone();
    tokio::task::spawn_blocking(move || {
        scan_models_in_dir_with_custom(&dir, &custom_models)
            .into_iter()
            .filter(|m| m.installed && m.kind == ModelKind::Language && m.status == ModelStatus::Ok)
            .collect()
    })
    .await
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn transcribe_audio_file(
    app: AppHandle,
    file_path: String,
    language: String,
) -> Result<TranscriptionResult, String> {
    let dir = config::models_dir();
    let asr_path = resolve_model_for_language(&dir, &language)?;
    let vad_path = dir.join("silero_vad.onnx");
    let audio_path = std::path::PathBuf::from(file_path);

    tokio::task::spawn_blocking(move || {
        let samples = decode_audio_to_16k_mono(&audio_path)?;
        let state = app.state::<AppState>();
        let result = {
            let mut engine = state.asr_engine.lock().map_err(|err| err.to_string())?;
            engine.transcribe_samples(&asr_path, &vad_path, &language, &samples)?
        };
        let word_count = result.words.len() as u64;
        if let Ok(mut guard) = state.stats.lock() {
            stats::record_session_in_stats(
                &mut guard,
                word_count,
                result.duration_ms,
                &result.language,
                Some("Nava Playground"),
            );
            let _ = stats::save_stats(&guard);
        }
        Ok(result)
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub fn get_stats(state: State<'_, AppState>) -> Result<StatsSummary, String> {
    let guard = state.stats.lock().map_err(|err| err.to_string())?;
    Ok(stats::summarize_stats(&guard))
}

#[tauri::command]
pub fn reset_stats(state: State<'_, AppState>) -> Result<StatsSummary, String> {
    let empty = AppStats::default();
    stats::save_stats(&empty).map_err(|err| err.to_string())?;
    let mut guard = state.stats.lock().map_err(|err| err.to_string())?;
    *guard = empty;
    Ok(stats::summarize_stats(&guard))
}

#[tauri::command]
pub fn show_floating_bar(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    floating_window::create_floating_window(&app, &cfg).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn floating_bar_ready(app: AppHandle) -> Result<(), String> {
    floating_window::reveal_floating_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn hide_floating_bar(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let _ = floating_window::destroy_floating_window(&app);
    let mut guard = state.config.lock().map_err(|err| err.to_string())?;
    guard.floating_bar.enabled = false;
    let saved = config::save_config(&guard).map_err(|err| err.to_string())?;
    *guard = saved;
    Ok(())
}

#[tauri::command]
pub fn apply_floating_config(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    if cfg.enabled {
        floating_window::create_floating_window(&app, &cfg).map_err(|err| err.to_string())?;
        floating_window::update_floating_geometry(&app, &cfg).map_err(|err| err.to_string())?;
    } else {
        floating_window::destroy_floating_window(&app).map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn save_floating_position(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
) -> Result<(), String> {
    let mut guard = state.config.lock().map_err(|err| err.to_string())?;
    guard.floating_bar.x = Some(x);
    guard.floating_bar.y = Some(y);
    let saved = config::save_config(&guard).map_err(|err| err.to_string())?;
    *guard = saved;
    Ok(())
}

#[tauri::command]
pub fn list_mic_devices() -> Result<Vec<MicDeviceInfo>, String> {
    mic::list_input_devices()
}

#[tauri::command]
pub fn toggle_mic_mute(state: State<'_, AppState>) -> Result<bool, String> {
    let guard = state.mic.lock().map_err(|err| err.to_string())?;
    Ok(guard.toggle_mute())
}

#[tauri::command]
pub fn start_dictation(
    app: AppHandle,
    state: State<'_, AppState>,
    device_name: Option<String>,
    language: String,
) -> Result<DictationStateSnapshot, String> {
    let sound_enabled = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .sound_enabled;
    let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
    mic::start_dictation_loop(
        app,
        &mut mic_guard,
        device_name,
        language,
        sound_enabled,
        true,
    )
}

#[tauri::command]
pub fn start_playground_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    device_name: Option<String>,
    language: String,
) -> Result<DictationStateSnapshot, String> {
    let sound_enabled = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .sound_enabled;
    let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
    mic::start_dictation_loop(
        app,
        &mut mic_guard,
        device_name,
        language,
        sound_enabled,
        false,
    )
}

#[tauri::command]
pub fn pause_dictation(
    state: State<'_, AppState>,
) -> Result<DictationStateSnapshot, String> {
    let sound_enabled = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .sound_enabled;
    let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
    if mic_guard.is_recording() {
        mic_guard.stop();
        typer::play_cue(CueKind::Pause, sound_enabled);
    }
    Ok(mic_guard.snapshot())
}

#[tauri::command]
pub fn get_dictation_state(
    state: State<'_, AppState>,
) -> Result<DictationStateSnapshot, String> {
    let guard = state.mic.lock().map_err(|err| err.to_string())?;
    Ok(guard.snapshot())
}

#[tauri::command]
pub fn toggle_target_lock(state: State<'_, AppState>) -> Result<TargetLockInfo, String> {
    let sound_enabled = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .sound_enabled;
    let mut guard = state.typer.lock().map_err(|err| err.to_string())?;
    let info = guard.toggle_lock();
    typer::play_cue(
        if info.locked {
            CueKind::Lock
        } else {
            CueKind::Unlock
        },
        sound_enabled,
    );
    Ok(info)
}

#[tauri::command]
pub fn get_target_lock(state: State<'_, AppState>) -> Result<TargetLockInfo, String> {
    let guard = state.typer.lock().map_err(|err| err.to_string())?;
    Ok(guard.info())
}

#[tauri::command]
pub async fn fetch_remote_models(use_system_proxy: bool) -> Result<RemoteCatalogResult, String> {
    Ok(model_catalog::fetch_remote_catalog(use_system_proxy).await)
}

#[tauri::command]
pub async fn download_model(
    app: AppHandle,
    filename: String,
    download_url: String,
    fallback_url: String,
    use_system_proxy: bool,
) -> Result<String, String> {
    model_catalog::download_model_file(
        &app,
        filename,
        download_url,
        fallback_url,
        use_system_proxy,
    )
    .await
}

#[tauri::command]
pub async fn import_manual_model(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    label: String,
    original_filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    let clean_slug = slug.trim().to_lowercase();
    let clean_label = if label.trim().is_empty() {
        clean_slug.clone()
    } else {
        label.trim().to_string()
    };

    let app_clone = app.clone();
    let target_name = tokio::task::spawn_blocking(move || {
        model_catalog::save_manual_model(&clean_slug, &original_filename, &bytes, Some(&app_clone))
    })
    .await
    .map_err(|err| err.to_string())??;

    let mut guard = state.config.lock().map_err(|err| err.to_string())?;
    guard
        .custom_models
        .retain(|item| item.filename.to_lowercase() != target_name.to_lowercase());
    guard.custom_models.push(CustomModelMeta {
        slug: slug.trim().to_lowercase(),
        label: clean_label,
        filename: target_name.clone(),
    });
    let saved = config::save_config(&guard).map_err(|err| err.to_string())?;
    *guard = saved;

    Ok(target_name)
}

#[tauri::command]
pub async fn get_storage_stats() -> Result<StorageStats, String> {
    let dir = config::models_dir();
    tokio::task::spawn_blocking(move || calculate_storage_stats(&dir))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let guard = state.config.lock().map_err(|err| err.to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
pub fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    let saved = config::save_config(&config).map_err(|err| err.to_string())?;
    let mut guard = state.config.lock().map_err(|err| err.to_string())?;
    *guard = saved.clone();
    Ok(saved)
}

#[tauri::command]
pub fn get_models_dir() -> String {
    config::models_dir().to_string_lossy().to_string()
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub fn minimize_window(app: AppHandle) -> Result<(), String> {
    minimize_main_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn close_to_tray(app: AppHandle) -> Result<(), String> {
    destroy_main_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let updater_pubkey = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if updater_pubkey.is_empty() {
        return Ok(UpdateCheckResult {
            configured: false,
            available: false,
            current_version,
            version: None,
            notes: None,
            message: "سرور آپدیت هنوز پیکربندی نشده است.".to_string(),
        });
    }

    let updater = app.updater().map_err(|err| err.to_string())?;
    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateCheckResult {
            configured: true,
            available: true,
            current_version,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            message: format!("نسخه جدید {} در دسترس است.", update.version),
        }),
        Ok(None) => Ok(UpdateCheckResult {
            configured: true,
            available: false,
            current_version,
            version: None,
            notes: None,
            message: "شما از آخرین نسخه Nava استفاده می‌کنید.".to_string(),
        }),
        Err(err) => Err(format!("خطا در بررسی آپدیت: {err}")),
    }
}
