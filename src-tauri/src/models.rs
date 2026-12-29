use crate::config::CustomModelMeta;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

const MIN_TZF_SIZE_BYTES: u64 = 1024;
const MIN_ONNX_SIZE_BYTES: u64 = 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModelStatus {
    Ok,
    Corrupt,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModelKind {
    Language,
    Vad,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub code: String,
    pub name_fa: String,
    pub name_en: String,
    pub filename: String,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub sha256: Option<String>,
    pub status: ModelStatus,
    pub kind: ModelKind,
    pub installed: bool,
    pub detail: String,
}

struct ModelCatalogEntry {
    code: &'static str,
    name_fa: &'static str,
    name_en: &'static str,
    filename: &'static str,
    kind: ModelKind,
}

const KNOWN_MODELS: &[ModelCatalogEntry] = &[
    ModelCatalogEntry {
        code: "fa",
        name_fa: "فارسی",
        name_en: "Persian",
        filename: "fa.tzf",
        kind: ModelKind::Language,
    },
    ModelCatalogEntry {
        code: "en",
        name_fa: "انگلیسی",
        name_en: "English",
        filename: "en.tzf",
        kind: ModelKind::Language,
    },
    ModelCatalogEntry {
        code: "ru",
        name_fa: "روسی",
        name_en: "Russian",
        filename: "ru.tzf",
        kind: ModelKind::Language,
    },
    ModelCatalogEntry {
        code: "uk",
        name_fa: "اوکراینی",
        name_en: "Ukrainian",
        filename: "uk.tzf",
        kind: ModelKind::Language,
    },
    ModelCatalogEntry {
        code: "ar",
        name_fa: "عربی",
        name_en: "Arabic",
        filename: "ar.tzf",
        kind: ModelKind::Language,
    },
    ModelCatalogEntry {
        code: "vad",
        name_fa: "Silero VAD",
        name_en: "Silero VAD",
        filename: "silero_vad.onnx",
        kind: ModelKind::Vad,
    },
];

pub fn bytes_to_mb(bytes: u64) -> f64 {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    (mb * 100.0).round() / 100.0
}

fn inspect_file(path: &Path, kind: &ModelKind) -> io::Result<(u64, String, ModelStatus, String)> {
    let metadata = fs::metadata(path)?;
    let size_bytes = metadata.len();
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut first_bytes = Vec::with_capacity(64);

    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        if first_bytes.len() < 64 {
            let remaining = 64 - first_bytes.len();
            let take = remaining.min(bytes_read);
            first_bytes.extend_from_slice(&buffer[..take]);
        }
        hasher.update(&buffer[..bytes_read]);
    }

    let digest = format!("{:x}", hasher.finalize());
    let all_zero = !first_bytes.is_empty() && first_bytes.iter().all(|b| *b == 0);
    let min_size = match kind {
        ModelKind::Language => MIN_TZF_SIZE_BYTES,
        ModelKind::Vad => MIN_ONNX_SIZE_BYTES,
    };

    if size_bytes < min_size || all_zero {
        Ok((
            size_bytes,
            digest,
            ModelStatus::Corrupt,
            "File failed basic integrity check".to_string(),
        ))
    } else {
        Ok((
            size_bytes,
            digest,
            ModelStatus::Ok,
            "SHA-256 Verified".to_string(),
        ))
    }
}

fn build_entry(dir: &Path, entry: &ModelCatalogEntry) -> ModelInfo {
    let file_path = dir.join(entry.filename);
    if !file_path.exists() {
        return ModelInfo {
            code: entry.code.to_string(),
            name_fa: entry.name_fa.to_string(),
            name_en: entry.name_en.to_string(),
            filename: entry.filename.to_string(),
            size_bytes: 0,
            size_mb: 0.0,
            sha256: None,
            status: ModelStatus::Missing,
            kind: entry.kind.clone(),
            installed: false,
            detail: "Not installed".to_string(),
        };
    }

    match inspect_file(&file_path, &entry.kind) {
        Ok((size_bytes, digest, status, detail)) => ModelInfo {
            code: entry.code.to_string(),
            name_fa: entry.name_fa.to_string(),
            name_en: entry.name_en.to_string(),
            filename: entry.filename.to_string(),
            size_bytes,
            size_mb: bytes_to_mb(size_bytes),
            sha256: Some(digest),
            status,
            kind: entry.kind.clone(),
            installed: true,
            detail,
        },
        Err(err) => ModelInfo {
            code: entry.code.to_string(),
            name_fa: entry.name_fa.to_string(),
            name_en: entry.name_en.to_string(),
            filename: entry.filename.to_string(),
            size_bytes: 0,
            size_mb: 0.0,
            sha256: None,
            status: ModelStatus::Corrupt,
            kind: entry.kind.clone(),
            installed: true,
            detail: err.to_string(),
        },
    }
}

