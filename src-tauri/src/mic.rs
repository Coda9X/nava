use crate::asr_engine::resolve_model_for_language;
use crate::audio_decoder::{resample_to_16k, TARGET_SAMPLE_RATE};
use crate::config;
use crate::stats;
use crate::typer::{self, CueKind, InsertOutcome};
use crate::AppState;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const AUDIO_LEVEL_EVENT: &str = "floating-audio-level";
pub const DICTATION_STATE_EVENT: &str = "dictation-state";
pub const DICTATION_ALERT_EVENT: &str = "dictation-alert";
pub const PLAYGROUND_TRANSCRIPT_EVENT: &str = "playground-transcript";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationStateSnapshot {
    pub recording: bool,
    pub muted: bool,
    pub language: String,
    pub device_name: Option<String>,
}

#[derive(Default)]
pub struct MicController {
    recording: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    stop_flag: Option<Arc<AtomicBool>>,
    language: String,
    device_name: Option<String>,
}

impl MicController {
    pub fn snapshot(&self) -> DictationStateSnapshot {
        DictationStateSnapshot {
            recording: self.recording.load(Ordering::SeqCst),
            muted: self.muted.load(Ordering::SeqCst),
            language: self.language.clone(),
            device_name: self.device_name.clone(),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst)
    }

    pub fn toggle_mute(&self) -> bool {
        let current = self.muted.load(Ordering::SeqCst);
        let next = !current;
        self.muted.store(next, Ordering::SeqCst);
        next
    }

    pub fn stop(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.recording.store(false, Ordering::SeqCst);
    }
}

pub fn list_input_devices() -> Result<Vec<MicDeviceInfo>, String> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());
    let devices = host
        .input_devices()
        .map_err(|err| format!("Failed to enumerate audio input devices: {err}"))?;

    let mut list = Vec::new();
    for device in devices {
        if let Ok(name) = device.name() {
            let is_default = default_name
                .as_deref()
                .map(|def| def == name)
                .unwrap_or(false);
            list.push(MicDeviceInfo { name, is_default });
        }
    }
    Ok(list)
}

fn find_input_device(device_name: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if let Some(target_name) = device_name {
        if !target_name.trim().is_empty() {
            let devices = host
                .input_devices()
                .map_err(|err| format!("Failed to enumerate microphones: {err}"))?;
            for device in devices {
                if let Ok(name) = device.name() {
                    if name == target_name {
                        return Ok(device);
                    }
                }
            }
        }
    }
    host.default_input_device()
        .ok_or_else(|| "No microphone input device found.".to_string())
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt().min(1.0)
}

fn push_mono_chunk(
    tx: &mpsc::Sender<Vec<f32>>,
    interleaved: &[f32],
    channels: usize,
    muted: bool,
) {
    if channels == 0 || interleaved.is_empty() {
        return;
    }
    let mut mono = Vec::with_capacity(interleaved.len() / channels);
    if muted {
        mono.resize(interleaved.len() / channels, 0.0);
    } else {
        let inv = 1.0f32 / channels as f32;
        for frame in interleaved.chunks_exact(channels) {
            let sum: f32 = frame.iter().copied().sum();
            mono.push(sum * inv);
        }
    }
    let _ = tx.send(mono);
}

