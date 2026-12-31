pub mod autostart;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub id: String,
    /// Accelerator string understood by Tauri global-shortcut, e.g. "Ctrl+Alt+Up".
    pub accelerator: String,
    pub action: HotkeyAction,
    /// `None` targets all displays; `Some(id)` targets one display.
    pub monitor_id: Option<String>,
    /// Step size (for increase/decrease), target level (for set), or VCP input code (for switch).
    pub value: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub link_all_displays: bool,
    pub debounce_ms: u64,
    pub scroll_step: u32,
    pub taskbar_wheel_enabled: bool,
    pub autostart: bool,
    pub idle_dimming: IdleDimmingConfig,
    pub monitors: HashMap<String, MonitorPreference>,
    pub time_adjustments: Vec<TimeAdjustmentRule>,
    pub hotkeys: Vec<HotkeyBinding>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            link_all_displays: false,
            debounce_ms: 60,
            scroll_step: 5,
            taskbar_wheel_enabled: true,
            autostart: false,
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
