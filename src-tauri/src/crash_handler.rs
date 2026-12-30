use serde::{Deserialize, Serialize};
use std::backtrace::Backtrace;
use std::env;
use std::fs;
use std::panic::PanicHookInfo;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub const CRASH_REPORT_EVENT: &str = "crash-report";
pub const SUPPORT_CONTACT: &str = "t.me/itscoda_9x";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReportInfo {
    pub log_path: String,
    pub file_name: String,
    pub summary: String,
    pub contact: String,
}

fn days_to_ymd(mut days: i64) -> (i64, u32, u32) {
    days += 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn current_timestamp_compact() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let (year, month, day) = days_to_ymd(days);
    format!("{year:04}{month:02}{day:02}-{hour:02}{min:02}{sec:02}")
}

pub fn desktop_dir() -> PathBuf {
    if let Ok(profile) = env::var("USERPROFILE") {
        let candidate = PathBuf::from(profile).join("Desktop");
        if candidate.is_dir() {
            return candidate;
        }
    }
    if let Ok(home) = env::var("HOME") {
        let candidate = PathBuf::from(home).join("Desktop");
        if candidate.is_dir() {
            return candidate;
        }
    }
    crate::config::app_data_dir()
}

pub fn format_diagnostic_report(
    kind: &str,
    error_message: &str,
    model_filename: Option<&str>,
    model_sha256: Option<&str>,
    backtrace_text: &str,
) -> String {
    let app_version = env!("CARGO_PKG_VERSION");
    let os_info = format!("{} {}", env::consts::OS, env::consts::ARCH);
    let model_name = model_filename.unwrap_or("none");
    let model_hash = model_sha256.unwrap_or("none");
    let stamp = current_timestamp_compact();

    format!(
        "Nava Diagnostic Report\nTimestamp: {stamp} UTC\nApp Version: {app_version}\nOS: {os_info}\nKind: {kind}\nModel File: {model_name}\nModel SHA-256: {model_hash}\nSupport: {SUPPORT_CONTACT}\n\nError:\n{error_message}\n\nBacktrace:\n{backtrace_text}\n"
    )
}

pub fn write_diagnostic_log(
    kind: &str,
    error_message: &str,
    model_filename: Option<&str>,
    model_sha256: Option<&str>,
    backtrace_text: &str,
) -> CrashReportInfo {
    let stamp = current_timestamp_compact();
    let file_name = format!("nava-crash-{stamp}.log");
    let dir = desktop_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(&file_name);
    let report = format_diagnostic_report(
        kind,
        error_message,
        model_filename,
        model_sha256,
        backtrace_text,
    );
    let _ = fs::write(&path, report);

    CrashReportInfo {
        log_path: path.to_string_lossy().to_string(),
        file_name,
        summary: error_message.to_string(),
        contact: SUPPORT_CONTACT.to_string(),
    }
}

pub fn generate_manual_diagnostic_report(
    models: &[crate::models::ModelInfo],
    models_dir: &std::path::Path,
) -> CrashReportInfo {
    let mut lines = Vec::new();
    for m in models {
        if !m.installed {
            continue;
        }
        let path = models_dir.join(&m.filename);
        let hash = crate::model_catalog::compute_file_sha256(&path)
            .unwrap_or_else(|| "unavailable".to_string());
        lines.push(format!("{} ({:?}) sha256={hash}", m.filename, m.status));
    }
    let models_summary = if lines.is_empty() {
        "none".to_string()
    } else {
        lines.join("\n")
    };
    let os_ver = sysinfo::System::long_os_version()
        .unwrap_or_else(|| format!("{} {}", env::consts::OS, env::consts::ARCH));
    let message = format!(
        "Manual Diagnostic Export\nOS Detail: {os_ver}\nInstalled Models:\n{models_summary}\nPrivacy: No user audio, recordings, or transcribed text included."
    );
    write_diagnostic_log("manual_report", &message, None, None, "user-initiated")
}

pub fn emit_crash_report(app: Option<&AppHandle>, info: &CrashReportInfo) {
    if let Some(handle) = app {
        let _ = handle.emit(CRASH_REPORT_EVENT, info);
    }
}

pub fn install_panic_hook(app: AppHandle) {
    std::panic::set_hook(Box::new(move |panic_info: &PanicHookInfo<'_>| {
        let message = panic_info.to_string();
        let bt = Backtrace::force_capture().to_string();
        let report = write_diagnostic_log("rust_panic", &message, None, None, &bt);
        emit_crash_report(Some(&app), &report);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_diagnostic_report_without_user_data() {
        let report = format_diagnostic_report(
            "model_validation_failed",
            "Invalid header bytes",
            Some("fa.tzf"),
            Some("abc123"),
            "no-backtrace",
        );
        assert!(report.contains("Nava Diagnostic Report"));
        assert!(report.contains("fa.tzf"));
        assert!(report.contains("abc123"));
        assert!(report.contains("t.me/itscoda_9x"));
        assert!(report.contains("Invalid header bytes"));
    }
}
