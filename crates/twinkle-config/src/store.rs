//! Atomic JSON configuration persistence under `%APPDATA%\twinkle-rs\config.json`.

use std::env;
use std::fs;
use std::path::PathBuf;
use tracing::warn;

use crate::{AppConfig, ConfigResult};

/// Resolves the canonical config file path (`%APPDATA%\twinkle-rs\config.json` on Windows).
pub fn config_path() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    base.join("twinkle-rs").join("config.json")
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

    #[test]
    fn default_config_roundtrips_json() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.debounce_ms, 60);
        assert_eq!(parsed.scroll_step, 5);
    }
}
