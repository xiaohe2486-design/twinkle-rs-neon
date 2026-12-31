use serde::{Deserialize, Serialize};

/// Standard MCCS VCP feature codes supported by twinkle-rs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VcpCode {
    /// Luminance / Brightness (0x10)
    Brightness,
    /// Contrast (0x12)
    Contrast,
    /// Input Source Select (0x60)
    InputSource,
    /// Audio Speaker Volume (0x62)
    Volume,
    /// Power Mode (0xD6: 0x01=On, 0x04=Off/Standby, 0x05=Hard Off)
    PowerMode,
    /// Arbitrary custom VCP feature code
    Custom(u8),
}

impl VcpCode {
    pub fn as_byte(self) -> u8 {
        match self {
            VcpCode::Brightness => 0x10,
            VcpCode::Contrast => 0x12,
            VcpCode::InputSource => 0x60,
            VcpCode::Volume => 0x62,
            VcpCode::PowerMode => 0xD6,
            VcpCode::Custom(b) => b,
        }
    }
}

/// Hardware control backend used to drive a display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorBackend {
    /// External display controlled over DDC/CI (Dxva2).
    DdcCi,
    /// Internal laptop panel controlled over WMI (WmiMonitorBrightness).
    Wmi,
}

/// Normalized snapshot of a discovered physical display.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Stable hardware identifier (e.g. `MONITOR\DELA123\...` or WMI `InstanceName`).
    /// Safe for distinguishing multiple identical monitor models.
    pub id: String,
    /// Human-readable display name reported by Windows / EDID / Dxva2.
    pub name: String,
    /// Underlying control backend.
    pub backend: MonitorBackend,
    /// Normalized brightness in 0..=100.
    pub brightness: u32,
    /// Raw hardware minimum brightness (usually 0).
    pub min_brightness: u32,
    /// Raw hardware maximum brightness (usually 100).
    pub max_brightness: u32,
    /// Optional contrast (0..=100) if readable via DDC/CI.
    pub contrast: Option<u32>,
    /// Optional audio volume (0..=100) if readable via DDC/CI.
    pub volume: Option<u32>,
    /// Optional current input source raw VCP value (e.g. 0x0F=DP1, 0x11=HDMI1).
    pub input_source: Option<u32>,
    /// Whether this monitor is the Windows primary display.
    pub is_primary: bool,
    /// Whether DDC/CI or WMI control succeeded on last probe.
    pub controllable: bool,
}

/// A VCP feature reading (current value and maximum supported value).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VcpValue {
    pub current: u32,
    pub max: u32,
}

/// Common MCCS input source presets for UI convenience.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputSourceOption {
    pub code: u32,
    pub label: &'static str,
}

pub const COMMON_INPUT_SOURCES: &[InputSourceOption] = &[
    InputSourceOption { code: 0x01, label: "VGA-1" },
    InputSourceOption { code: 0x03, label: "DVI-1" },
    InputSourceOption { code: 0x04, label: "DVI-2" },
    InputSourceOption { code: 0x0F, label: "DisplayPort-1" },
    InputSourceOption { code: 0x10, label: "DisplayPort-2" },
    InputSourceOption { code: 0x11, label: "HDMI-1" },
    InputSourceOption { code: 0x12, label: "HDMI-2" },
    InputSourceOption { code: 0x1B, label: "USB-C" },
];
