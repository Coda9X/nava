use crate::asr_engine::{
    resolve_model_for_language, transcribe_file_samples, verify_asr_file, verify_vad_file,
    TranscriptionResult,
};
use crate::audio_decoder::{decode_audio_to_16k_mono_with_stage, read_wav_16k_mono_direct};
use crate::config::{self, AppConfig, CustomModelMeta};
use crate::crash_handler::{self, CrashReportInfo};
use crate::floating_window::{self, FLOATING_CONFIG_UPDATED_EVENT, FLOATING_WINDOW_LABEL};
use crate::loopback::{self, LoopbackCapabilities, WindowTargetInfo};
use crate::mic::{self, DictationStateSnapshot, MicDeviceInfo};
use crate::model_catalog::{self, RemoteCatalogResult};
use crate::models::{scan_models_in_dir_with_custom, ModelInfo, ModelKind, ModelStatus};
use crate::stats::{self, AppStats, StatsSummary};
use crate::storage::{
    calculate_storage_stats, clear_recordings_in_dir, delete_recordings_in_dir,
    list_recordings_in_dir, RecordingInfo, StorageStats,
};
use crate::system_stats::{read_current_stats, SystemStats};
use crate::typer::{self, CueKind, TargetLockInfo};
use crate::window_manager::{
    hide_and_suspend_main_window, minimize_main_window, toggle_maximize_main_window,
};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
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

pub const MODELS_UPDATED_EVENT: &str = "models-updated";

struct ScanInFlightGuard<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for ScanInFlightGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
pub async fn scan_models(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<ModelInfo>, String> {
    // Prevent overlapping SHA-256 scans if user clicks "بررسی مجدد" repeatedly.
    if state
        .scan_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        if let Ok(cached) = state.cached_models.lock() {
            if !cached.is_empty() {
                return Ok(cached.clone());
            }
        }
        return Ok(Vec::new());
    }
    let _guard = ScanInFlightGuard(&state.scan_in_flight);

    let dir = config::models_dir();
    let custom_models = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .custom_models
        .clone();
    let result = tokio::task::spawn_blocking(move || scan_models_in_dir_with_custom(&dir, &custom_models))
        .await
        .map_err(|err| err.to_string())?;
    if let Ok(mut cached) = state.cached_models.lock() {
        *cached = result.clone();
    }
    let _ = app.emit(MODELS_UPDATED_EVENT, ());
    Ok(result)
}

#[tauri::command]
pub async fn list_installed_asr_models(state: State<'_, AppState>) -> Result<Vec<ModelInfo>, String> {
    // Serve from cached_models in memory to avoid repeating SHA-256 disk reads (~1 GB I/O).
    if let Ok(cached) = state.cached_models.lock() {
        if !cached.is_empty() {
            return Ok(cached
                .iter()
                .filter(|m| m.installed && m.kind == ModelKind::Language && m.status == ModelStatus::Ok)
                .cloned()
                .collect());
        }
    }
    let dir = config::models_dir();
    let custom_models = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .custom_models
        .clone();
    let all = tokio::task::spawn_blocking(move || scan_models_in_dir_with_custom(&dir, &custom_models))
        .await
        .map_err(|err| err.to_string())?;
    if let Ok(mut cached) = state.cached_models.lock() {
        *cached = all.clone();
    }
    Ok(all
        .into_iter()
        .filter(|m| m.installed && m.kind == ModelKind::Language && m.status == ModelStatus::Ok)
        .collect())
}

pub const PLAYGROUND_TRANSCRIBE_STAGE_EVENT: &str = "playground-transcribe-stage";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeStagePayload {
    pub stage: String,
    pub message: String,
    pub percent: Option<u32>,
}

fn emit_transcribe_stage(app: &AppHandle, stage: &str, message: &str, percent: Option<u32>) {
    let _ = app.emit(
        PLAYGROUND_TRANSCRIBE_STAGE_EVENT,
        TranscribeStagePayload {
            stage: stage.to_string(),
            message: message.to_string(),
            percent,
        },
    );
}

