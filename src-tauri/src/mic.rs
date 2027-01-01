use crate::asr_engine::{
    join_words, resolve_model_for_language, verify_asr_file, verify_vad_file, TranscriptionResult,
    WordTimestamp,
};
use crate::audio_decoder::{StreamingResampler, TARGET_SAMPLE_RATE};
use crate::audio_dsp::{MicDspChain, MicDspParams};
use crate::config;
use crate::loopback;
use crate::recordings::WavRecorder;
use crate::stats;
use crate::typer::{self, CueKind, InsertOutcome};
use crate::AppState;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const AUDIO_LEVEL_EVENT: &str = "floating-audio-level";
pub const DICTATION_STATE_EVENT: &str = "dictation-state";
pub const DICTATION_ALERT_EVENT: &str = "dictation-alert";
pub const PLAYGROUND_PARTIAL_EVENT: &str = "playground-partial";
pub const PLAYGROUND_TRANSCRIPT_EVENT: &str = "playground-transcript";
pub const PLAYGROUND_SESSION_AUDIO_EVENT: &str = "playground-session-audio";
pub const FLOATING_COMMIT_FLASH_EVENT: &str = "floating-commit-flash";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAudioPayload {
    pub path: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartialTranscriptPayload {
    pub text: String,
    pub open: String,
    pub tail: String,
}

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

enum MicMsg {
    Audio(Vec<f32>),
    Stop,
}

pub struct MicController {
    recording: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    gain_bits: Arc<AtomicU32>,
    boost_enabled: Arc<AtomicBool>,
    hpf_enabled: Arc<AtomicBool>,
    noise_gate_bits: Arc<AtomicU32>,
    compressor_enabled: Arc<AtomicBool>,
    monitor_enabled: Arc<AtomicBool>,
    standalone_monitor_stop: Option<Arc<AtomicBool>>,
    stop_flag: Option<Arc<AtomicBool>>,
    stop_tx: Option<mpsc::Sender<MicMsg>>,
    language: String,
    device_name: Option<String>,
    type_output: bool,
}

impl Default for MicController {
    fn default() -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            muted: Arc::new(AtomicBool::new(false)),
            gain_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            boost_enabled: Arc::new(AtomicBool::new(false)),
            hpf_enabled: Arc::new(AtomicBool::new(true)),
            noise_gate_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            compressor_enabled: Arc::new(AtomicBool::new(true)),
            monitor_enabled: Arc::new(AtomicBool::new(false)),
            standalone_monitor_stop: None,
            stop_flag: None,
            stop_tx: None,
            language: String::new(),
            device_name: None,
            type_output: false,
        }
    }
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

    pub fn set_gain(&self, gain: f32) {
        let clamped = if gain.is_finite() {
            gain.clamp(0.5, 3.0)
        } else {
            1.0
        };
        self.gain_bits.store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn set_dsp_params(&self, params: MicDspParams) {
        self.set_gain(params.gain);
        self.boost_enabled
            .store(params.boost_enabled, Ordering::Relaxed);
        self.hpf_enabled.store(params.hpf_enabled, Ordering::Relaxed);
        let safe_gate = if params.noise_gate.is_finite() {
            params.noise_gate.clamp(0.0, 0.15)
        } else {
            0.0
        };
        self.noise_gate_bits
            .store(safe_gate.to_bits(), Ordering::Relaxed);
        self.compressor_enabled
            .store(params.compressor_enabled, Ordering::Relaxed);
    }

    pub fn is_type_output(&self) -> bool {
        self.type_output
    }

    pub fn set_device_name(&mut self, device_name: Option<String>) {
        self.device_name = device_name;
    }

    pub fn set_monitor(&mut self, enabled: bool) {
        self.monitor_enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.stop_standalone_monitor();
        } else if !self.is_recording() && self.standalone_monitor_stop.is_none() {
            self.start_standalone_monitor();
        }
    }

    pub fn stop_standalone_monitor(&mut self) {
        if let Some(flag) = self.standalone_monitor_stop.take() {
            flag.store(true, Ordering::SeqCst);
        }
    }

    fn start_standalone_monitor(&mut self) {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = stop_flag.clone();
        let monitor_flag = self.monitor_enabled.clone();
        let gain_bits = self.gain_bits.clone();
        let device_name = self.device_name.clone();
        self.standalone_monitor_stop = Some(stop_flag);

        thread::spawn(move || {
            let Ok(in_dev) = find_input_device(device_name.as_deref()) else {
                return;
            };
            let Ok(in_cfg) = in_dev.default_input_config() else {
                return;
            };
            let in_rate = in_cfg.sample_rate().0;
            let in_ch = in_cfg.channels() as usize;
            let in_fmt = in_cfg.sample_format();
            let in_stream_cfg: cpal::StreamConfig = in_cfg.into();

            let Some((monitor_tx, _out_stream)) =
                build_monitor_output_stream(monitor_flag.clone(), in_rate)
            else {
                return;
            };

            let in_stream = match in_fmt {
                SampleFormat::F32 => {
                    let mtx = monitor_tx.clone();
                    let gb = gain_bits.clone();
                    in_dev.build_input_stream(
                        &in_stream_cfg,
                        move |data: &[f32], _| {
                            let inv = 1.0f32 / in_ch.max(1) as f32;
                            let gain = f32::from_bits(gb.load(Ordering::Relaxed));
                            let mut mono = Vec::with_capacity(data.len() / in_ch.max(1));
                            for frame in data.chunks_exact(in_ch.max(1)) {
                                let sum: f32 = frame.iter().copied().sum();
                                mono.push((sum * inv * gain).clamp(-1.0, 1.0));
                            }
                            let _ = mtx.send(mono);
                        },
                        |_| {},
                        None,
                    )
                }
                SampleFormat::I16 => {
                    let mtx = monitor_tx.clone();
                    let gb = gain_bits.clone();
                    in_dev.build_input_stream(
                        &in_stream_cfg,
                        move |data: &[i16], _| {
                            let inv = 1.0f32 / (in_ch.max(1) as f32 * 32768.0);
                            let gain = f32::from_bits(gb.load(Ordering::Relaxed));
                            let mut mono = Vec::with_capacity(data.len() / in_ch.max(1));
                            for frame in data.chunks_exact(in_ch.max(1)) {
                                let sum: f32 = frame.iter().map(|s| *s as f32).sum();
                                mono.push((sum * inv * gain).clamp(-1.0, 1.0));
                            }
                            let _ = mtx.send(mono);
                        },
                        |_| {},
                        None,
                    )
                }
                SampleFormat::U16 => {
                    let mtx = monitor_tx.clone();
                    let gb = gain_bits.clone();
                    in_dev.build_input_stream(
                        &in_stream_cfg,
                        move |data: &[u16], _| {
                            let inv = 1.0f32 / (in_ch.max(1) as f32 * 32768.0);
                            let gain = f32::from_bits(gb.load(Ordering::Relaxed));
                            let mut mono = Vec::with_capacity(data.len() / in_ch.max(1));
                            for frame in data.chunks_exact(in_ch.max(1)) {
                                let sum: f32 = frame.iter().map(|s| *s as f32 - 32768.0).sum();
                                mono.push((sum * inv * gain).clamp(-1.0, 1.0));
                            }
                            let _ = mtx.send(mono);
                        },
                        |_| {},
                        None,
                    )
                }
                _ => return,
            };

            let Ok(stream) = in_stream else {
                return;
            };
            if stream.play().is_err() {
                return;
            }
            while !stop_clone.load(Ordering::SeqCst) && monitor_flag.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(60));
            }
        });
    }

    pub fn stop(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(MicMsg::Stop);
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

fn resample_linear(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if input.is_empty() || from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return input.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let out_len = ((input.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = (i as f64) * ratio;
        let idx = src_pos as usize;
        let frac = (src_pos - idx as f64) as f32;
        let a = input.get(idx).copied().unwrap_or(0.0);
        let b = input.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

fn build_monitor_output_stream(
    monitor_flag: Arc<AtomicBool>,
    in_sample_rate: u32,
) -> Option<(mpsc::Sender<Vec<f32>>, cpal::Stream)> {
    let (mtx, mrx) = mpsc::channel::<Vec<f32>>();
    let out_host = cpal::default_host();
    let out_dev = out_host.default_output_device()?;
    let out_cfg = out_dev.default_output_config().ok()?;
    let out_rate = out_cfg.sample_rate().0;
    let out_ch = out_cfg.channels().max(1) as usize;
    let out_fmt = out_cfg.sample_format();
    let cfg: cpal::StreamConfig = out_cfg.into();
    let max_keep = 8192usize;

    let stream = match out_fmt {
        SampleFormat::F32 => {
            let mut ring: VecDeque<f32> = VecDeque::with_capacity(max_keep);
            out_dev
                .build_output_stream(
                    &cfg,
                    move |data: &mut [f32], _| {
                        while let Ok(chunk) = mrx.try_recv() {
                            if monitor_flag.load(Ordering::Relaxed) {
                                let resampled = resample_linear(&chunk, in_sample_rate, out_rate);
                                ring.extend(resampled);
                            }
                        }
                        if ring.len() > max_keep {
                            let drop_n = ring.len() - max_keep;
                            ring.drain(..drop_n);
                        }
                        for frame in data.chunks_mut(out_ch) {
                            let sample = if monitor_flag.load(Ordering::Relaxed) {
                                ring.pop_front().unwrap_or(0.0)
                            } else {
                                ring.clear();
                                0.0
                            };
                            for out in frame.iter_mut() {
                                *out = sample;
                            }
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()?
        }
        SampleFormat::I16 => {
            let mut ring: VecDeque<f32> = VecDeque::with_capacity(max_keep);
            out_dev
                .build_output_stream(
                    &cfg,
                    move |data: &mut [i16], _| {
                        while let Ok(chunk) = mrx.try_recv() {
                            if monitor_flag.load(Ordering::Relaxed) {
                                let resampled = resample_linear(&chunk, in_sample_rate, out_rate);
                                ring.extend(resampled);
                            }
                        }
                        if ring.len() > max_keep {
                            let drop_n = ring.len() - max_keep;
                            ring.drain(..drop_n);
                        }
                        for frame in data.chunks_mut(out_ch) {
                            let sample = if monitor_flag.load(Ordering::Relaxed) {
                                (ring.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0) * i16::MAX as f32)
                                    as i16
                            } else {
                                ring.clear();
                                0
                            };
                            for out in frame.iter_mut() {
                                *out = sample;
                            }
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()?
        }
        SampleFormat::U16 => {
            let mut ring: VecDeque<f32> = VecDeque::with_capacity(max_keep);
            out_dev
                .build_output_stream(
                    &cfg,
                    move |data: &mut [u16], _| {
                        while let Ok(chunk) = mrx.try_recv() {
                            if monitor_flag.load(Ordering::Relaxed) {
                                let resampled = resample_linear(&chunk, in_sample_rate, out_rate);
                                ring.extend(resampled);
                            }
                        }
                        if ring.len() > max_keep {
                            let drop_n = ring.len() - max_keep;
                            ring.drain(..drop_n);
                        }
                        for frame in data.chunks_mut(out_ch) {
                            let sample = if monitor_flag.load(Ordering::Relaxed) {
                                ((ring.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0) * 32767.0)
                                    + 32768.0) as u16
                            } else {
                                ring.clear();
                                32768
                            };
                            for out in frame.iter_mut() {
                                *out = sample;
                            }
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()?
        }
        _ => return None,
    };

    stream.play().ok()?;
    Some((mtx, stream))
}

fn push_mono_chunk(
    tx: &mpsc::Sender<MicMsg>,
    interleaved: &[f32],
    channels: usize,
    muted: bool,
) {
    if channels == 0 || interleaved.is_empty() {
        return;
    }
    let frames = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    if muted {
        mono.resize(frames, 0.0);
    } else {
        let inv = 1.0f32 / channels as f32;
        for frame in interleaved.chunks_exact(channels) {
            let sum: f32 = frame.iter().copied().sum();
            mono.push(sum * inv);
        }
    }
    let _ = tx.send(MicMsg::Audio(mono));
}

fn convert_words(words: Vec<tinyasr::Word>) -> Vec<WordTimestamp> {
    words
        .into_iter()
        .map(|w| WordTimestamp {
            word: w.text,
            start_ms: (w.start.max(0.0) * 1000.0).round() as u64,
            end_ms: (w.end.max(0.0) * 1000.0).round() as u64,
            join: w.join,
        })
        .collect()
}

fn emit_typed_delta(
    app: &AppHandle,
    words: &[tinyasr::Word],
    typed_open_words: &mut usize,
    type_tx: Option<&mpsc::Sender<String>>,
    total_words: &mut u64,
    last_target: &mut String,
) {
    if words.len() <= *typed_open_words {
        return;
    }
    let slice = &words[*typed_open_words..];
    let word_count = slice.len() as u64;
    let mut text = String::new();
    for w in slice {
        if w.text.is_empty() {
            continue;
        }
        if !text.is_empty() && !w.join {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
    if text.trim().is_empty() {
        *typed_open_words = words.len();
        return;
    }
    *typed_open_words = words.len();
    #[cfg(debug_assertions)]
    eprintln!(
        "[nava-dictation] type delta: words={word_count} chars={} offset={}",
        text.chars().count(),
        *typed_open_words
    );
    if let Some(tx) = type_tx {
        let _ = tx.send(text);
        *total_words = total_words.saturating_add(word_count);
    } else {
        let state = app.state::<AppState>();
        let locked = state.typer.lock().ok().and_then(|t| t.locked());
        match typer::insert_unicode_text(&text, locked) {
            Ok(InsertOutcome::Inserted { target_title }) => {
                *total_words = total_words.saturating_add(word_count);
                if !target_title.is_empty() {
                    *last_target = target_title;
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
            Ok(InsertOutcome::NoTargetWindow) => {
                let _ = app.emit(
                    DICTATION_ALERT_EVENT,
                    "پنجره فعالی برای تایپ یافت نشد.",
                );
            }
            Err(err) => {
                let _ = app.emit(DICTATION_ALERT_EVENT, err);
            }
        }
    }
}

fn handle_session_events(
    app: &AppHandle,
    events: Vec<tinyasr::Event>,
    language: &str,
    type_output: bool,
    type_tx: Option<&mpsc::Sender<String>>,
    total_words: &mut u64,
    last_target: &mut String,
) {
    for event in events {
        match event {
            tinyasr::Event::Partial { open, tail } => {
                let open_words = convert_words(open);
                let tail_words = convert_words(tail);
                let open_text = join_words(&open_words);
                let tail_text = join_words(&tail_words);
                let text = [open_text.as_str(), tail_text.as_str()]
                    .iter()
                    .filter(|s| !s.trim().is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" ");
                let payload = PartialTranscriptPayload {
                    text,
                    open: open_text,
                    tail: tail_text,
                };
                if type_output {
                    // Show live preview on Nava Bar without typing unfinalized text.
                    let _ = app.emit_to(
                        crate::floating_window::FLOATING_WINDOW_LABEL,
                        PLAYGROUND_PARTIAL_EVENT,
                        payload,
                    );
                } else {
                    let _ = app.emit(PLAYGROUND_PARTIAL_EVENT, payload);
                }
            }
            tinyasr::Event::Commit(committed) => {
                if type_output {
                    let word_count = committed.len() as u64;
                    let mut text = String::new();
                    for w in committed {
                        if w.text.is_empty() {
                            continue;
                        }
                        if !text.is_empty() && !w.join {
                            text.push(' ');
                        }
                        text.push_str(&w.text);
                    }
                    if text.trim().is_empty() {
                        continue;
                    }
                    let _ = app.emit_to(
                        crate::floating_window::FLOATING_WINDOW_LABEL,
                        FLOATING_COMMIT_FLASH_EVENT,
                        &text,
                    );
                    let mut dummy_offset = 0usize;
                    let dummy_words = vec![tinyasr::Word {
                        text,
                        start: 0.0,
                        end: 0.0,
                        join: true,
                    }];
                    let mut count_sink = 0u64;
                    emit_typed_delta(
                        app,
                        &dummy_words,
                        &mut dummy_offset,
                        type_tx,
                        &mut count_sink,
                        last_target,
                    );
                    *total_words = total_words.saturating_add(word_count);
                    continue;
                }

                let words = convert_words(committed);
                let text = join_words(&words);
                if text.trim().is_empty() {
                    continue;
                }
                let duration_ms = words.last().map(|w| w.end_ms).unwrap_or(0);
                let payload = TranscriptionResult {
                    language: language.to_string(),
                    text: text.clone(),
                    words,
                    duration_ms,
                };
                let _ = app.emit(PLAYGROUND_TRANSCRIPT_EVENT, &payload);
                let _ = app.emit(
                    PLAYGROUND_PARTIAL_EVENT,
                    PartialTranscriptPayload {
                        text: String::new(),
                        open: String::new(),
                        tail: String::new(),
                    },
                );
                *total_words = total_words.saturating_add(payload.words.len() as u64);
                if last_target.is_empty() {
                    *last_target = "Nava Playground".to_string();
                }
            }
            _ => {}
        }
    }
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
        #[cfg(debug_assertions)]
        eprintln!("[nava-dictation] duplicate start ignored (already recording)");
        return Ok(controller.snapshot());
    }

    let (capture_source, dsp_params, monitor_enabled, save_recordings, cpu_threads) = app
        .state::<AppState>()
        .config
        .lock()
        .ok()
        .map(|c| {
            (
                c.capture_source.clone(),
                MicDspParams {
                    gain: c.mic_gain,
                    boost_enabled: c.mic_boost_enabled,
                    hpf_enabled: c.mic_hpf_enabled,
                    noise_gate: c.mic_noise_gate,
                    compressor_enabled: c.mic_compressor_enabled,
                },
                c.mic_monitor_enabled,
                c.save_recordings,
                c.cpu_threads as usize,
            )
        })
        .unwrap_or_else(|| ("mic".to_string(), MicDspParams::default(), false, true, 2));

    controller.stop_standalone_monitor();
    controller.set_dsp_params(dsp_params);
    controller.set_monitor(monitor_enabled);
    controller.type_output = type_output;

    let models_dir = config::models_dir();
    let asr_path = resolve_model_for_language(&models_dir, &language)
        .map_err(|_| format!("مدل زبان «{language}» نصب نیست. ابتدا از تب مدل‌ها آن را دانلود کنید."))?;
    verify_asr_file(&asr_path)?;
    let vad_path = models_dir.join("silero_vad.onnx");
    verify_vad_file(&vad_path)?;

    let (device, default_cfg) = match capture_source.as_str() {
        "window" => {
            // Note: cpal 0.15 default_output_device captures all desktop audio.
            // Per-process loopback (AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK) is not yet wired,
            // so we gracefully fall back to default desktop loopback without emitting a red error.
            let dev = loopback::find_default_loopback_device()?;
            let cfg = dev
                .default_output_config()
                .map_err(|err| format!("خطا در خواندن تنظیمات صدای خروجی: {err}"))?;
            (dev, cfg)
        }
        "desktop" => {
            let dev = loopback::find_default_loopback_device()?;
            let cfg = dev
                .default_output_config()
                .map_err(|err| format!("خطا در خواندن تنظیمات صدای دسکتاپ: {err}"))?;
            (dev, cfg)
        }
        _ => {
            let dev = find_input_device(device_name.as_deref())
                .map_err(|_| "هیچ میکروفون فعالی پیدا نشد.".to_string())?;
            let cfg = dev
                .default_input_config()
                .map_err(|err| format!("خطا در خواندن تنظیمات میکروفون: {err}"))?;
            (dev, cfg)
        }
    };

    let sample_rate = default_cfg.sample_rate().0;
    let channels = default_cfg.channels() as usize;
    let sample_format = default_cfg.sample_format();
    let stream_config: cpal::StreamConfig = default_cfg.into();

    let (tx, rx) = mpsc::channel::<MicMsg>();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();
    let recording_flag = controller.recording.clone();
    let muted_flag = controller.muted.clone();
    let muted_cb = controller.muted.clone();
    let gain_bits = controller.gain_bits.clone();
    let boost_flag = controller.boost_enabled.clone();
    let hpf_flag = controller.hpf_enabled.clone();
    let noise_gate_bits = controller.noise_gate_bits.clone();
    let comp_flag = controller.compressor_enabled.clone();
    let monitor_flag = controller.monitor_enabled.clone();
    let is_mic_source = capture_source == "mic";

    #[cfg(debug_assertions)]
    eprintln!(
        "[nava-dictation] start: type_output={type_output} lang={language} source={capture_source} device={device_name:?}"
    );

    recording_flag.store(true, Ordering::SeqCst);
    controller.stop_flag = Some(stop_flag);
    controller.stop_tx = Some(tx.clone());
    controller.language = language.clone();
    controller.device_name = device_name.clone();

    typer::play_cue(CueKind::Start, sound_enabled);
    let snapshot = controller.snapshot();
    let _ = app.emit(DICTATION_STATE_EVENT, &snapshot);

    thread::spawn(move || {
        #[cfg(debug_assertions)]
        let load_started = Instant::now();
        let models = {
            let state = app.state::<AppState>();
            let load_res = state
                .asr_engine
                .lock()
                .map_err(|err| err.to_string())
                .and_then(|mut engine| {
                    engine.load_models_arc_with_threads(&asr_path, &vad_path, cpu_threads)
                });
            match load_res {
                Ok(m) => m,
                Err(err) => {
                    recording_flag.store(false, Ordering::SeqCst);
                    let _ = app.emit(DICTATION_ALERT_EVENT, err);
                    let _ = app.emit(
                        DICTATION_STATE_EVENT,
                        DictationStateSnapshot {
                            recording: false,
                            muted: muted_flag.load(Ordering::SeqCst),
                            language,
                            device_name,
                        },
                    );
                    return;
                }
            }
        };

        #[cfg(debug_assertions)]
        eprintln!(
            "[nava-perf] models loaded in {}ms (type_output={type_output})",
            load_started.elapsed().as_millis()
        );

        let mut resampler = match StreamingResampler::new(sample_rate) {
            Ok(r) => r,
            Err(err) => {
                recording_flag.store(false, Ordering::SeqCst);
                let _ = app.emit(DICTATION_ALERT_EVENT, err);
                let _ = app.emit(
                    DICTATION_STATE_EVENT,
                    DictationStateSnapshot {
                        recording: false,
                        muted: muted_flag.load(Ordering::SeqCst),
                        language,
                        device_name,
                    },
                );
                return;
            }
        };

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
                        if channels == 0 || data.is_empty() {
                            return;
                        }
                        let frames = data.len() / channels;
                        let mut mono = Vec::with_capacity(frames);
                        if muted.load(Ordering::Relaxed) {
                            mono.resize(frames, 0.0);
                        } else {
                            let inv = 1.0f32 / (channels as f32 * 32768.0);
                            for frame in data.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|s| *s as f32).sum();
                                mono.push(sum * inv);
                            }
                        }
                        let _ = tx_cb.send(MicMsg::Audio(mono));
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
                        if channels == 0 || data.is_empty() {
                            return;
                        }
                        let frames = data.len() / channels;
                        let mut mono = Vec::with_capacity(frames);
                        if muted.load(Ordering::Relaxed) {
                            mono.resize(frames, 0.0);
                        } else {
                            let inv = 1.0f32 / (channels as f32 * 32768.0);
                            for frame in data.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|s| *s as f32 - 32768.0).sum();
                                mono.push(sum * inv);
                            }
                        }
                        let _ = tx_cb.send(MicMsg::Audio(mono));
                    },
                    |_| {},
                    None,
                )
            }
            _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
        };
        drop(tx);

        let stream = match stream_result {
            Ok(s) => s,
            Err(err) => {
                recording_flag.store(false, Ordering::SeqCst);
                let _ = app.emit(DICTATION_ALERT_EVENT, format!("خطای میکروفون: {err}"));
                let _ = app.emit(
                    DICTATION_STATE_EVENT,
                    DictationStateSnapshot {
                        recording: false,
                        muted: muted_flag.load(Ordering::SeqCst),
                        language,
                        device_name,
                    },
                );
                return;
            }
        };

        if let Err(err) = stream.play() {
            recording_flag.store(false, Ordering::SeqCst);
            let _ = app.emit(DICTATION_ALERT_EVENT, format!("خطا در شروع ضبط میکروفون: {err}"));
            let _ = app.emit(
                DICTATION_STATE_EVENT,
                DictationStateSnapshot {
                    recording: false,
                    muted: muted_flag.load(Ordering::SeqCst),
                    language,
                    device_name,
                },
            );
            return;
        }

        let lang_norm = language.trim().to_lowercase();
        let langs = [lang_norm.as_str()];
        let mut session = tinyasr::Session::new(
            &models,
            &langs,
            tinyasr::Options {
                beam: 1,
                low_cpu: false,
                ..Default::default()
            },
        );

        // Decouple Win32 SendInput typing from the audio/ASR thread so audio never stalls.
        let type_tx: Option<mpsc::Sender<String>> = if type_output {
            let (ttx, trx) = mpsc::channel::<String>();
            let app_for_typer = app.clone();
            thread::spawn(move || {
                while let Ok(text) = trx.recv() {
                    let state = app_for_typer.state::<AppState>();
                    let locked = state.typer.lock().ok().and_then(|t| t.locked());
                    match typer::insert_unicode_text(&text, locked) {
                        Ok(InsertOutcome::Inserted { .. }) => {}
                        Ok(InsertOutcome::LockedWindowClosed) => {
                            if let Ok(mut t) = state.typer.lock() {
                                t.unlock();
                            }
                            let _ = app_for_typer.emit(
                                DICTATION_ALERT_EVENT,
                                "پنجره قفل‌شده بسته شده است؛ قفل لغو شد.",
                            );
                        }
                        Ok(InsertOutcome::NoTargetWindow) => {
                            let _ = app_for_typer.emit(
                                DICTATION_ALERT_EVENT,
                                "پنجره فعالی برای تایپ یافت نشد.",
                            );
                        }
                        Err(err) => {
                            let _ = app_for_typer.emit(DICTATION_ALERT_EVENT, err);
                        }
                    }
                }
            });
            Some(ttx)
        } else {
            None
        };

        let started_at = Instant::now();
        #[cfg(debug_assertions)]
        let mut last_commit_at = started_at;
        let mut last_level_emit = Instant::now();
        let mut samples_16k_buf: Vec<f32> = Vec::with_capacity(4096);
        let mut total_words = 0u64;
        let mut last_target = String::new();
        // Always stream-record every microphone session directly to the Library folder via 64 KB BufWriter.
        let _ = save_recordings;
        let mut recorder = WavRecorder::create_in_dir(&config::recordings_dir(), &lang_norm).ok();
        let mut session_recorder = if !type_output {
            WavRecorder::create_session_wav(&config::sessions_dir()).ok()
        } else {
            None
        };
        let (monitor_tx, _monitor_stream) = if is_mic_source {
            match build_monitor_output_stream(monitor_flag.clone(), sample_rate) {
                Some((mtx, s)) => (Some(mtx), Some(s)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let push_frame_samples: usize = 1280;
        let mut dsp_chain = MicDspChain::new(sample_rate);

        while !stop_clone.load(Ordering::SeqCst) {
            match rx.recv() {
                Ok(MicMsg::Audio(mut chunk)) => {
                    let params = MicDspParams {
                        gain: f32::from_bits(gain_bits.load(Ordering::Relaxed)),
                        boost_enabled: boost_flag.load(Ordering::Relaxed),
                        hpf_enabled: hpf_flag.load(Ordering::Relaxed),
                        noise_gate: f32::from_bits(noise_gate_bits.load(Ordering::Relaxed)),
                        compressor_enabled: comp_flag.load(Ordering::Relaxed),
                    };
                    if !muted_flag.load(Ordering::Relaxed) {
                        dsp_chain.process_in_place(&mut chunk, params);
                    }
                    if let Some(mtx) = monitor_tx.as_ref() {
                        if monitor_flag.load(Ordering::Relaxed) {
                            let _ = mtx.send(chunk.clone());
                        }
                    }
                    let level = if muted_flag.load(Ordering::Relaxed) {
                        0.0
                    } else {
                        compute_rms(&chunk)
                    };
                    if last_level_emit.elapsed() >= Duration::from_millis(60) {
                        let _ = app.emit(AUDIO_LEVEL_EVENT, level);
                        last_level_emit = Instant::now();
                    }
                    if resampler.push_into(&chunk, &mut samples_16k_buf).is_ok() {
                        while samples_16k_buf.len() >= push_frame_samples {
                            if let Some(rec) = recorder.as_mut() {
                                rec.push_f32(&samples_16k_buf[..push_frame_samples]);
                            }
                            if let Some(srec) = session_recorder.as_mut() {
                                srec.push_f32(&samples_16k_buf[..push_frame_samples]);
                            }
                            #[cfg(debug_assertions)]
                            let push_started = Instant::now();
                            let events = session.push(&samples_16k_buf[..push_frame_samples]);
                            #[cfg(debug_assertions)]
                            {
                                let push_ms = push_started.elapsed().as_millis();
                                if push_ms >= 25 {
                                    eprintln!("[nava-perf] session.push took {push_ms}ms");
                                }
                                if type_output
                                    && events
                                        .iter()
                                        .any(|ev| matches!(ev, tinyasr::Event::Commit(_)))
                                {
                                    let now = Instant::now();
                                    eprintln!(
                                        "[nava-perf] VAD->commit elapsed={}ms (push={push_ms}ms, total={}ms)",
                                        now.duration_since(last_commit_at).as_millis(),
                                        now.duration_since(started_at).as_millis()
                                    );
                                    last_commit_at = now;
                                }
                            }
                            samples_16k_buf.drain(..push_frame_samples);
                            handle_session_events(
                                &app,
                                events,
                                &lang_norm,
                                type_output,
                                type_tx.as_ref(),
                                &mut total_words,
                                &mut last_target,
                            );
                        }
                    }
                }
                Ok(MicMsg::Stop) | Err(_) => break,
            }
        }

        drop(stream);

        let _ = resampler.flush_into(&mut samples_16k_buf);
        if !samples_16k_buf.is_empty() {
            if let Some(rec) = recorder.as_mut() {
                rec.push_f32(&samples_16k_buf);
            }
            if let Some(srec) = session_recorder.as_mut() {
                srec.push_f32(&samples_16k_buf);
            }
            let events = session.push(&samples_16k_buf);
            samples_16k_buf.clear();
            handle_session_events(
                &app,
                events,
                &lang_norm,
                type_output,
                type_tx.as_ref(),
                &mut total_words,
                &mut last_target,
            );
        }

        if let Some(rec) = recorder.take() {
            let _ = rec.finish();
        }
        let session_wav_path = session_recorder.take().map(|rec| rec.finish());

        let finish_events = session.finish();
        handle_session_events(
            &app,
            finish_events,
            &lang_norm,
            type_output,
            type_tx.as_ref(),
            &mut total_words,
            &mut last_target,
        );
        drop(type_tx);

        let _ = app.emit(
            PLAYGROUND_PARTIAL_EVENT,
            PartialTranscriptPayload {
                text: String::new(),
                open: String::new(),
                tail: String::new(),
            },
        );

        let duration_ms = started_at.elapsed().as_millis() as u64;
        if let Some(path) = session_wav_path {
            let _ = app.emit(
                PLAYGROUND_SESSION_AUDIO_EVENT,
                SessionAudioPayload {
                    path: path.to_string_lossy().to_string(),
                    duration_ms,
                },
            );
        }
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
                    &lang_norm,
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
