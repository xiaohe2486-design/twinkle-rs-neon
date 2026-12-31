//! Atomic JSON configuration persistence with automatic Portable Mode detection.
//!
//! Priority:
//! 1. Sibling `portable/` directory next to executable -> `<exe_dir>/portable/`
//! 2. Sibling `.portable` marker file next to executable -> `<exe_dir>/`
//! 3. Standard user config dir (`%APPDATA%\twinkle-rs\` on Windows)

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tracing::warn;

use crate::{AppConfig, ConfigResult};

static DATA_DIR_CACHE: OnceLock<(PathBuf, bool)> = OnceLock::new();

/// Pure helper resolving `(data_dir, is_portable)` from optional executable dir and OS base dir.
pub fn resolve_data_dir_from_exe(exe_dir: Option<&Path>, appdata_base: PathBuf) -> (PathBuf, bool) {
    if let Some(dir) = exe_dir {
        let portable_dir = dir.join("portable");
        if portable_dir.is_dir() {
            return (portable_dir, true);
        }
        let portable_marker = dir.join(".portable");
        if portable_marker.exists() {
            return (dir.to_path_buf(), true);
        }
    }
    (appdata_base.join("twinkle-rs"), false)
}

fn default_appdata_base() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn cached_data_dir() -> &'static (PathBuf, bool) {
    DATA_DIR_CACHE.get_or_init(|| {
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        resolve_data_dir_from_exe(exe_dir.as_deref(), default_appdata_base())
    })
}

/// Returns the active data directory holding `config.json` and `twinkle-rs.log`.
pub fn data_dir() -> PathBuf {
    cached_data_dir().0.clone()
}

/// Returns `true` when running in Portable Mode (`portable/` folder or `.portable` marker).
pub fn is_portable_mode() -> bool {
    cached_data_dir().1
}

/// Resolves the canonical config file path (`<data_dir>/config.json`).
pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// Loads `AppConfig` from disk, falling back to `AppConfig::default()` if missing or corrupted.
pub fn load_config() -> AppConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };

    match serde_json::from_str::<AppConfig>(&raw) {
        Ok(cfg) => cfg,
        Err(e) => {
            warn!("Failed to parse {}: {e}; falling back to defaults", path.display());
            AppConfig::default()
        }
    }
}

/// Atomically writes `AppConfig` to disk via a sibling `.tmp` file + rename.
pub fn save_config(cfg: &AppConfig) -> ConfigResult<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(cfg)?;
    fs::write(&tmp_path, json)?;

    // On Windows `fs::rename` fails if destination exists on older APIs, so remove or replace.
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp_path, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("twinkle_rs_portable_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_config_roundtrips_json() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.debounce_ms, 60);
        assert_eq!(parsed.scroll_step, 5);
    }

    #[test]
    fn detects_portable_folder_and_marker_and_falls_back() {
        let appdata = PathBuf::from("/mock/appdata");

        // Fallback when neither portable/ nor .portable exists.
        let plain = unique_dir("plain");
        assert_eq!(
            resolve_data_dir_from_exe(Some(&plain), appdata.clone()),
            (appdata.join("twinkle-rs"), false)
        );
        let _ = fs::remove_dir_all(&plain);

        // Sibling .portable marker file switches data dir to exe dir.
        let marker = unique_dir("marker");
        fs::write(marker.join(".portable"), "").unwrap();
        assert_eq!(
            resolve_data_dir_from_exe(Some(&marker), appdata.clone()),
            (marker.clone(), true)
        );
        let _ = fs::remove_dir_all(&marker);

        // Sibling portable/ folder takes precedence and switches data dir to exe_dir/portable.
        let folder = unique_dir("folder");
        fs::create_dir_all(folder.join("portable")).unwrap();
        fs::write(folder.join(".portable"), "").unwrap();
        assert_eq!(
            resolve_data_dir_from_exe(Some(&folder), appdata),
            (folder.join("portable"), true)
        );
        let _ = fs::remove_dir_all(&folder);
    }
}