#[tauri::command]
pub async fn transcribe_audio_file(
    app: AppHandle,
    file_path: String,
    language: String,
    bypass_conversion: Option<bool>,
) -> Result<TranscriptionResult, String> {
    let bypass = bypass_conversion.unwrap_or(false);
    let dir = config::models_dir();
    let asr_path = resolve_model_for_language(&dir, &language).map_err(|_| {
        let msg = format!(
            "مدل زبان «{language}» نصب نیست. ابتدا از تب مدل‌ها فایل .tzf مربوط به این زبان را دانلود کنید."
        );
        emit_transcribe_stage(&app, "error", &msg, None);
        msg
    })?;
    if let Err(err) = verify_asr_file(&asr_path) {
        emit_transcribe_stage(&app, "error", &err, None);
        return Err(err);
    }
    let vad_path = dir.join("silero_vad.onnx");
    if let Err(err) = verify_vad_file(&vad_path) {
        emit_transcribe_stage(&app, "error", &err, None);
        return Err(err);
    }
    let audio_path = std::path::PathBuf::from(file_path);
    let app_for_task = app.clone();

    let blocking_task = tokio::task::spawn_blocking(move || {
        let samples = if bypass {
            emit_transcribe_stage(
                &app_for_task,
                "decoding",
                "در حال خواندن مستقیم فایل WAV (16kHz مونو)...",
                None,
            );
            read_wav_16k_mono_direct(&audio_path)?
        } else {
            decode_audio_to_16k_mono_with_stage(&audio_path, |stage| {
                let msg = if stage == "resampling" {
                    "در حال تبدیل نرخ نمونه‌برداری به 16kHz مونو..."
                } else {
                    "در حال خواندن و دیکود فایل صوتی..."
                };
                emit_transcribe_stage(&app_for_task, stage, msg, None);
            })
            .map_err(|err| {
                format!("خطا در دیکود فایل صوتی (فرمت نامعتبر یا فایل آسیب‌دیده): {err}")
            })?
        };

        emit_transcribe_stage(
            &app_for_task,
            "loading_model",
            "در حال بارگذاری مدل زبان و Silero VAD...",
            None,
        );
        let state = app_for_task.state::<AppState>();
        let cpu_threads = state
            .config
            .lock()
            .map(|c| c.cpu_threads as usize)
            .unwrap_or(2);
        let models = {
            let mut engine = state.asr_engine.lock().map_err(|err| err.to_string())?;
            engine.load_models_arc_with_threads(&asr_path, &vad_path, cpu_threads)?
        };

        emit_transcribe_stage(
            &app_for_task,
            "transcribing",
            "در حال تبدیل گفتار به متن...",
            Some(0),
        );
        let app_for_progress = app_for_task.clone();
        let result = transcribe_file_samples(models, &language, &samples, move |pct| {
            emit_transcribe_stage(
                &app_for_progress,
                "transcribing",
                "در حال تبدیل گفتار به متن...",
                Some(pct),
            );
        });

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
        emit_transcribe_stage(&app_for_task, "done", "تبدیل با موفقیت انجام شد.", Some(100));
        Ok::<TranscriptionResult, String>(result)
    });

    match tokio::time::timeout(std::time::Duration::from_secs(120), blocking_task).await {
        Ok(Ok(Ok(res))) => Ok(res),
        Ok(Ok(Err(err))) => {
            emit_transcribe_stage(&app, "error", &err, None);
            Err(err)
        }
        Ok(Err(join_err)) => {
            let msg = format!("خطای غیرمنتظره در پردازش فایل صوتی: {join_err}");
            emit_transcribe_stage(&app, "error", &msg, None);
            Err(msg)
        }
        Err(_) => {
            let msg = "زمان پردازش فایل صوتی به پایان رسید (تایم‌اوت ۱۲۰ ثانیه). لطفاً فایل کوتاه‌تری امتحان کنید.".to_string();
            emit_transcribe_stage(&app, "error", &msg, None);
            Err(msg)
        }
    }
}

#[tauri::command]
pub async fn download_silero_vad(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let use_system_proxy = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .use_system_proxy;
    let filename = "silero_vad.onnx.gz".to_string();
    let download_url =
        "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz"
            .to_string();
    let fallback_url =
        "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/silero_vad.onnx.gz"
            .to_string();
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

struct FloatingBusyGuard<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for FloatingBusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

async fn run_floating_on_main<F>(app: AppHandle, task: F) -> Result<(), String>
where
    F: FnOnce(AppHandle) -> Result<(), String> + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let dispatch_res = app_clone.run_on_main_thread(move || {
            let res = task(app);
            let _ = tx.send(res);
        });
        if let Err(err) = dispatch_res {
            eprintln!("floating main thread dispatch error: {err}");
        }
    });
    rx.await.map_err(|err| err.to_string())?
}

