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
    pub jalali_date: String,
    pub recorded_time: String,
}

/// Converts a Gregorian date (year, month 1..=12, day 1..=31) to Solar Hijri (Jalali / Shamsi).
pub fn gregorian_to_jalali(gy: i32, gm: u32, gd: u32) -> (i32, u32, u32) {
    let g_d_m: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let gy2 = if gm > 2 { gy + 1 } else { gy };
    let mut days = 355666
        + (365 * gy)
        + ((gy2 + 3) / 4)
        - ((gy2 + 99) / 100)
        + ((gy2 + 399) / 400)
        + (gd as i32)
        + g_d_m[(gm.clamp(1, 12) - 1) as usize];
    let mut jy = -1595 + 33 * (days / 12053);
    days %= 12053;
    jy += 4 * (days / 1461);
    days %= 1461;
    if days > 365 {
        jy += (days - 1) / 365;
        days = (days - 1) % 365;
    }
    let (jm, jd) = if days < 186 {
        (1 + (days / 31), 1 + (days % 31))
    } else {
        (7 + ((days - 186) / 30), 1 + ((days - 186) % 30))
    };
    (jy, jm as u32, jd as u32)
}

fn parse_recording_jalali_datetime(filename: &str) -> (String, String) {
    // Expected format: YYYYMMDD-HHMMSS-<lang>.wav
    let bytes = filename.as_bytes();
    if bytes.len() >= 15 && bytes[8] == b'-' {
        let parse_num = |start: usize, end: usize| -> Option<u32> {
            std::str::from_utf8(&bytes[start..end]).ok()?.parse().ok()
        };
        if let (Some(gy), Some(gm), Some(gd), Some(hh), Some(mm), Some(ss)) = (
            parse_num(0, 4),
            parse_num(4, 6),
            parse_num(6, 8),
            parse_num(9, 11),
            parse_num(11, 13),
            parse_num(13, 15),
        ) {
            if (1..=12).contains(&gm) && (1..=31).contains(&gd) {
                let (jy, jm, jd) = gregorian_to_jalali(gy as i32, gm, gd);
                return (
                    format!("{jy:04} / {jm:02} / {jd:02}"),
                    format!("{hh:02}:{mm:02}:{ss:02}"),
                );
            }
        }
    }
    (String::new(), String::new())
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
        let (jalali_date, recorded_time) = parse_recording_jalali_datetime(&filename);
        items.push(RecordingInfo {
            filename,
            path: path.to_string_lossy().to_string(),
            size_bytes,
            size_mb: bytes_to_mb(size_bytes),
            jalali_date,
            recorded_time,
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

/// Deletes only the specified `.wav` files that live strictly inside `recordings_dir`.
pub fn delete_recordings_in_dir(recordings_dir: &Path, paths: &[String]) -> Result<u64, String> {
    let Ok(canon_dir) = fs::canonicalize(recordings_dir) else {
        return Ok(0);
    };
    let mut removed = 0u64;
    for raw in paths {
        let candidate = Path::new(raw);
        let Ok(canon_file) = fs::canonicalize(candidate) else {
            continue;
        };
        if !canon_file.starts_with(&canon_dir) || !canon_file.is_file() {
            continue;
        }
        let is_wav = canon_file
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("wav"))
            .unwrap_or(false);
        if is_wav && fs::remove_file(&canon_file).is_ok() {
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

    #[test]
    fn converts_gregorian_to_jalali_accurately() {
        assert_eq!(gregorian_to_jalali(2026, 12, 30), (1405, 10, 9));
        assert_eq!(gregorian_to_jalali(2026, 3, 21), (1405, 1, 1));
        let (date, time) = parse_recording_jalali_datetime("20261230-225541-fa.wav");
        assert_eq!(date, "1405 / 10 / 09");
        assert_eq!(time, "22:55:41");
    }

    #[test]
    fn deletes_only_selected_wavs_inside_dir() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("nava_del_rec_{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.wav");
        let b = dir.join("b.wav");
        let txt = dir.join("note.txt");
        fs::write(&a, b"1").unwrap();
        fs::write(&b, b"2").unwrap();
        fs::write(&txt, b"3").unwrap();

        let removed = delete_recordings_in_dir(
            &dir,
            &[
                a.to_string_lossy().to_string(),
                txt.to_string_lossy().to_string(),
            ],
        )
        .unwrap();
        assert_eq!(removed, 1);
        assert!(!a.exists());
        assert!(b.exists());
        assert!(txt.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
