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
    /// HDR display controlled via Windows SDR content white level (`DisplayConfigSetDeviceInfo(-18)`).
    SdrWhiteLevel,
    /// Optional software dimming fallback via GDI `SetDeviceGammaRamp`.
    Gamma,
}

/// Normalized snapshot of a discovered physical display.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Stable hardware identifier (e.g. `ddc::display#del4226#...` or `wmi::...`).
    /// Safe for distinguishing multiple identical monitor models across reboots.
    pub id: String,
    /// Human-readable display name reported by CCD EDID / Dxva2 / WMI.
    pub name: String,
    /// Underlying primary control backend.
    pub backend: MonitorBackend,
    /// Normalized brightness in 0..=100.
    pub brightness: u32,
    /// Raw hardware minimum brightness (usually 0).
    pub min_brightness: u32,
    /// Raw hardware maximum brightness (usually 100).
    pub max_brightness: u32,
    /// Optional contrast (0..=100) if supported/readable via DDC/CI.
    pub contrast: Option<u32>,
    /// Raw hardware maximum contrast (default 100).
    pub max_contrast: u32,
    /// Optional audio volume (0..=100) if supported/readable via DDC/CI.
    pub volume: Option<u32>,
    /// Raw hardware maximum volume (default 100).
    pub max_volume: u32,
    /// Optional current input source masked VCP value (e.g. 0x0F=DP1, 0x11=HDMI1).
    pub input_source: Option<u32>,
    /// Discrete input source codes advertised in MCCS capabilities (`60(...)`).
    pub supported_inputs: Vec<u32>,
    /// Whether this monitor is the Windows primary display.
    pub is_primary: bool,
    /// Whether control succeeded on last probe.
    pub controllable: bool,
    /// Windows GDI device name (`\\.\DISPLAY1`), used for Gamma fallback and matching.
    pub gdi_device_name: Option<String>,
    /// Whether Windows reports HDR / Advanced Color support on this target.
    pub hdr_supported: bool,
    /// Whether HDR / Advanced Color is currently enabled in Windows.
    pub hdr_enabled: bool,
    /// Current Windows SDR content white level (0..=100%) when HDR is enabled.
    pub sdr_brightness: Option<u32>,
    /// CCD adapter LUID low part for SDR white-level writes.
    pub adapter_luid_low: Option<u32>,
    /// CCD adapter LUID high part for SDR white-level writes.
    pub adapter_luid_high: Option<i32>,
    /// CCD target ID for SDR white-level writes.
    pub target_id: Option<u32>,
}

/// Normalizes a raw VCP reading within `[min, max]` to `0..=100` (rounded).
pub fn normalize_vcp(current: u32, min: u32, max: u32) -> u32 {
    if max <= min {
        return current.min(100);
    }
    let clamped = current.clamp(min, max);
    let span = u64::from(max - min);
    let num = u64::from(clamped - min) * 100 + span / 2;
    (num / span).min(100) as u32
}

/// Scales a normalized `0..=100` percentage back to raw hardware units in `[min, max]`.
pub fn denormalize_vcp(pct: u32, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let clamped = u64::from(pct.min(100));
    let span = u64::from(max - min);
    min + ((clamped * span + 50) / 100) as u32
}

/// Masks MCCS VCP `0x60` input source replies to the significant low byte.
pub fn mask_input_source(raw: u32) -> u32 {
    raw & 0xFF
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_and_denormalize_non_100_range() {
        assert_eq!(normalize_vcp(128, 0, 255), 50);
        assert_eq!(denormalize_vcp(50, 0, 255), 128);
        assert_eq!(denormalize_vcp(100, 0, 65535), 65535);
        assert_eq!(normalize_vcp(32768, 0, 65535), 50);
        assert_eq!(normalize_vcp(42, 10, 10), 42);
        assert_eq!(denormalize_vcp(50, 10, 10), 10);
    }

    #[test]
    fn normalize_clamps_out_of_bounds_values() {
        assert_eq!(normalize_vcp(120, 0, 100), 100);
        assert_eq!(normalize_vcp(5, 10, 110), 0);
    }

    #[test]
    fn masks_input_source_to_low_byte() {
        assert_eq!(mask_input_source(0x0111), 0x11);
        assert_eq!(mask_input_source(0xFF0F), 0x0F);
        assert_eq!(mask_input_source(0x1B), 0x1B);
    }
}
