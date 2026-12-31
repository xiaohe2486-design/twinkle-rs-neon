pub mod autostart;
pub mod logging;
pub mod remap;
pub mod scheduler;
pub mod store;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Windows Registry error: {0}")]
    Registry(String),
}

pub type ConfigResult<T> = Result<T, ConfigError>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayIconStyle {
    #[default]
    Default,
    AdaptiveSun,
    Contrast,
    Moon,
    Ring,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguageMode {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsdPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OsdConfig {
    pub enabled: bool,
    /// Suppress OSD popup while an exclusive fullscreen game or presentation is active.
    pub hide_in_fullscreen: bool,
    /// Display duration in milliseconds (`400..=6000`).
    pub duration_ms: u64,
    pub position: OsdPosition,
}

impl Default for OsdConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            hide_in_fullscreen: true,
            duration_ms: 1800,
            position: OsdPosition::BottomCenter,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IdleDimmingConfig {
    pub enabled: bool,
    /// Minutes of user inactivity before dimming displays.
    pub idle_minutes: u32,
    /// Target brightness percentage while idle (0..=100).
    pub dim_level: u32,
}

impl Default for IdleDimmingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            idle_minutes: 10,
            dim_level: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorPreference {
    pub custom_name: Option<String>,
    pub hidden: bool,
    pub order: i32,
    /// Optional remapped hardware floor (0..=100).
    pub min_remap: u32,
    /// Optional remapped hardware ceiling (0..=100).
    pub max_remap: u32,
}

impl Default for MonitorPreference {
    fn default() -> Self {
        Self {
            custom_name: None,
            hidden: false,
            order: 0,
            min_remap: 0,
            max_remap: 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeAdjustmentRule {
    pub id: String,
    pub enabled: bool,
    /// 24-hour local time in "HH:MM" format, e.g. "21:30".
    pub time_hhmm: String,
    /// Target brightness (0..=100).
    pub brightness: u32,
    /// `None` applies to all displays; `Some(id)` applies to a specific display.
    pub monitor_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    IncreaseBrightness,
    DecreaseBrightness,
    SetBrightness,
    SwitchInputSource,
    ToggleLinkAll,
    PowerOff,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub id: String,
    /// Accelerator string understood by Tauri global-shortcut, e.g. "Ctrl+Alt+Up".
    pub accelerator: String,
    pub action: HotkeyAction,
    /// `None` targets all visible displays; `Some(id)` targets one display.
    pub monitor_id: Option<String>,
    /// Step size (for increase/decrease), target level (for set), or VCP input code (for switch).
    pub value: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub language: LanguageMode,
    pub tray_icon: TrayIconStyle,
    pub link_all_displays: bool,
    pub debounce_ms: u64,
    pub scroll_step: u32,
    pub taskbar_wheel_enabled: bool,
    pub autostart: bool,
    pub sdr_replaces_primary: bool,
    pub gamma_fallback_enabled: bool,
    pub osd: OsdConfig,
    pub idle_dimming: IdleDimmingConfig,
    pub monitors: HashMap<String, MonitorPreference>,
    pub time_adjustments: Vec<TimeAdjustmentRule>,
    pub hotkeys: Vec<HotkeyBinding>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: LanguageMode::System,
            tray_icon: TrayIconStyle::Default,
            link_all_displays: false,
            debounce_ms: 60,
            scroll_step: 5,
            taskbar_wheel_enabled: true,
            autostart: false,
            sdr_replaces_primary: true,
            gamma_fallback_enabled: false,
            osd: OsdConfig::default(),
            idle_dimming: IdleDimmingConfig::default(),
            monitors: HashMap::new(),
            time_adjustments: vec![
                TimeAdjustmentRule {
                    id: "default-day".to_string(),
                    enabled: false,
                    time_hhmm: "08:00".to_string(),
                    brightness: 80,
                    monitor_id: None,
                },
                TimeAdjustmentRule {
                    id: "default-night".to_string(),
                    enabled: false,
                    time_hhmm: "21:30".to_string(),
                    brightness: 30,
                    monitor_id: None,
                },
            ],
            hotkeys: vec![
                HotkeyBinding {
                    id: "default-up".to_string(),
                    accelerator: "Ctrl+Alt+Up".to_string(),
                    action: HotkeyAction::IncreaseBrightness,
                    monitor_id: None,
                    value: 10,
                },
                HotkeyBinding {
                    id: "default-down".to_string(),
                    accelerator: "Ctrl+Alt+Down".to_string(),
                    action: HotkeyAction::DecreaseBrightness,
                    monitor_id: None,
                    value: 10,
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_json_deserializes_with_m1_and_m2_defaults() {
        let legacy = r#"{"theme":"dark","debounce_ms":80,"scroll_step":4}"#;
        let cfg: AppConfig = serde_json::from_str(legacy).unwrap();
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.debounce_ms, 80);
        assert_eq!(cfg.scroll_step, 4);
        assert!(cfg.osd.enabled);
        assert!(cfg.osd.hide_in_fullscreen);
        assert_eq!(cfg.osd.position, OsdPosition::BottomCenter);
        assert!(cfg.sdr_replaces_primary);
        assert!(!cfg.gamma_fallback_enabled);
        assert_eq!(cfg.tray_icon, TrayIconStyle::Default);
        assert_eq!(cfg.language, LanguageMode::System);
    }

    #[test]
    fn m2_enums_serialize_with_expected_names() {
        assert_eq!(
            serde_json::to_string(&LanguageMode::ZhCn).unwrap(),
            "\"zh-CN\""
        );
        assert_eq!(
            serde_json::to_string(&LanguageMode::EnUs).unwrap(),
            "\"en-US\""
        );
        assert_eq!(
            serde_json::to_string(&LanguageMode::System).unwrap(),
            "\"system\""
        );
        assert_eq!(
            serde_json::to_string(&TrayIconStyle::AdaptiveSun).unwrap(),
            "\"adaptive_sun\""
        );
    }
}