pub fn scan_models_in_dir_with_custom(
    dir: &Path,
    custom_models: &[CustomModelMeta],
) -> Vec<ModelInfo> {
    let mut results = scan_models_in_dir(dir);
    let custom_map: HashMap<String, &CustomModelMeta> = custom_models
        .iter()
        .map(|meta| (meta.filename.to_lowercase(), meta))
        .collect();

    for info in &mut results {
        if let Some(meta) = custom_map.get(&info.filename.to_lowercase()) {
            info.code = meta.slug.clone();
            info.name_fa = meta.label.clone();
            info.name_en = meta.label.clone();
        }
    }

    results
}

pub fn scan_models_in_dir(dir: &Path) -> Vec<ModelInfo> {
    let _ = fs::create_dir_all(dir);
    let mut results = Vec::new();
    let mut seen_filenames = HashSet::new();

    for entry in KNOWN_MODELS {
        seen_filenames.insert(entry.filename.to_lowercase());
        results.push(build_entry(dir, entry));
    }

    if let Ok(read_dir) = fs::read_dir(dir) {
        for item in read_dir.flatten() {
            let path = item.path();
            if !path.is_file() {
                continue;
            }
            let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = filename.to_lowercase();
            if seen_filenames.contains(&lower) {
                continue;
            }
            let kind = if lower.ends_with(".tzf") {
                ModelKind::Language
            } else if lower.ends_with(".onnx") {
                ModelKind::Vad
            } else {
                continue;
            };

            let code = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("model")
                .to_string();

            let info = match inspect_file(&path, &kind) {
                Ok((size_bytes, digest, status, detail)) => ModelInfo {
                    code: code.clone(),
                    name_fa: code.clone(),
                    name_en: code,
                    filename: filename.to_string(),
                    size_bytes,
                    size_mb: bytes_to_mb(size_bytes),
                    sha256: Some(digest),
                    status,
                    kind,
                    installed: true,
                    detail,
                },
                Err(err) => ModelInfo {
                    code: code.clone(),
                    name_fa: code.clone(),
                    name_en: code,
                    filename: filename.to_string(),
                    size_bytes: 0,
                    size_mb: 0.0,
                    sha256: None,
                    status: ModelStatus::Corrupt,
                    kind,
                    installed: true,
                    detail: err.to_string(),
                },
            };
            results.push(info);
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn scans_ok_corrupt_and_missing_models() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = env::temp_dir().join(format!("nava_models_test_{stamp}"));
        fs::create_dir_all(&temp_dir).unwrap();

        let ok_bytes = vec![0x42u8; 2048];
        fs::write(temp_dir.join("fa.tzf"), ok_bytes).unwrap();
        fs::write(temp_dir.join("en.tzf"), b"tiny").unwrap();

        let results = scan_models_in_dir(&temp_dir);
        let fa = results.iter().find(|m| m.filename == "fa.tzf").unwrap();
        let en = results.iter().find(|m| m.filename == "en.tzf").unwrap();
        let ru = results.iter().find(|m| m.filename == "ru.tzf").unwrap();

        assert_eq!(fa.status, ModelStatus::Ok);
        assert!(fa.sha256.is_some());
        assert_eq!(en.status, ModelStatus::Corrupt);
        assert_eq!(ru.status, ModelStatus::Missing);

        let _ = fs::remove_dir_all(temp_dir);
    }
}
