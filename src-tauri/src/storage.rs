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
    pub total_bytes: u64,
    pub total_mb: f64,
    pub model_count: u64,
    pub models_dir: String,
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

pub fn calculate_storage_stats(models_dir: &Path) -> StorageStats {
    let executable_bytes = env::current_exe()
        .ok()
        .and_then(|path| fs::metadata(path).ok())
        .map(|meta| meta.len())
        .unwrap_or(0);

    let (models_bytes, model_count) = directory_size_and_count(models_dir);
    let total_bytes = executable_bytes.saturating_add(models_bytes);

    StorageStats {
        executable_bytes,
        executable_mb: bytes_to_mb(executable_bytes),
        models_bytes,
        models_mb: bytes_to_mb(models_bytes),
        total_bytes,
        total_mb: bytes_to_mb(total_bytes),
        model_count,
        models_dir: models_dir.to_string_lossy().to_string(),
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
