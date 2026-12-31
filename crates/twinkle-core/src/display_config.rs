//! Windows `QueryDisplayConfig` metadata, EDID naming, stable IDs, and HDR SDR white-level API.
//!
//! Reads monitor names, device paths, HDR state, and current SDR white level via
//! documented CCD APIs (`DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL = 11`).
//! Writes SDR white level via undocumented packet type `-18` (`0xFFFFFFEE`),
//! matching Windows 11 Settings, Twinkle Tray v1.17+, `hdr-sundial`, and `brightless`.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

/// Normalized display target metadata sourced from `QueryDisplayConfig`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayTargetMeta {
    pub gdi_device_name: String,
    pub friendly_name: String,
    pub device_path: String,
    pub stable_id: String,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
    pub target_id: u32,
    pub is_internal: bool,
    pub hdr_supported: bool,
    pub hdr_enabled: bool,
    pub sdr_white_level_pct: Option<u32>,
}

/// Converts raw Windows SDR white level (`1000..=6000`, i.e. 80..=480 nits) to `0..=100%`.
pub fn sdr_raw_to_pct(raw: u32) -> u32 {
    let clamped = raw.clamp(1000, 6000);
    (((clamped - 1000) * 100) + 2500) / 5000
}

/// Converts `0..=100%` to raw Windows SDR white level (`1000..=6000`).
pub fn pct_to_sdr_raw(pct: u32) -> u32 {
    1000 + pct.min(100) * 50
}

/// Normalizes a Win32 `monitorDevicePath` into a stable identifier independent of `\\.\DISPLAYx`.
///
/// Strips leading `\\?\` and trailing interface GUID `#{...}`.
pub fn normalize_device_path_id(device_path: &str) -> Option<String> {
    let mut s = device_path.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped;
    }
    if let Some(guid_pos) = s.rfind("#{") {
        s = &s[..guid_pos];
    }
    let normalized = s.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Checks whether a WMI `InstanceName` (e.g. `DISPLAY\LGD05E5\4&12345&0&UID265988_0`)