pub fn start_dictation_loop(
    app: AppHandle,
    controller: &mut MicController,
    device_name: Option<String>,
    language: String,
    sound_enabled: bool,
    type_output: bool,
) -> Result<DictationStateSnapshot, String> {
    if controller.is_recording() {
        return Ok(controller.snapshot());
    }

    let models_dir = config::models_dir();
    let asr_path = resolve_model_for_language(&models_dir, &language)?;
    let vad_path = models_dir.join("silero_vad.onnx");
    let device = find_input_device(device_name.as_deref())?;
    let default_cfg = device
        .default_input_config()
        .map_err(|err| format!("Failed to read microphone config: {err}"))?;

    let sample_rate = default_cfg.sample_rate().0;
    let channels = default_cfg.channels() as usize;
    let sample_format = default_cfg.sample_format();
    let stream_config: cpal::StreamConfig = default_cfg.into();

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();
    let recording_flag = controller.recording.clone();
    let muted_flag = controller.muted.clone();
    let muted_cb = controller.muted.clone();

    recording_flag.store(true, Ordering::SeqCst);
    controller.stop_flag = Some(stop_flag);
    controller.language = language.clone();
    controller.device_name = device_name.clone();

    typer::play_cue(CueKind::Start, sound_enabled);
    let snapshot = controller.snapshot();
    let _ = app.emit(DICTATION_STATE_EVENT, &snapshot);

    thread::spawn(move || {
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let stream_result = match sample_format {
            SampleFormat::F32 => {
                let tx_cb = tx.clone();
                let muted = muted_cb.clone();
                device.build_input_stream(
                    &stream_config,
                    move |data: &[f32], _| {
                        push_mono_chunk(&tx_cb, data, channels, muted.load(Ordering::Relaxed));
                    },
                    |_| {},
                    None,
                )
            }
            SampleFormat::I16 => {
                let tx_cb = tx.clone();
                let muted = muted_cb.clone();
                device.build_input_stream(
                    &stream_config,
                    move |data: &[i16], _| {
                        let converted: Vec<f32> =
                            data.iter().map(|s| *s as f32 / 32768.0).collect();
                        push_mono_chunk(&tx_cb, &converted, channels, muted.load(Ordering::Relaxed));
                    },
                    |_| {},
                    None,
                )
            }
            SampleFormat::U16 => {
                let tx_cb = tx.clone();
                let muted = muted_cb.clone();
                device.build_input_stream(
                    &stream_config,
                    move |data: &[u16], _| {
                        let converted: Vec<f32> = data
                            .iter()
                            .map(|s| (*s as f32 - 32768.0) / 32768.0)
                            .collect();
                        push_mono_chunk(&tx_cb, &converted, channels, muted.load(Ordering::Relaxed));
                    },
                    |_| {},
                    None,
                )
            }
            _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
        };

        let stream = match stream_result {
            Ok(s) => s,
            Err(err) => {
                recording_flag.store(false, Ordering::SeqCst);
                let _ = app.emit(DICTATION_ALERT_EVENT, format!("Microphone error: {err}"));
                return;
            }
        };

        if let Err(err) = stream.play() {
            recording_flag.store(false, Ordering::SeqCst);
            let _ = app.emit(DICTATION_ALERT_EVENT, format!("Microphone error: {err}"));
            return;
        }

        let started_at = Instant::now();
        let mut last_level_emit = Instant::now();
        let mut raw_accumulator: Vec<f32> = Vec::new();
        let mut total_words = 0u64;
        let mut last_target = String::new();
        let process_batch_size = (sample_rate as usize / 2).max(4000);

        while !stop_clone.load(Ordering::SeqCst) {
            match rx.recv_timeout(Duration::from_millis(80)) {
                Ok(chunk) => {
                    let level = if muted_flag.load(Ordering::Relaxed) {
                        0.0
                    } else {
                        compute_rms(&chunk)
                    };
                    if last_level_emit.elapsed() >= Duration::from_millis(80) {
                        let _ = app.emit(AUDIO_LEVEL_EVENT, level);
                        last_level_emit = Instant::now();
                    }
                    raw_accumulator.extend_from_slice(&chunk);
                    if raw_accumulator.len() >= process_batch_size {
                        let batch = std::mem::take(&mut raw_accumulator);
                        if let Ok(samples_16k) = resample_to_16k(batch, sample_rate) {
                            let state = app.state::<AppState>();
                            let transcript = {
                                if let Ok(mut engine) = state.asr_engine.lock() {
                                    engine
                                        .transcribe_samples(
                                            &asr_path,
                                            &vad_path,
                                            &language,
                                            &samples_16k,
                                        )
                                        .ok()
                                } else {
                                    None
                                }
                            };
                            if let Some(res) = transcript {
                                if !res.text.trim().is_empty() {
                                    let _ = app.emit(PLAYGROUND_TRANSCRIPT_EVENT, &res);
                                    if type_output {
                                        let locked = state
                                            .typer
                                            .lock()
                                            .ok()
                                            .and_then(|t| t.locked());
                                        match typer::insert_unicode_text(&res.text, locked) {
                                            Ok(InsertOutcome::Inserted { target_title }) => {
                                                total_words = total_words
                                                    .saturating_add(res.words.len() as u64);
                                                if !target_title.is_empty() {
                                                    last_target = target_title;
                                                }
                                            }
                                            Ok(InsertOutcome::LockedWindowClosed) => {
                                                if let Ok(mut t) = state.typer.lock() {
                                                    t.unlock();
                                                }
                                                let _ = app.emit(
                                                    DICTATION_ALERT_EVENT,
                                                    "پنجره قفل‌شده بسته شده است؛ قفل لغو شد.",
                                                );
                                            }
                                            Err(err) => {
                                                let _ = app.emit(DICTATION_ALERT_EVENT, err);
                                            }
                                        }
                                    } else {
                                        total_words =
                                            total_words.saturating_add(res.words.len() as u64);
                                        if last_target.is_empty() {
                                            last_target = "Nava Playground".to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        drop(stream);
        let duration_ms = started_at.elapsed().as_millis() as u64;
        let _ = app.emit(AUDIO_LEVEL_EVENT, 0.0f32);
        recording_flag.store(false, Ordering::SeqCst);

        if total_words > 0 || duration_ms >= 1000 {
            let state = app.state::<AppState>();
            if let Ok(mut stats_guard) = state.stats.lock() {
                let target_opt = if last_target.is_empty() {
                    None
                } else {
                    Some(last_target.as_str())
                };
                stats::record_session_in_stats(
                    &mut stats_guard,
                    total_words,
                    duration_ms,
                    &language,
                    target_opt,
                );
                let _ = stats::save_stats(&stats_guard);
            };
        }

        let _ = TARGET_SAMPLE_RATE;
        let _ = app.emit(
            DICTATION_STATE_EVENT,
            DictationStateSnapshot {
                recording: false,
                muted: muted_flag.load(Ordering::SeqCst),
                language,
                device_name,
            },
        );
    });

    Ok(snapshot)
}
