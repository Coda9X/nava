use crate::models::bytes_to_mb;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub executable_bytes: u64,
    pub executable_mb: f64,
    pub models_bytes: u64,
    pub models_mb: f64,
    pub recordings_bytes: u64,
    pub recordings_mb: f64,
    pub recording_count: u64,
    pub total_bytes: u64,
    pub total_mb: f64,
    pub model_count: u64,
    pub models_dir: String,
    pub recordings_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub size_mb: f64,
}

fn directory_size_and_count(dir: &Path) -> (u64, u64) {
    let mut total_bytes = 0u64;
    let mut model_count = 0u64;

    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let (nested_bytes, nested_count) = directory_size_and_count(&path);
            total_bytes = total_bytes.saturating_add(nested_bytes);
            model_count = model_count.saturating_add(nested_count);
        } else if let Ok(metadata) = path.metadata() {
            total_bytes = total_bytes.saturating_add(metadata.len());
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let lower = ext.to_lowercase();
                if lower == "tzf" || lower == "onnx" {
                    model_count = model_count.saturating_add(1);
                }
            }
        }
    }

    (total_bytes, model_count)
}

pub fn list_recordings_in_dir(recordings_dir: &Path) -> Vec<RecordingInfo> {
    let Ok(entries) = fs::read_dir(recordings_dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("wav") {
            continue;
        }
        let size_bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("recording.wav")
            .to_string();
        items.push(RecordingInfo {
            filename,
            path: path.to_string_lossy().to_string(),
            size_bytes,
            size_mb: bytes_to_mb(size_bytes),
        });
    }
    items.sort_by(|a, b| b.filename.cmp(&a.filename));
    items
}

pub fn clear_recordings_in_dir(recordings_dir: &Path) -> Result<u64, String> {
    let Ok(entries) = fs::read_dir(recordings_dir) else {
        return Ok(0);
    };
    let mut removed = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && fs::remove_file(&path).is_ok() {
            removed = removed.saturating_add(1);
        }
    }
    Ok(removed)
}

pub fn calculate_storage_stats(models_dir: &Path) -> StorageStats {
    let recordings_dir = crate::config::recordings_dir();
    let executable_bytes = env::current_exe()
        .ok()
        .and_then(|path| fs::metadata(path).ok())
        .map(|meta| meta.len())
        .unwrap_or(0);

    let (models_bytes, model_count) = directory_size_and_count(models_dir);
    let recordings = list_recordings_in_dir(&recordings_dir);
    let recording_count = recordings.len() as u64;
    let recordings_bytes: u64 = recordings
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.size_bytes));
    let total_bytes = executable_bytes
        .saturating_add(models_bytes)
        .saturating_add(recordings_bytes);

    StorageStats {
        executable_bytes,
        executable_mb: bytes_to_mb(executable_bytes),
        models_bytes,
        models_mb: bytes_to_mb(models_bytes),
        recordings_bytes,
        recordings_mb: bytes_to_mb(recordings_bytes),
        recording_count,
        total_bytes,
        total_mb: bytes_to_mb(total_bytes),
        model_count,
        models_dir: models_dir.to_string_lossy().to_string(),
        recordings_dir: recordings_dir.to_string_lossy().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn calculates_recursive_directory_size() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = env::temp_dir().join(format!("nava_storage_test_{stamp}"));
        let nested_dir = temp_dir.join("nested");
        fs::create_dir_all(&nested_dir).unwrap();
        fs::write(temp_dir.join("fa.tzf"), vec![1u8; 4096]).unwrap();
        fs::write(nested_dir.join("silero_vad.onnx"), vec![2u8; 2048]).unwrap();

        let (bytes, count) = directory_size_and_count(&temp_dir);
        assert_eq!(bytes, 6144);
        assert_eq!(count, 2);

        let _ = fs::remove_dir_all(temp_dir);
    }
}