/// refers to the same physical panel as a CCD `monitorDevicePath`
/// (e.g. `\\?\DISPLAY#LGD05E5#4&12345&0&UID265988#{e6f07b5f-...}`).
pub fn wmi_instance_matches_device_path(wmi_instance: &str, device_path: &str) -> bool {
    let Some(norm_path) = normalize_device_path_id(device_path) else {
        return false;
    };
    let mut wmi_norm = wmi_instance.trim().replace('\\', "#").to_ascii_lowercase();
    if let Some(idx) = wmi_norm.rfind('_') {
        if wmi_norm[idx + 1..].chars().all(|c| c.is_ascii_digit()) && idx + 1 < wmi_norm.len() {
            wmi_norm.truncate(idx);
        }
    }
    !wmi_norm.is_empty() && wmi_norm == norm_path
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::mem::size_of;
    use tracing::debug;
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo, GetDisplayConfigBufferSizes,
        QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};

    /// Undocumented CCD packet type (`0xFFFFFFEE`) used by Windows Display Settings to set SDR white level.
    const DISPLAYCONFIG_DEVICE_INFO_SET_SDR_WHITE_LEVEL: DISPLAYCONFIG_DEVICE_INFO_TYPE =
        DISPLAYCONFIG_DEVICE_INFO_TYPE(-18i32);

    #[repr(C)]
    struct DisplayConfigSetSdrWhiteLevel {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        sdr_white_level: u32,
        final_value: u8,
    }

    fn utf16_to_string(slice: &[u16]) -> String {
        let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        String::from_utf16_lossy(&slice[..len]).trim().to_string()
    }

    pub fn enumerate_display_targets() -> CoreResult<Vec<DisplayTargetMeta>> {
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = Vec::new();

        let mut last_err = None;
        for _ in 0..3 {
            let mut path_count = 0u32;
            let mut mode_count = 0u32;
            // SAFETY: Standard Win32 CCD query with valid out-pointers.
            let sz_err = unsafe {
                GetDisplayConfigBufferSizes(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut path_count,
                    &mut mode_count,
                )
            };
            if sz_err != ERROR_SUCCESS {
                last_err = Some(format!("GetDisplayConfigBufferSizes error {}", sz_err.0));
                break;
            }

            paths.resize(path_count as usize, DISPLAYCONFIG_PATH_INFO::default());
            modes.resize(mode_count as usize, DISPLAYCONFIG_MODE_INFO::default());

            // SAFETY: Buffer lengths match `path_count` and `mode_count`.
            let q_err = unsafe {
                QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut path_count,
                    paths.as_mut_ptr(),
                    &mut mode_count,
                    modes.as_mut_ptr(),
                    None,
                )
            };
            if q_err == ERROR_SUCCESS {
                paths.truncate(path_count as usize);
                last_err = None;
                break;
            }
            last_err = Some(format!("QueryDisplayConfig error {}", q_err.0));
        }

        if let Some(detail) = last_err {
            return Err(CoreError::Win32 {
                api: "QueryDisplayConfig",
                detail,
            });
        }

        let mut results = Vec::with_capacity(paths.len());
        for path in &paths {
            let mut source_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source_name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source_name.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source_name.header.adapterId = path.sourceInfo.adapterId;
            source_name.header.id = path.sourceInfo.id;

            let gdi_device_name =
                if unsafe { DisplayConfigGetDeviceInfo(&mut source_name.header) } == 0 {
                    utf16_to_string(&source_name.viewGdiDeviceName)
                } else {
                    String::new()
                };

            let mut target_name = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target_name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target_name.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target_name.header.adapterId = path.targetInfo.adapterId;
            target_name.header.id = path.targetInfo.id;

            let (friendly_name, device_path, edid_mfg, edid_prod, connector) =
                if unsafe { DisplayConfigGetDeviceInfo(&mut target_name.header) } == 0 {
                    (
                        utf16_to_string(&target_name.monitorFriendlyDeviceName),
                        utf16_to_string(&target_name.monitorDevicePath),
                        target_name.edidManufactureId,
                        target_name.edidProductCodeId,
                        target_name.connectorInstance,
                    )
                } else {
                    (String::new(), String::new(), 0, 0, path.targetInfo.id)
                };

            let mut adv = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
            adv.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
            adv.header.size = size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
            adv.header.adapterId = path.targetInfo.adapterId;
            adv.header.id = path.targetInfo.id;

            let (hdr_supported, hdr_enabled) =
                if unsafe { DisplayConfigGetDeviceInfo(&mut adv.header) } == 0 {
                    // Bit 0 = advancedColorSupported, Bit 1 = advancedColorEnabled
                    let bits = unsafe { adv.Anonymous.value };
                    ((bits & 0x1) != 0, (bits & 0x2) != 0)
                } else {
                    (false, false)
                };

            let sdr_white_level_pct = if hdr_enabled {
                let mut sdr = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
                sdr.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
                sdr.header.size = size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
                sdr.header.adapterId = path.targetInfo.adapterId;
                sdr.header.id = path.targetInfo.id;
                if unsafe { DisplayConfigGetDeviceInfo(&mut sdr.header) } == 0 {
                    Some(sdr_raw_to_pct(sdr.SDRWhiteLevel))
                } else {
                    None
                }
            } else {
                None
            };

            let tech = path.targetInfo.outputTechnology;
            let is_internal = tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED;

            let stable_id = normalize_device_path_id(&device_path).unwrap_or_else(|| {
                format!("edid_{edid_mfg:04x}_{edid_prod:04x}_{connector}")
            });

            debug!(
                "DisplayConfig target: gdi={} name='{}' stable_id={} internal={} hdr={}/{} sdr={:?}",
                gdi_device_name,
                friendly_name,
                stable_id,
                is_internal,
                hdr_supported,
                hdr_enabled,
                sdr_white_level_pct
            );

            results.push(DisplayTargetMeta {
                gdi_device_name,
                friendly_name,
                device_path,
                stable_id,
                adapter_luid_low: path.targetInfo.adapterId.LowPart,
                adapter_luid_high: path.targetInfo.adapterId.HighPart,
                target_id: path.targetInfo.id,
                is_internal,
                hdr_supported,
                hdr_enabled,
                sdr_white_level_pct,
            });
        }

        Ok(results)
    }

    pub fn set_sdr_white_level(
        adapter_luid_low: u32,
        adapter_luid_high: i32,
        target_id: u32,
        pct: u32,
    ) -> CoreResult<()> {
        let packet = DisplayConfigSetSdrWhiteLevel {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_SET_SDR_WHITE_LEVEL,
                size: size_of::<DisplayConfigSetSdrWhiteLevel>() as u32,
                adapterId: LUID {
                    LowPart: adapter_luid_low,
                    HighPart: adapter_luid_high,
                },
                id: target_id,
            },
            sdr_white_level: pct_to_sdr_raw(pct),
            final_value: 1,
        };

        // SAFETY: `packet` matches the ABI layout of `_DISPLAYCONFIG_SET_SDR_WHITE_LEVEL`.
        let status = unsafe { DisplayConfigSetDeviceInfo(&packet.header) };
        if status == 0 {
            Ok(())
        } else {
            Err(CoreError::Win32 {
                api: "DisplayConfigSetDeviceInfo(SET_SDR_WHITE_LEVEL)",
                detail: format!("returned status {status}"),
            })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn enumerate_display_targets() -> CoreResult<Vec<DisplayTargetMeta>> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn set_sdr_white_level(
        _adapter_luid_low: u32,
        _adapter_luid_high: i32,
        _target_id: u32,
        _pct: u32,
    ) -> CoreResult<()> {
        Err(CoreError::UnsupportedPlatform)
    }
}

