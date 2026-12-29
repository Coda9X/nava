use crate::config;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const STATS_FILE_NAME: &str = "stats.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppStats {
    pub total_words: u64,
    pub total_duration_ms: u64,
    pub total_sessions: u64,
    pub longest_session_ms: u64,
    pub language_counts: HashMap<String, u64>,
    pub target_window_counts: HashMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub total_words: u64,
    pub total_duration_ms: u64,
    pub total_sessions: u64,
    pub longest_session_ms: u64,
    pub most_used_language: Option<String>,
    pub most_used_target_window: Option<String>,
}

pub fn stats_path() -> PathBuf {
    config::app_data_dir().join(STATS_FILE_NAME)
}

pub fn load_stats_from_path(path: &Path) -> AppStats {
    match fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str::<AppStats>(&contents).unwrap_or_default(),
        Err(_) => AppStats::default(),
    }
}

pub fn save_stats_to_path(path: &Path, stats: &AppStats) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_string_pretty(stats)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let temp_path = path.with_extension("json.tmp");
    fs::write(&temp_path, payload)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&temp_path, path)?;
    Ok(())
}

pub fn load_stats() -> AppStats {
    let _ = config::ensure_app_directories();
    let path = stats_path();
    if !path.exists() {
        let default_stats = AppStats::default();
        let _ = save_stats_to_path(&path, &default_stats);
        return default_stats;
    }
    load_stats_from_path(&path)
}

pub fn save_stats(stats: &AppStats) -> io::Result<()> {
    save_stats_to_path(&stats_path(), stats)
}

pub fn record_session_in_stats(
    stats: &mut AppStats,
    words: u64,
    duration_ms: u64,
    language: &str,
    target_window: Option<&str>,
) {
    stats.total_words = stats.total_words.saturating_add(words);
    stats.total_duration_ms = stats.total_duration_ms.saturating_add(duration_ms);
    stats.total_sessions = stats.total_sessions.saturating_add(1);
    if duration_ms > stats.longest_session_ms {
        stats.longest_session_ms = duration_ms;
    }

    let clean_lang = language.trim().to_lowercase();
    if !clean_lang.is_empty() {
        let entry = stats.language_counts.entry(clean_lang).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    if let Some(window_name) = target_window {
        let clean_window = window_name.trim();
        if !clean_window.is_empty() {
            let entry = stats
                .target_window_counts
                .entry(clean_window.to_string())
                .or_insert(0);
            *entry = entry.saturating_add(1);
        }
    }
}

fn most_frequent_key(map: &HashMap<String, u64>) -> Option<String> {
    map.iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(key, _)| key.clone())
}

pub fn summarize_stats(stats: &AppStats) -> StatsSummary {
    StatsSummary {
        total_words: stats.total_words,
        total_duration_ms: stats.total_duration_ms,
        total_sessions: stats.total_sessions,
        longest_session_ms: stats.longest_session_ms,
        most_used_language: most_frequent_key(&stats.language_counts),
        most_used_target_window: most_frequent_key(&stats.target_window_counts),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn records_and_summarizes_sessions_accurately() {
        let mut stats = AppStats::default();
        record_session_in_stats(&mut stats, 12, 4_500, "fa", Some("Nava Playground"));
        record_session_in_stats(&mut stats, 28, 12_000, "fa", Some("Telegram.exe"));
        record_session_in_stats(&mut stats, 7, 3_000, "en", Some("Telegram.exe"));

        let summary = summarize_stats(&stats);
        assert_eq!(summary.total_words, 47);
        assert_eq!(summary.total_duration_ms, 19_500);
        assert_eq!(summary.total_sessions, 3);
        assert_eq!(summary.longest_session_ms, 12_000);
        assert_eq!(summary.most_used_language.as_deref(), Some("fa"));
        assert_eq!(
            summary.most_used_target_window.as_deref(),
            Some("Telegram.exe")
        );
    }

    #[test]
    fn stats_round_trip_and_reset() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = env::temp_dir().join(format!("nava_stats_test_{stamp}"));
        let file_path = temp_dir.join("stats.json");

        let mut stats = AppStats::default();
        record_session_in_stats(&mut stats, 5, 2_000, "en", Some("Nava Playground"));
        save_stats_to_path(&file_path, &stats).unwrap();

        let loaded = load_stats_from_path(&file_path);
        assert_eq!(loaded, stats);

        let reset = AppStats::default();
        save_stats_to_path(&file_path, &reset).unwrap();
        assert_eq!(load_stats_from_path(&file_path).total_sessions, 0);

        let _ = fs::remove_dir_all(temp_dir);
    }
}