#[tauri::command]
pub async fn show_floating_bar(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state
        .floating_busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }
    let _guard = FloatingBusyGuard(&state.floating_busy);
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    run_floating_on_main(app, move |handle| {
        floating_window::create_floating_window(&handle, &cfg).map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub fn floating_bar_ready(app: AppHandle) -> Result<(), String> {
    floating_window::reveal_floating_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn hide_floating_bar(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state
        .floating_busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }
    let _guard = FloatingBusyGuard(&state.floating_busy);
    let was_recording = {
        let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
        if mic_guard.is_recording() {
            mic_guard.stop();
            true
        } else {
            false
        }
    };
    if !was_recording {
        if let Ok(mut engine) = state.asr_engine.lock() {
            engine.clear_cache();
        }
    }
    {
        let mut guard = state.config.lock().map_err(|err| err.to_string())?;
        guard.floating_bar.enabled = false;
        let saved = config::save_config(&guard).map_err(|err| err.to_string())?;
        *guard = saved;
    }
    let _ = run_floating_on_main(app, |handle| {
        floating_window::destroy_floating_window(&handle).map_err(|err| err.to_string())
    })
    .await;
    Ok(())
}

#[tauri::command]
pub async fn apply_floating_config(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if state
        .floating_busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }
    let _guard = FloatingBusyGuard(&state.floating_busy);
    let full_cfg = state.config.lock().map_err(|err| err.to_string())?.clone();
    let cfg = full_cfg.floating_bar.clone();
    let exists = app.get_webview_window(FLOATING_WINDOW_LABEL).is_some();

    if cfg.enabled {
        if exists {
            let _ = app.emit_to(
                FLOATING_WINDOW_LABEL,
                FLOATING_CONFIG_UPDATED_EVENT,
                &full_cfg,
            );
            run_floating_on_main(app, move |handle| {
                floating_window::update_floating_geometry(&handle, &cfg)
                    .map_err(|err| err.to_string())
            })
            .await?;
        } else {
            run_floating_on_main(app, move |handle| {
                floating_window::create_floating_window(&handle, &cfg)
                    .map_err(|err| err.to_string())
            })
            .await?;
        }
    } else if exists {
        run_floating_on_main(app, |handle| {
            floating_window::destroy_floating_window(&handle).map_err(|err| err.to_string())
        })
        .await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn snap_floating_to_edge(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    if cfg.mode != "dock" {
        return Ok(None);
    }
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<(i32, i32, String)>>();
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app_clone.run_on_main_thread(move || {
            let res = floating_window::snap_window_to_edge(&app, &cfg);
            let _ = tx.send(res);
        });
    });
    if let Ok(Some((sx, sy, edge))) = rx.await {
        let mut guard = state.config.lock().map_err(|err| err.to_string())?;
        guard.floating_bar.x = Some(sx);
        guard.floating_bar.y = Some(sy);
        let saved = config::save_config(&guard).map_err(|err| err.to_string())?;
        *guard = saved;
        return Ok(Some(edge));
    }
    Ok(None)
}

#[tauri::command]
pub async fn set_floating_dock_collapsed(
    app: AppHandle,
    state: State<'_, AppState>,
    collapsed: bool,
    edge: Option<String>,
) -> Result<Option<String>, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    if cfg.mode != "dock" {
        return Ok(None);
    }
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app_clone.run_on_main_thread(move || {
            let res =
                floating_window::set_dock_collapsed_bounds(&app, &cfg, collapsed, edge.as_deref());
            let _ = tx.send(res);
        });
    });
    Ok(rx.await.unwrap_or(None))
}

#[tauri::command]
pub async fn set_floating_menu_expanded(
    app: AppHandle,
    state: State<'_, AppState>,
    expanded: bool,
    extra_height: Option<u32>,
) -> Result<Option<String>, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .floating_bar
        .clone();
    let extra = extra_height.unwrap_or(210);
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app_clone.run_on_main_thread(move || {
            let res = floating_window::set_menu_expanded_bounds(&app, &cfg, expanded, extra);
            let _ = tx.send(res);
        });
    });
    Ok(rx.await.unwrap_or(None))
}

#[tauri::command]
pub fn set_floating_interactive_regions(
    app: AppHandle,
    rects: Vec<floating_window::RegionRect>,
) -> Result<(), String> {
    floating_window::set_interactive_regions(&app, &rects);
    Ok(())
}