pub use imp::{enumerate_display_targets, set_sdr_white_level};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdr_raw_and_pct_roundtrip_and_clamp() {
        assert_eq!(sdr_raw_to_pct(0), 0);
        assert_eq!(sdr_raw_to_pct(1000), 0);
        assert_eq!(sdr_raw_to_pct(3500), 50);
        assert_eq!(sdr_raw_to_pct(6000), 100);
        assert_eq!(sdr_raw_to_pct(9000), 100);

        assert_eq!(pct_to_sdr_raw(0), 1000);
        assert_eq!(pct_to_sdr_raw(50), 3500);
        assert_eq!(pct_to_sdr_raw(100), 6000);
        assert_eq!(pct_to_sdr_raw(150), 6000);

        for pct in (0..=100).step_by(5) {
            assert_eq!(sdr_raw_to_pct(pct_to_sdr_raw(pct)), pct);
        }
    }

    #[test]
    fn normalize_device_path_strips_prefix_and_guid() {
        let path = r"\\?\DISPLAY#DEL4226#5&2937b02c&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert_eq!(
            normalize_device_path_id(path).as_deref(),
            Some("display#del4226#5&2937b02c&0&uid4353")
        );
    }

    #[test]
    fn normalize_device_path_handles_empty_input() {
        assert_eq!(normalize_device_path_id(""), None);
        assert_eq!(normalize_device_path_id("   "), None);
    }

    #[test]
    fn wmi_instance_matches_ccd_device_path() {
        let wmi = r"DISPLAY\LGD05E5\4&12345abc&0&UID265988_0";
        let path = r"\\?\DISPLAY#LGD05E5#4&12345ABC&0&UID265988#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert!(wmi_instance_matches_device_path(wmi, path));
    }

    #[test]
    fn wmi_instance_does_not_match_different_display() {
        let wmi = r"DISPLAY\LGD05E5\4&12345abc&0&UID265988_0";
        let path = r"\\?\DISPLAY#DEL4226#5&99999&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert!(!wmi_instance_matches_device_path(wmi, path));
    }
}
