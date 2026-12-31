use crate::audio_decoder::TARGET_SAMPLE_RATE;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MIN_MODEL_BYTES: u64 = 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WordTimestamp {
    pub word: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub join: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionResult {
    pub language: String,
    pub text: String,
    pub words: Vec<WordTimestamp>,
    pub duration_ms: u64,
}

struct CachedModel {
    asr_path: PathBuf,
    threads: usize,
    models: Arc<tinyasr::Models>,
}

#[derive(Default)]
pub struct AsrEngine {
    cached: Option<CachedModel>,
    last_used: Option<Instant>,
}

pub fn verify_asr_file(asr_path: &Path) -> Result<(), String> {
    if !asr_path.exists() {
        return Err(format!("مدل زبان یافت نشد: {}", asr_path.display()));
    }
    let asr_len = fs::metadata(asr_path)
        .map_err(|err| format!("خطا در خواندن اطلاعات مدل زبان: {err}"))?
        .len();
    if asr_len < MIN_MODEL_BYTES {
        return Err(format!(
            "فایل مدل زبان ناقص یا آسیب‌دیده است: {}",
            asr_path.display()
        ));
    }
    Ok(())
}

pub fn verify_vad_file(vad_path: &Path) -> Result<(), String> {
    if !vad_path.exists() {
        return Err(
            "فایل silero_vad.onnx یافت نشد. لطفاً از دکمه «دانلود Silero VAD» استفاده کنید."
                .to_string(),
        );
    }
    let vad_len = fs::metadata(vad_path)
        .map_err(|err| format!("خطا در خواندن اطلاعات silero_vad.onnx: {err}"))?
        .len();
    if vad_len < MIN_MODEL_BYTES {
        return Err(
            "فایل silero_vad.onnx ناقص یا آسیب‌دیده است. لطفاً دوباره آن را دانلود کنید."
                .to_string(),
        );
    }
    Ok(())
}

pub fn verify_model_files(asr_path: &Path, vad_path: &Path) -> Result<(), String> {
    verify_asr_file(asr_path)?;
    verify_vad_file(vad_path)?;
    Ok(())
}

pub fn resolve_model_for_language(models_dir: &Path, language: &str) -> Result<PathBuf, String> {
    let lang = language.trim().to_lowercase();
    if lang.is_empty() {
        return Err("Language code must not be empty.".to_string());
    }

    let exact_path = models_dir.join(format!("{lang}.tzf"));
    if exact_path.is_file() {
        return Ok(exact_path);
    }

    if let Ok(entries) = fs::read_dir(models_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !ext.eq_ignore_ascii_case("tzf") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let matches_token = stem
                .to_lowercase()
                .split('-')
                .any(|token| token == lang);
            if matches_token {
                return Ok(path);
            }
        }
    }

    Err(format!(
        "No installed .tzf model found for language '{lang}' in {}",
        models_dir.display()
    ))
}

pub fn join_words(words: &[WordTimestamp]) -> String {
    let mut text = String::new();
    for item in words {
        if item.word.is_empty() {
            continue;
        }
        if !text.is_empty() && !item.join {
            text.push(' ');
        }
        text.push_str(&item.word);
    }
    text
}

fn recommended_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(2, 4)
}

pub fn transcribe_file_samples<F>(
    models: Arc<tinyasr::Models>,
    language: &str,
    samples_16k: &[f32],
    mut on_progress: F,
) -> TranscriptionResult
where
    F: FnMut(u32),
{
    let lang = language.trim().to_lowercase();
    let langs = [lang.as_str()];
    let mut transcription =
        tinyasr::Transcription::new(&models, samples_16k, &langs, tinyasr::DEFAULT_BEAM);
    let total_dur = transcription.duration().max(0.001);
    let mut words = Vec::new();
    on_progress(5);

    while let Some(committed) = transcription.next() {
        for w in committed {
            words.push(WordTimestamp {
                word: w.text,
                start_ms: (w.start.max(0.0) * 1000.0).round() as u64,
                end_ms: (w.end.max(0.0) * 1000.0).round() as u64,
                join: w.join,
            });
        }
        let pct = ((transcription.position() / total_dur) * 100.0)
            .clamp(5.0, 99.0)
            .round() as u32;
        on_progress(pct);
    }

    on_progress(100);
    let duration_ms =
        ((samples_16k.len() as f64 / TARGET_SAMPLE_RATE as f64) * 1000.0).round() as u64;
    let text = join_words(&words);

    TranscriptionResult {
        language: lang,
        text,
        words,
        duration_ms,
    }
}

impl AsrEngine {
    pub fn clear_cache(&mut self) {
        self.cached = None;
        self.last_used = None;
    }

