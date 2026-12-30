use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR_NAME: &str = "Nava";
const MODELS_DIR_NAME: &str = "models";
const CONFIG_FILE_NAME: &str = "config.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomModelMeta {
    pub slug: String,
    pub label: String,
    pub filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatingBarConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_floating_mode")]
    pub mode: String,
    #[serde(default = "default_floating_size")]
    pub size: String,
    #[serde(default = "default_floating_radius")]
    pub radius: String,
    #[serde(default = "default_scale_percent")]
    pub scale_percent: u32,
    #[serde(default = "default_radius_px")]
    pub radius_px: u32,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
}

fn default_floating_mode() -> String {
    "free".to_string()
}

fn default_floating_size() -> String {
    "medium".to_string()
}

fn default_floating_radius() -> String {
    "pill".to_string()
}

fn default_scale_percent() -> u32 {
    100
}

fn default_radius_px() -> u32 {
    24
}

fn default_hotkey() -> String {
    "CommandOrControl+Shift+Space".to_string()
}

impl Default for FloatingBarConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: default_floating_mode(),
            size: default_floating_size(),
            radius: default_floating_radius(),
            scale_percent: default_scale_percent(),
            radius_px: default_radius_px(),
            sound_enabled: true,
            hotkey: default_hotkey(),
            x: None,
            y: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub theme: String,
    pub auto_check_updates: bool,
    pub launch_minimized: bool,
    #[serde(default = "default_true")]
    pub use_system_proxy: bool,
    #[serde(default)]
    pub custom_models: Vec<CustomModelMeta>,
    #[serde(default)]
    pub floating_bar: FloatingBarConfig,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            auto_check_updates: true,
            launch_minimized: false,
            use_system_proxy: true,
            custom_models: Vec::new(),
            floating_bar: FloatingBarConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn normalized(mut self) -> Self {
        if self.theme != "light" && self.theme != "dark" {
            self.theme = "dark".to_string();
        }
        if self.floating_bar.mode != "free" && self.floating_bar.mode != "dock" {
            self.floating_bar.mode = default_floating_mode();
        }
        if self.floating_bar.size != "compact"
            && self.floating_bar.size != "medium"
            && self.floating_bar.size != "large"
        {
            self.floating_bar.size = default_floating_size();
        }
        if self.floating_bar.radius != "sharp"
            && self.floating_bar.radius != "rounded"
            && self.floating_bar.radius != "pill"
        {
            self.floating_bar.radius = default_floating_radius();
        }
        if self.floating_bar.hotkey.trim().is_empty() {
            self.floating_bar.hotkey = default_hotkey();
        }
        self.floating_bar.scale_percent = self.floating_bar.scale_percent.clamp(70, 150);
        self.floating_bar.radius_px = self.floating_bar.radius_px.clamp(0, 40);
        self
    }
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join(APP_DIR_NAME);
        }
    }
    if let Ok(home) = env::var("USERPROFILE") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join("AppData")
                .join("Roaming")
                .join(APP_DIR_NAME);
        }
    }
    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_DIR_NAME)
}

pub fn models_dir() -> PathBuf {
    app_data_dir().join(MODELS_DIR_NAME)
}

pub fn config_path() -> PathBuf {
    app_data_dir().join(CONFIG_FILE_NAME)
}

pub fn ensure_app_directories() -> io::Result<()> {
    fs::create_dir_all(app_data_dir())?;
    fs::create_dir_all(models_dir())?;
    Ok(())
}

pub fn load_config_from_path(path: &Path) -> AppConfig {
    match fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str::<AppConfig>(&contents)
            .map(AppConfig::normalized)
            .unwrap_or_default(),
        Err(_) => AppConfig::default(),
    }
}

pub fn save_config_to_path(path: &Path, config: &AppConfig) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let normalized = config.clone().normalized();
    let payload = serde_json::to_string_pretty(&normalized)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let temp_path = path.with_extension("json.tmp");
    fs::write(&temp_path, payload)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&temp_path, path)?;
    Ok(())
}

pub fn load_config() -> AppConfig {
    let _ = ensure_app_directories();
    let path = config_path();
    if !path.exists() {
        let default_config = AppConfig::default();
        let _ = save_config_to_path(&path, &default_config);
        return default_config;
    }
    load_config_from_path(&path)
}

pub fn save_config(config: &AppConfig) -> io::Result<AppConfig> {
    let normalized = config.clone().normalized();
    save_config_to_path(&config_path(), &normalized)?;
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn config_round_trip_and_normalization() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = env::temp_dir().join(format!("nava_cfg_test_{stamp}"));
        let file_path = temp_dir.join("config.json");

        let config = AppConfig {
            theme: "light".to_string(),
            auto_check_updates: false,
            launch_minimized: true,
            use_system_proxy: false,
            custom_models: vec![CustomModelMeta {
                slug: "fa".to_string(),
                label: "Persian Custom".to_string(),
                filename: "fa.tzf".to_string(),
            }],
            floating_bar: FloatingBarConfig {
                enabled: true,
                mode: "dock".to_string(),
                size: "compact".to_string(),
                radius: "rounded".to_string(),
                scale_percent: 115,
                radius_px: 16,
                sound_enabled: false,
                hotkey: "CommandOrControl+Shift+Space".to_string(),
                x: Some(120),
                y: Some(240),
            },
        };
        save_config_to_path(&file_path, &config).unwrap();
        let loaded = load_config_from_path(&file_path);
        assert_eq!(loaded, config);

        let invalid = AppConfig {
            theme: "invalid".to_string(),
            ..AppConfig::default()
        };
        assert_eq!(invalid.normalized().theme, "dark");

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn clamps_scale_and_radius_bounds() {
        let low = AppConfig {
            floating_bar: FloatingBarConfig {
                scale_percent: 10,
                radius_px: 0,
                ..FloatingBarConfig::default()
            },
            ..AppConfig::default()
        }
        .normalized();
        assert_eq!(low.floating_bar.scale_percent, 70);
        assert_eq!(low.floating_bar.radius_px, 0);

        let high = AppConfig {
            floating_bar: FloatingBarConfig {
                scale_percent: 250,
                radius_px: 99,
                ..FloatingBarConfig::default()
            },
            ..AppConfig::default()
        }
        .normalized();
        assert_eq!(high.floating_bar.scale_percent, 150);
        assert_eq!(high.floating_bar.radius_px, 40);
    }
}
