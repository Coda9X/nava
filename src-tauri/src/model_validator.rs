use crate::config;
use crate::crash_handler;
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use tauri::AppHandle;

const MIN_MODEL_BYTES: u64 = 1024;
const HASH_BUFFER_BYTES: usize = 64 * 1024;

pub fn buffered_sha256_and_size(path: &Path) -> Result<(u64, String, Vec<u8>), String> {
    let mut file = File::open(path).map_err(|err| format!("Failed to open model file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut total_bytes = 0u64;
    let mut head = Vec::with_capacity(64);

    loop {
        let read_len = file
            .read(&mut buffer)
            .map_err(|err| format!("Failed to read model file: {err}"))?;
        if read_len == 0 {
            break;
        }
        if head.len() < 64 {
            let take = (64 - head.len()).min(read_len);
            head.extend_from_slice(&buffer[..take]);
        }
        hasher.update(&buffer[..read_len]);
        total_bytes = total_bytes.saturating_add(read_len as u64);
    }

    let digest = format!("{:x}", hasher.finalize());
    Ok((total_bytes, digest, head))
}

pub fn validate_model_in_subprocess(path: &Path, kind: &str) -> Result<(), String> {
    if !path.is_file() {
        return Err("Model file does not exist.".to_string());
    }
    let (size_bytes, _digest, head) = buffered_sha256_and_size(path)?;
    if size_bytes < MIN_MODEL_BYTES {
        return Err("Model file is smaller than the minimum valid size.".to_string());
    }
    if head.is_empty() || head.iter().all(|b| *b == 0) {
        return Err("Model file header is empty or corrupted.".to_string());
    }

    let is_asr = kind.eq_ignore_ascii_case("asr") || kind.eq_ignore_ascii_case("language");
    let is_vad = kind.eq_ignore_ascii_case("vad");

    if is_asr {
        let vad_path = config::models_dir().join("silero_vad.onnx");
        if vad_path.is_file() {
            let asr_bytes =
                fs::read(path).map_err(|err| format!("Failed to read ASR bytes: {err}"))?;
            let vad_bytes =
                fs::read(&vad_path).map_err(|err| format!("Failed to read VAD bytes: {err}"))?;
            tinyasr::Models::load(tinyasr::Files {
                asr: &asr_bytes,
                vad: &vad_bytes,
            })
            .map_err(|err| format!("Model dry-run load failed: {err:?}"))?;
        }
        return Ok(());
    }

    if is_vad {
        let first_nonzero = head.iter().any(|b| *b != 0);
        if !first_nonzero {
            return Err("VAD ONNX file header is invalid.".to_string());
        }
        return Ok(());
    }

    Err(format!("Unsupported model kind: {kind}"))
}

pub fn validate_model_isolated(
    path: &Path,
    kind: &str,
    app_handle: Option<&AppHandle>,
) -> Result<String, String> {
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");

    let (size_bytes, digest, head) = buffered_sha256_and_size(path)?;
    if size_bytes < MIN_MODEL_BYTES || head.is_empty() || head.iter().all(|b| *b == 0) {
        let err_msg = "فایل مدل ناقص یا آسیب‌دیده است و جایگزین نشد.".to_string();
        let report = crash_handler::write_diagnostic_log(
            "model_integrity_failed",
            &err_msg,
            Some(filename),
            Some(&digest),
            "structural_check_failed",
        );
        crash_handler::emit_crash_report(app_handle, &report);
        return Err(err_msg);
    }

    let current_exe =
        env::current_exe().map_err(|err| format!("Unable to locate executable: {err}"))?;
    let output = Command::new(current_exe)
        .arg("--validate-model")
        .arg(path)
        .arg(kind)
        .output()
        .map_err(|err| format!("Failed to spawn isolated validator: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("validator exited with status {}", output.status)
        } else {
            stderr
        };
        let report = crash_handler::write_diagnostic_log(
            "model_subprocess_validation_failed",
            &detail,
            Some(filename),
            Some(&digest),
            "isolated_child_process",
        );
        crash_handler::emit_crash_report(app_handle, &report);
        return Err("اعتبارسنجی مدل ناموفق بود؛ فایل قبلی سالم باقی ماند.".to_string());
    }

    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn rejects_corrupt_and_empty_files() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = env::temp_dir().join(format!("nava_validator_test_{stamp}"));
        fs::create_dir_all(&temp_dir).unwrap();

        let tiny = temp_dir.join("tiny.tzf");
        fs::write(&tiny, b"abc").unwrap();
        assert!(validate_model_in_subprocess(&tiny, "asr").is_err());

        let zeros = temp_dir.join("zeros.onnx");
        fs::write(&zeros, vec![0u8; 2048]).unwrap();
        assert!(validate_model_in_subprocess(&zeros, "vad").is_err());

        let valid_vad = temp_dir.join("silero_vad.onnx");
        fs::write(&valid_vad, vec![0x42u8; 2048]).unwrap();
        assert!(validate_model_in_subprocess(&valid_vad, "vad").is_ok());

        let _ = fs::remove_dir_all(temp_dir);
    }
}
