pub mod app_profiles;
pub mod autostart;
pub mod cli;
pub mod logging;
pub mod remap;
pub mod scheduler;
pub mod solar;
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
pub enum UiStyle {
    System,
    #[default]
    Win10,
    Win11,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelVcpFeatures {
    pub contrast: bool,
    pub volume: bool,
    pub input_source: bool,
    pub power_state: bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurvePoint {
    /// Logical slider percentage (`0..=100`).
    pub logical: u32,
    /// Mapped hardware percentage (`0..=100`).
    pub hardware: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleTrigger {
    #[default]
    FixedTime,
    Sunrise,
    Sunset,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SolarLocationConfig {
    pub latitude: f64,
    pub longitude: f64,
}

impl Default for SolarLocationConfig {
    fn default() -> Self {
        Self {
            latitude: 35.6762,
            longitude: 139.6503,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomVcpCode {
    pub id: String,
    pub name: String,
    pub code: u8,
    pub min_value: u32,
    pub max_value: u32,
    pub monitor_id: Option<String>,
}

impl Default for CustomVcpCode {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            code: 0x10,
            min_value: 0,
            max_value: 100,
            monitor_id: None,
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
    /// Optional multi-point calibration curve (empty = linear `min_remap..=max_remap`).
    pub calibration_curve: Vec<CurvePoint>,
    /// Optional per-monitor override for HDR SDR-white-level replacing primary slider.
    pub sdr_replaces_primary: Option<bool>,
    /// Optional per-monitor override for Gamma software dimming fallback.
    pub gamma_fallback: Option<bool>,
}

impl Default for MonitorPreference {
    fn default() -> Self {
        Self {
            custom_name: None,
            hidden: false,
            order: 0,
            min_remap: 0,
            max_remap: 100,
            calibration_curve: Vec::new(),
            sdr_replaces_primary: None,
            gamma_fallback: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TimeAdjustmentRule {
    pub id: String,
    pub enabled: bool,
    /// Trigger source: fixed local time, NOAA sunrise, or NOAA sunset.
    pub trigger: ScheduleTrigger,
    /// 24-hour local time in "HH:MM" format, e.g. "21:30" (used when `trigger == FixedTime`).
    pub time_hhmm: String,
    /// Signed offset in minutes (`-180..=180`) applied to sunrise/sunset trigger.
    pub solar_offset_minutes: i32,
    /// Target brightness (0..=100).
    pub brightness: u32,
    /// Smooth fade duration in seconds (`0..=600`; `0` = instant).
    pub transition_secs: u32,
    /// `None` applies to all displays; `Some(id)` applies to a specific display.
    pub monitor_id: Option<String>,
}

impl Default for TimeAdjustmentRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: false,
            trigger: ScheduleTrigger::FixedTime,
            time_hhmm: "08:00".to_string(),
            solar_offset_minutes: 0,
            brightness: 80,
            transition_secs: 0,
            monitor_id: None,
        }
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppProfileRule {
    pub id: String,
    pub enabled: bool,
    /// Process executable name (e.g. `"Code.exe"`) or path substring (case-insensitive).
    pub process_name: String,
    /// Target logical brightness (`0..=100`).
    pub brightness: u32,
    /// `None` applies to all visible displays; `Some(id)` applies to one display.
    pub monitor_id: Option<String>,
}

impl Default for AppProfileRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: true,
            process_name: String::new(),
            brightness: 50,
            monitor_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub ui_style: UiStyle,
    pub use_acrylic: bool,
    pub panel_vcp_features: PanelVcpFeatures,
    pub language: LanguageMode,
    pub tray_icon: TrayIconStyle,
    pub link_all_displays: bool,
    pub debounce_ms: u64,
    pub scroll_step: u32,
    pub taskbar_wheel_enabled: bool,
    pub autostart: bool,
    pub sdr_replaces_primary: bool,
    pub gamma_fallback_enabled: bool,
    pub safe_mode: bool,
    pub ddc_retries: u32,
    pub ddc_retry_delay_ms: u64,
    pub custom_vcp_codes: Vec<CustomVcpCode>,
    pub solar_location: SolarLocationConfig,
    pub app_profiles_restore_previous: bool,
    pub app_profiles: Vec<AppProfileRule>,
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
            ui_style: UiStyle::Win10,
            use_acrylic: true,
            panel_vcp_features: PanelVcpFeatures::default(),
            language: LanguageMode::System,
            tray_icon: TrayIconStyle::Default,
            link_all_displays: false,
            debounce_ms: 60,
            scroll_step: 5,
            taskbar_wheel_enabled: true,
            autostart: false,
            sdr_replaces_primary: true,
            gamma_fallback_enabled: false,
            safe_mode: false,
            ddc_retries: 3,
            ddc_retry_delay_ms: 45,
            custom_vcp_codes: Vec::new(),
            solar_location: SolarLocationConfig::default(),
            app_profiles_restore_previous: true,
            app_profiles: Vec::new(),
            osd: OsdConfig::default(),
            idle_dimming: IdleDimmingConfig::default(),
            monitors: HashMap::new(),
            time_adjustments: vec![
                TimeAdjustmentRule {
                    id: "default-day".to_string(),
                    enabled: false,
                    trigger: ScheduleTrigger::FixedTime,
                    time_hhmm: "08:00".to_string(),
                    solar_offset_minutes: 0,
                    brightness: 80,
                    transition_secs: 0,
                    monitor_id: None,
                },
                TimeAdjustmentRule {
                    id: "default-night".to_string(),
                    enabled: false,
                    trigger: ScheduleTrigger::FixedTime,
                    time_hhmm: "21:30".to_string(),
                    solar_offset_minutes: 0,
                    brightness: 30,
                    transition_secs: 0,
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
    fn legacy_config_json_deserializes_with_m1_m2_m3_and_m4_defaults() {
        let legacy = r#"{
            "theme":"dark",
            "debounce_ms":80,
            "scroll_step":4,
            "monitors":{"m1":{"custom_name":"Desk","hidden":false,"order":0,"min_remap":10,"max_remap":90}},
            "time_adjustments":[{"id":"r1","enabled":true,"time_hhmm":"21:00","brightness":25,"monitor_id":null}]
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy).unwrap();
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.ui_style, UiStyle::Win10);
        assert!(cfg.use_acrylic);
        assert_eq!(cfg.panel_vcp_features, PanelVcpFeatures::default());
        assert_eq!(cfg.debounce_ms, 80);
        assert_eq!(cfg.scroll_step, 4);
        assert!(cfg.osd.enabled);
        assert!(cfg.osd.hide_in_fullscreen);
        assert_eq!(cfg.osd.position, OsdPosition::BottomCenter);
        assert!(cfg.sdr_replaces_primary);
        assert!(!cfg.gamma_fallback_enabled);
        assert_eq!(cfg.tray_icon, TrayIconStyle::Default);
        assert_eq!(cfg.language, LanguageMode::System);
        assert!(!cfg.safe_mode);
        assert_eq!(cfg.ddc_retries, 3);
        assert_eq!(cfg.ddc_retry_delay_ms, 45);
        assert!(cfg.custom_vcp_codes.is_empty());
        assert!((cfg.solar_location.latitude - 35.6762).abs() < 1e-4);
        assert!(cfg.app_profiles_restore_previous);
        assert!(cfg.app_profiles.is_empty());
        let pref = cfg.monitors.get("m1").unwrap();
        assert!(pref.calibration_curve.is_empty());
        assert_eq!(pref.sdr_replaces_primary, None);
        assert_eq!(pref.gamma_fallback, None);
        assert_eq!(cfg.time_adjustments[0].trigger, ScheduleTrigger::FixedTime);
        assert_eq!(cfg.time_adjustments[0].solar_offset_minutes, 0);
        assert_eq!(cfg.time_adjustments[0].transition_secs, 0);
    }

    #[test]
    fn m2_and_m3_enums_serialize_with_expected_names() {
        assert_eq!(serde_json::to_string(&UiStyle::System).unwrap(), "\"system\"");
        assert_eq!(serde_json::to_string(&UiStyle::Win10).unwrap(), "\"win10\"");
        assert_eq!(serde_json::to_string(&UiStyle::Win11).unwrap(), "\"win11\"");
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
        assert_eq!(
            serde_json::to_string(&ScheduleTrigger::Sunrise).unwrap(),
            "\"sunrise\""
        );
        assert_eq!(
            serde_json::to_string(&ScheduleTrigger::FixedTime).unwrap(),
            "\"fixed_time\""
        );
    }
}
