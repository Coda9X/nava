use crate::audio_decoder::TARGET_SAMPLE_RATE;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MIN_MODEL_BYTES: u64 = 1024;
const PUSH_CHUNK_SAMPLES: usize = 16_000;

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
    models: tinyasr::Models,
}

#[derive(Default)]
pub struct AsrEngine {
    cached: Option<CachedModel>,
}

pub fn verify_model_files(asr_path: &Path, vad_path: &Path) -> Result<(), String> {
    if !asr_path.exists() {
        return Err(format!("ASR model not found: {}", asr_path.display()));
    }
    if !vad_path.exists() {
        return Err(format!(
            "Silero VAD model not found: {}",
            vad_path.display()
        ));
    }

    let asr_len = fs::metadata(asr_path)
        .map_err(|err| format!("Unable to read ASR model metadata: {err}"))?
        .len();
    if asr_len < MIN_MODEL_BYTES {
        return Err(format!(
            "ASR model file looks invalid or incomplete: {}",
            asr_path.display()
        ));
    }

    let vad_len = fs::metadata(vad_path)
        .map_err(|err| format!("Unable to read VAD model metadata: {err}"))?
        .len();
    if vad_len < MIN_MODEL_BYTES {
        return Err(format!(
            "Silero VAD model file looks invalid or incomplete: {}",
            vad_path.display()
        ));
    }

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

impl AsrEngine {
    fn ensure_loaded(&mut self, asr_path: &Path, vad_path: &Path) -> Result<&tinyasr::Models, String> {
        let needs_reload = self
            .cached
            .as_ref()
            .map(|c| c.asr_path != asr_path)
            .unwrap_or(true);

        if needs_reload {
            verify_model_files(asr_path, vad_path)?;
            let asr_bytes =
                fs::read(asr_path).map_err(|err| format!("Failed to read ASR model: {err}"))?;
            let vad_bytes =
                fs::read(vad_path).map_err(|err| format!("Failed to read VAD model: {err}"))?;
            let models = tinyasr::Models::load(tinyasr::Files {
                asr: &asr_bytes,
                vad: &vad_bytes,
            })
            .map_err(|err| format!("Failed to initialize tinyasr models: {err:?}"))?;

            self.cached = Some(CachedModel {
                asr_path: asr_path.to_path_buf(),
                models,
            });
        }

        Ok(&self.cached.as_ref().unwrap().models)
    }

    pub fn transcribe_samples(
        &mut self,
        asr_path: &Path,
        vad_path: &Path,
        language: &str,
        samples_16k: &[f32],
    ) -> Result<TranscriptionResult, String> {
        let lang = language.trim().to_lowercase();
        let models = self.ensure_loaded(asr_path, vad_path)?;
        let langs = [lang.as_str()];
        let mut session = tinyasr::Session::new(models, &langs, Default::default());
        let mut words = Vec::new();

        for chunk in samples_16k.chunks(PUSH_CHUNK_SAMPLES) {
            for event in session.push(chunk) {
                if let tinyasr::Event::Commit(committed) = event {
                    for w in committed {
                        words.push(WordTimestamp {
                            word: w.text,
                            start_ms: (w.start.max(0.0) * 1000.0).round() as u64,
                            end_ms: (w.end.max(0.0) * 1000.0).round() as u64,
                            join: w.join,
                        });
                    }
                }
            }
        }

        for event in session.finish() {
            if let tinyasr::Event::Commit(committed) = event {
                for w in committed {
                    words.push(WordTimestamp {
                        word: w.text,
                        start_ms: (w.start.max(0.0) * 1000.0).round() as u64,
                        end_ms: (w.end.max(0.0) * 1000.0).round() as u64,
                        join: w.join,
                    });
                }
            }
        }

        let duration_ms =
            ((samples_16k.len() as f64 / TARGET_SAMPLE_RATE as f64) * 1000.0).round() as u64;
        let text = join_words(&words);

        Ok(TranscriptionResult {
            language: lang,
            text,
            words,
            duration_ms,
        })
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
}