    pub fn is_loaded(&self) -> bool {
        self.cached.is_some()
    }

    pub fn maybe_unload_idle(&mut self, max_idle: Duration) -> bool {
        if self.cached.is_none() {
            return false;
        }
        let idle = self
            .last_used
            .map(|t| t.elapsed() >= max_idle)
            .unwrap_or(true);
        if idle {
            self.clear_cache();
            return true;
        }
        false
    }

    pub fn load_models_arc_with_threads(
        &mut self,
        asr_path: &Path,
        vad_path: &Path,
        requested_threads: usize,
    ) -> Result<Arc<tinyasr::Models>, String> {
        let max_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .max(1);
        let threads = requested_threads.clamp(1, max_threads);
        let needs_reload = self
            .cached
            .as_ref()
            .map(|c| c.asr_path != asr_path || c.threads != threads)
            .unwrap_or(true);

        if needs_reload {
            verify_model_files(asr_path, vad_path)?;
            let asr_bytes =
                fs::read(asr_path).map_err(|err| format!("خطا در خواندن مدل زبان: {err}"))?;
            let vad_bytes = fs::read(vad_path)
                .map_err(|err| format!("خطا در خواندن فایل silero_vad.onnx: {err}"))?;
            let mut models = tinyasr::Models::load(tinyasr::Files {
                asr: &asr_bytes,
                vad: &vad_bytes,
            })
            .map_err(|err| format!("خطا در بارگذاری موتور TinyASR: {err:?}"))?;
            drop(asr_bytes);
            drop(vad_bytes);
            models.set_threads(threads);

            self.cached = Some(CachedModel {
                asr_path: asr_path.to_path_buf(),
                threads,
                models: Arc::new(models),
            });
        }

        self.last_used = Some(Instant::now());
        Ok(Arc::clone(&self.cached.as_ref().unwrap().models))
    }

    pub fn load_models_arc(
        &mut self,
        asr_path: &Path,
        vad_path: &Path,
    ) -> Result<Arc<tinyasr::Models>, String> {
        self.load_models_arc_with_threads(asr_path, vad_path, recommended_threads())
    }

    pub fn transcribe_samples(
        &mut self,
        asr_path: &Path,
        vad_path: &Path,
        language: &str,
        samples_16k: &[f32],
    ) -> Result<TranscriptionResult, String> {
        let models = self.load_models_arc(asr_path, vad_path)?;
        Ok(transcribe_file_samples(models, language, samples_16k, |_| {}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn resolves_exact_and_multi_language_packs() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("nava_asr_resolve_{stamp}"));
        fs::create_dir_all(&temp_dir).unwrap();
        fs::write(temp_dir.join("fa.tzf"), vec![1u8; 2048]).unwrap();
        fs::write(temp_dir.join("en-ru-uk.tzf"), vec![1u8; 2048]).unwrap();

        let fa = resolve_model_for_language(&temp_dir, "fa").unwrap();
        assert_eq!(fa.file_name().unwrap(), "fa.tzf");

        let ru = resolve_model_for_language(&temp_dir, "ru").unwrap();
        assert_eq!(ru.file_name().unwrap(), "en-ru-uk.tzf");

        assert!(resolve_model_for_language(&temp_dir, "ar").is_err());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn rejects_missing_or_tiny_model_files() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("nava_asr_verify_{stamp}"));
        fs::create_dir_all(&temp_dir).unwrap();

        let asr = temp_dir.join("fa.tzf");
        let vad = temp_dir.join("silero_vad.onnx");
        assert!(verify_model_files(&asr, &vad).is_err());

        fs::write(&asr, b"tiny").unwrap();
        fs::write(&vad, vec![1u8; 2048]).unwrap();
        assert!(verify_model_files(&asr, &vad).is_err());

        fs::write(&asr, vec![1u8; 2048]).unwrap();
        assert!(verify_model_files(&asr, &vad).is_ok());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn joins_words_respecting_join_flag() {
        let words = vec![
            WordTimestamp {
                word: "سلام".to_string(),
                start_ms: 0,
                end_ms: 400,
                join: false,
            },
            WordTimestamp {
                word: "،".to_string(),
                start_ms: 400,
                end_ms: 450,
                join: true,
            },
            WordTimestamp {
                word: "نوا".to_string(),
                start_ms: 500,
                end_ms: 900,
                join: false,
            },
        ];
        assert_eq!(join_words(&words), "سلام، نوا");
    }

    #[test]
    fn maybe_unload_idle_respects_timeout() {
        let mut engine = AsrEngine::default();
        assert!(!engine.is_loaded());
        assert!(!engine.maybe_unload_idle(Duration::from_secs(60)));
    }
}