#[tauri::command]
pub fn get_floating_direction(app: AppHandle) -> Result<String, String> {
    Ok(floating_window::get_floating_direction(&app))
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
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let prev_threads = state
        .config
        .lock()
        .map(|c| c.cpu_threads)
        .unwrap_or(config.cpu_threads);
    let saved = config::save_config(&config).map_err(|err| err.to_string())?;
    let mut guard = state.config.lock().map_err(|err| err.to_string())?;
    *guard = saved.clone();
    drop(guard);

    // Clear cached model when CPU threads change and mic is idle so the new thread count applies immediately.
    if saved.cpu_threads != prev_threads {
        let is_recording = state.mic.lock().map(|m| m.is_recording()).unwrap_or(false);
        if !is_recording {
            if let Ok(mut engine) = state.asr_engine.lock() {
                engine.clear_cache();
            }
        }
    }

    crate::reregister_shortcuts(&app, &saved.floating_bar);

    if let Some(main_win) = app.get_webview_window(crate::window_manager::MAIN_WINDOW_LABEL) {
        crate::apply_hardening(&main_win);
    }
    if let Some(float_win) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        crate::apply_hardening(&float_win);
        let _ = app.emit_to(FLOATING_WINDOW_LABEL, FLOATING_CONFIG_UPDATED_EVENT, &saved);
    }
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
pub fn toggle_maximize_window(app: AppHandle) -> Result<bool, String> {
    toggle_maximize_main_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn close_to_tray(app: AppHandle) -> Result<(), String> {
    hide_and_suspend_main_window(&app).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn save_session_audio_as(source_path: String, dest_path: String) -> Result<(), String> {
    let src = std::path::PathBuf::from(source_path);
    let dst = std::path::PathBuf::from(dest_path);
    if !src.is_file() {
        return Err("فایل صوتی جلسه یافت نشد.".to_string());
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    std::fs::copy(&src, &dst)
        .map(|_| ())
        .map_err(|err| format!("خطا در ذخیره فایل صوتی: {err}"))
}

#[tauri::command]
pub async fn export_diagnostic_report(state: State<'_, AppState>) -> Result<CrashReportInfo, String> {
    let dir = config::models_dir();
    let custom_models = state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .custom_models
        .clone();
    tokio::task::spawn_blocking(move || {
        let models = scan_models_in_dir_with_custom(&dir, &custom_models);
        crash_handler::generate_manual_diagnostic_report(&models, &dir)
    })
    .await
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn get_loopback_capabilities() -> LoopbackCapabilities {
    loopback::capabilities()
}

#[tauri::command]
pub fn list_capturable_windows() -> Vec<WindowTargetInfo> {
    loopback::list_capturable_windows()
}

#[tauri::command]
pub async fn list_recordings() -> Result<Vec<RecordingInfo>, String> {
    let dir = config::recordings_dir();
    tokio::task::spawn_blocking(move || list_recordings_in_dir(&dir))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn clear_recordings() -> Result<u64, String> {
    let dir = config::recordings_dir();
    tokio::task::spawn_blocking(move || clear_recordings_in_dir(&dir))
        .await
        .map_err(|err| err.to_string())?
}

#[tauri::command]
pub async fn delete_recordings(paths: Vec<String>) -> Result<u64, String> {
    let dir = config::recordings_dir();
    tokio::task::spawn_blocking(move || delete_recordings_in_dir(&dir, &paths))
        .await
        .map_err(|err| err.to_string())?
}

#[tauri::command]
pub fn set_mic_gain(state: State<'_, AppState>, gain: f32) -> Result<f32, String> {
    let clamped = if gain.is_finite() {
        (gain.clamp(0.5, 3.0) * 100.0).round() / 100.0
    } else {
        1.0
    };
    if let Ok(mic_guard) = state.mic.lock() {
        mic_guard.set_gain(clamped);
    }
    let mut cfg = state.config.lock().map_err(|err| err.to_string())?;
    cfg.mic_gain = clamped;
    let saved = config::save_config(&cfg).map_err(|err| err.to_string())?;
    *cfg = saved;
    Ok(clamped)
}

#[tauri::command]
pub fn set_mic_dsp_settings(
    state: State<'_, AppState>,
    boost_enabled: bool,
    hpf_enabled: bool,
    noise_gate: f32,
    compressor_enabled: bool,
) -> Result<(), String> {
    let safe_gate = if noise_gate.is_finite() {
        (noise_gate.clamp(0.0, 0.15) * 1000.0).round() / 1000.0
    } else {
        0.0
    };
    let mut cfg = state.config.lock().map_err(|err| err.to_string())?;
    cfg.mic_boost_enabled = boost_enabled;
    cfg.mic_hpf_enabled = hpf_enabled;
    cfg.mic_noise_gate = safe_gate;
    cfg.mic_compressor_enabled = compressor_enabled;
    let saved = config::save_config(&cfg).map_err(|err| err.to_string())?;
    let gain = saved.mic_gain;
    *cfg = saved;
    drop(cfg);

    if let Ok(mic_guard) = state.mic.lock() {
        mic_guard.set_dsp_params(crate::audio_dsp::MicDspParams {
            gain,
            boost_enabled,
            hpf_enabled,
            noise_gate: safe_gate,
            compressor_enabled,
        });
    }
    Ok(())
}

#[tauri::command]
pub fn set_mic_monitor(state: State<'_, AppState>, enabled: bool) -> Result<bool, String> {
    if let Ok(mut mic_guard) = state.mic.lock() {
        mic_guard.set_monitor(enabled);
    }
    let mut cfg = state.config.lock().map_err(|err| err.to_string())?;
    cfg.mic_monitor_enabled = enabled;
    let saved = config::save_config(&cfg).map_err(|err| err.to_string())?;
    *cfg = saved;
    Ok(enabled)
}

#[tauri::command]
pub fn switch_capture_source(
    app: AppHandle,
    state: State<'_, AppState>,
    capture_source: String,
    device_name: Option<String>,
    window_pid: Option<u32>,
    window_title: Option<String>,
) -> Result<DictationStateSnapshot, String> {
    let normalized_source = match capture_source.as_str() {
        "desktop" | "window" => capture_source,
        _ => "mic".to_string(),
    };
    let (sound_enabled, fallback_lang) = {
        let mut cfg = state.config.lock().map_err(|err| err.to_string())?;
        cfg.capture_source = normalized_source.clone();
        cfg.capture_window_pid = window_pid;
        cfg.capture_window_title = window_title;
        let saved = config::save_config(&cfg).map_err(|err| err.to_string())?;
        let sound = saved.floating_bar.sound_enabled;
        let lang = saved.selected_language.clone();
        *cfg = saved.clone();
        let _ = app.emit_to(FLOATING_WINDOW_LABEL, FLOATING_CONFIG_UPDATED_EVENT, &saved);
        (sound, lang)
    };

    let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
    let was_recording = mic_guard.is_recording();
    let prev_type_output = mic_guard.is_type_output();
    let prev_snap = mic_guard.snapshot();
    mic_guard.set_device_name(device_name.clone());

    if was_recording {
        mic_guard.stop();
        drop(mic_guard);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let mut mic_guard = state.mic.lock().map_err(|err| err.to_string())?;
        let lang = if !prev_snap.language.trim().is_empty() {
            prev_snap.language
        } else if !fallback_lang.trim().is_empty() {
            fallback_lang
        } else {
            "fa".to_string()
        };
        return mic::start_dictation_loop(
            app,
            &mut mic_guard,
            device_name,
            lang,
            sound_enabled,
            prev_type_output,
        );
    }

    Ok(mic_guard.snapshot())
}

#[tauri::command]
pub fn get_logical_cpu_count() -> u32 {
    config::logical_cpu_count()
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
    match tokio::time::timeout(std::time::Duration::from_secs(10), updater.check()).await {
        Ok(Ok(Some(update))) => Ok(UpdateCheckResult {
            configured: true,
            available: true,
            current_version,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            message: format!("نسخه جدید {} در دسترس است.", update.version),
        }),
        Ok(Ok(None)) => Ok(UpdateCheckResult {
            configured: true,
            available: false,
            current_version,
            version: None,
            notes: None,
            message: "شما از آخرین نسخه Nava استفاده می‌کنید.".to_string(),
        }),
        Ok(Err(err)) => Err(format!("خطا در بررسی آپدیت: {err}")),
        Err(_) => Err("زمان بررسی آپدیت به پایان رسید (تایم‌اوت ۱۰ ثانیه).".to_string()),
    }
}
