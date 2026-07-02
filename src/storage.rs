//! 設定・プリセットのファイル保存先と JSON 読み書き。

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::app_state::AppState;

const APP_DIR_NAME: &str = "Composition Overlay";
const SETTINGS_FILE: &str = "app-state.json";

/// アプリデータの基準ディレクトリ。
///
/// テストやポータブル運用では `COMPOSITION_OVERLAY_DATA_DIR` で上書きできる。
pub fn app_data_dir() -> PathBuf {
    if let Some(path) = env::var_os("COMPOSITION_OVERLAY_DATA_DIR") {
        return PathBuf::from(path);
    }

    platform_config_dir().join(APP_DIR_NAME)
}

pub fn settings_dir_from(base: &Path) -> PathBuf {
    base.join("settings")
}

pub fn presets_dir_from(base: &Path) -> PathBuf {
    base.join("presets")
}

pub fn custom_templates_dir_from(base: &Path) -> PathBuf {
    base.join("custom-templates")
}

pub fn image_layers_dir_from(base: &Path) -> PathBuf {
    base.join("image-layers")
}

pub fn image_layers_dir() -> PathBuf {
    image_layers_dir_from(&app_data_dir())
}

pub fn logs_dir_from(base: &Path) -> PathBuf {
    base.join("logs")
}

pub fn app_log_path_from(base: &Path) -> PathBuf {
    logs_dir_from(base).join("app.log")
}

pub fn app_log_path() -> PathBuf {
    app_log_path_from(&app_data_dir())
}

pub fn append_log(event: impl AsRef<str>) -> io::Result<()> {
    append_log_to(&app_data_dir(), event)
}

pub fn append_log_to(base: &Path, event: impl AsRef<str>) -> io::Result<()> {
    let path = app_log_path_from(base);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{} {}", unix_now(), event.as_ref())
}

pub fn load_app_state() -> io::Result<Option<AppState>> {
    load_app_state_from(&app_data_dir())
}

pub fn load_app_state_from(base: &Path) -> io::Result<Option<AppState>> {
    let path = settings_dir_from(base).join(SETTINGS_FILE);
    if !path.exists() {
        return Ok(None);
    }
    read_json(&path).map(Some)
}

pub fn save_app_state(state: &AppState) -> io::Result<()> {
    save_app_state_to(&app_data_dir(), state)
}

pub fn save_app_state_to(base: &Path, state: &AppState) -> io::Result<()> {
    let path = settings_dir_from(base).join(SETTINGS_FILE);
    write_json(&path, state)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    fs::write(&tmp, bytes)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(tmp, path)
}

fn platform_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(path) = env::var_os("APPDATA") {
            return PathBuf::from(path);
        }
        if let Some(path) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(path);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support");
        }
    }

    if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(path);
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home).join(".config");
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base() -> PathBuf {
        env::temp_dir().join(format!("composition-overlay-test-{}", Uuid::new_v4()))
    }

    #[test]
    fn saves_and_loads_app_state() {
        let base = temp_base();
        let mut state = AppState::default();
        state.settings.theme = "dark".to_string();

        save_app_state_to(&base, &state).unwrap();
        let loaded = load_app_state_from(&base).unwrap().unwrap();

        assert_eq!(loaded.settings.theme, "dark");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn appends_log_file() {
        let base = temp_base();
        append_log_to(&base, "phase8-smoke").unwrap();
        let log = fs::read_to_string(app_log_path_from(&base)).unwrap();
        assert!(log.contains("phase8-smoke"));
        let _ = fs::remove_dir_all(base);
    }
}
