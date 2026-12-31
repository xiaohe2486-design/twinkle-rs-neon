//! Safe RAII wrapper around Windows Dxva2 DDC/CI monitor APIs.
//!
//! All `PHYSICAL_MONITOR` handles acquired via `GetPhysicalMonitorsFromHMONITOR`
//! are owned by [`PhysicalMonitorGroup`], which guarantees `DestroyPhysicalMonitors`
//! is invoked in `Drop` even on early returns or panics.

use crate::error::{CoreError, CoreResult};
use crate::monitor::{MonitorInfo, VcpCode, VcpValue};

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::monitor::MonitorBackend;
    use std::mem::size_of;
    use std::thread;
    use std::time::Duration;
    use tracing::{debug, warn};
    use windows::core::PCWSTR;
    use windows::Win32::Devices::Display::{
        CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitors,
        GetCapabilitiesStringLength, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, SetVCPFeature,
        MC_VCP_CODE_TYPE, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
        MONITORINFO, MONITORINFOEXW,
    };

    const MONITORINFOF_PRIMARY: u32 = 1;
    const DDC_RETRIES: usize = 3;
    const DDC_RETRY_DELAY_MS: u64 = 45;

    /// RAII guard for a slice of `PHYSICAL_MONITOR` handles obtained from an `HMONITOR`.
    pub struct PhysicalMonitorGroup {
        monitors: Vec<PHYSICAL_MONITOR>,
    }

    impl PhysicalMonitorGroup {
        pub fn from_hmonitor(hmonitor: HMONITOR) -> CoreResult<Self> {
            let mut count: u32 = 0;
            // SAFETY: `hmonitor` is a valid monitor handle yielded by `EnumDisplayMonitors`.
            unsafe {
                GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count).map_err(|e| {
                    CoreError::Win32 {
                        api: "GetNumberOfPhysicalMonitorsFromHMONITOR",
                        detail: e.to_string(),
                    }
                })?;
            }

            if count == 0 {
                return Ok(Self {
                    monitors: Vec::new(),
                });
            }

            let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
            // SAFETY: `monitors` has length `count` as required by the Win32 contract.
            unsafe {
                GetPhysicalMonitorsFromHMONITOR(hmonitor, &mut monitors).map_err(|e| {
                    CoreError::Win32 {
                        api: "GetPhysicalMonitorsFromHMONITOR",
                        detail: e.to_string(),
                    }
                })?;
            }

            Ok(Self { monitors })
        }

        pub fn as_slice(&self) -> &[PHYSICAL_MONITOR] {
            &self.monitors
        }
    }

    impl Drop for PhysicalMonitorGroup {
        fn drop(&mut self) {
            if !self.monitors.is_empty() {
                // SAFETY: `self.monitors` was populated by `GetPhysicalMonitorsFromHMONITOR`
                // and has not been destroyed yet.
                if let Err(e) = unsafe { DestroyPhysicalMonitors(&self.monitors) } {
                    warn!("DestroyPhysicalMonitors failed: {e}");
                }
            }
        }
    }

    struct RawDisplay {
        hmonitor: HMONITOR,
        device_name: String,
        hardware_id: String,
        friendly_name: String,
        is_primary: bool,
    }

    fn utf16_to_string(slice: &[u16]) -> String {
        let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        String::from_utf16_lossy(&slice[..len]).trim().to_string()
    }

    unsafe extern "system" fn enum_monitor_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<RawDisplay>);

        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

        if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO)
            .as_bool()
        {
            let device_name = utf16_to_string(&info.szDevice);
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

            let mut dd = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };

            let (hardware_id, friendly_name) =
                if EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut dd, 0).as_bool() {
                    let dev_id = utf16_to_string(&dd.DeviceID);
                    let dev_str = utf16_to_string(&dd.DeviceString);
                    (
                        if dev_id.is_empty() {
                            device_name.clone()
                        } else {
                            dev_id
                        },
                        if dev_str.is_empty() {
                            device_name.clone()
                        } else {
                            dev_str
                        },
                    )
                } else {
                    (device_name.clone(), device_name.clone())
                };

            list.push(RawDisplay {
                hmonitor,
                device_name,
                hardware_id,
                friendly_name,
                is_primary,
            });
        }

        BOOL(1)
    }

    fn enumerate_raw_displays() -> CoreResult<Vec<RawDisplay>> {
        let mut displays: Vec<RawDisplay> = Vec::new();
        // SAFETY: `displays` lives for the entire synchronous duration of `EnumDisplayMonitors`.
        let ok = unsafe {
            EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitor_proc),
                LPARAM(&mut displays as *mut Vec<RawDisplay> as isize),
            )
        };

        if !ok.as_bool() {
            return Err(CoreError::Win32 {
                api: "EnumDisplayMonitors",
                detail: "enumeration returned FALSE".into(),
            });
        }
        Ok(displays)
    }

    fn read_vcp_with_retry(pm: &PHYSICAL_MONITOR, code: u8) -> Option<VcpValue> {
        let handle = pm.hPhysicalMonitor;
        for attempt in 0..DDC_RETRIES {
            let mut vcp_type = MC_VCP_CODE_TYPE::default();
            let mut current: u32 = 0;
            let mut max: u32 = 0;

            // SAFETY: `handle` is a valid handle owned by `PhysicalMonitorGroup`.
            let res = unsafe {
                GetVCPFeatureAndVCPFeatureReply(
                    handle,
                    code,
                    Some(&mut vcp_type as *mut MC_VCP_CODE_TYPE),
                    &mut current as *mut u32,
                    Some(&mut max as *mut u32),
                )
            };

            if res != 0 {
                return Some(VcpValue { current, max });
            }

            if attempt + 1 < DDC_RETRIES {
                thread::sleep(Duration::from_millis(DDC_RETRY_DELAY_MS));
            }
        }
        None
    }

    fn write_vcp_with_retry(pm: &PHYSICAL_MONITOR, code: u8, value: u32) -> bool {
        let handle = pm.hPhysicalMonitor;
        for attempt in 0..DDC_RETRIES {
            // SAFETY: `handle` is a valid handle owned by `PhysicalMonitorGroup`.
            let res = unsafe { SetVCPFeature(handle, code, value) };
            if res != 0 {
                return true;
            }
            if attempt + 1 < DDC_RETRIES {
                thread::sleep(Duration::from_millis(DDC_RETRY_DELAY_MS));
            }
        }
        false
    }

    fn make_unique_id(base_hw_id: &str, device_name: &str, sub_index: usize) -> String {
        if sub_index == 0 {
            format!("ddc::{base_hw_id}::{device_name}")
        } else {
            format!("ddc::{base_hw_id}::{device_name}#{sub_index}")
        }
    }

    /// Enumerates all external DDC/CI-capable displays and reads their initial VCP state.
    pub fn enumerate_ddc_monitors() -> CoreResult<Vec<MonitorInfo>> {
        let raw_displays = enumerate_raw_displays()?;
        let mut results = Vec::new();

        for raw in raw_displays {
            let group = match PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) {
                Ok(g) => g,
                Err(e) => {
                    debug!(
                        "Skipping HMONITOR for {} (no physical monitors): {}",
                        raw.device_name, e
                    );
                    continue;
                }
            };

            for (idx, pm) in group.as_slice().iter().enumerate() {
                let id = make_unique_id(&raw.hardware_id, &raw.device_name, idx);
                // Copy field from packed PHYSICAL_MONITOR struct before taking a slice reference.
                let desc_buf = pm.szPhysicalMonitorDescription;
                let dxva_desc = utf16_to_string(&desc_buf);
                let name = if !dxva_desc.is_empty()
                    && dxva_desc != "Generic PnP Monitor"
                    && dxva_desc != "Generic Non-PnP Monitor"
                {
                    dxva_desc
                } else {
                    raw.friendly_name.clone()
                };

                // Probe brightness VCP 0x10; if unreadable, display likely doesn't support DDC/CI
                // (or is an internal laptop panel handled by WMI).
                let Some(brightness_vcp) =
                    read_vcp_with_retry(pm, VcpCode::Brightness.as_byte())
                else {
                    debug!("Monitor {} does not respond to DDC/CI VCP 0x10", id);
                    continue;
                };

                let max_b = brightness_vcp.max.max(1);
                let norm_b = ((brightness_vcp.current.min(max_b) * 100) / max_b).min(100);

                let contrast = read_vcp_with_retry(pm, VcpCode::Contrast.as_byte())
                    .map(|v| (v.current * 100) / v.max.max(1));
                let volume = read_vcp_with_retry(pm, VcpCode::Volume.as_byte())
                    .map(|v| (v.current * 100) / v.max.max(1));
                let input_source =
                    read_vcp_with_retry(pm, VcpCode::InputSource.as_byte()).map(|v| v.current);

                results.push(MonitorInfo {
                    id,
                    name,
                    backend: MonitorBackend::DdcCi,
                    brightness: norm_b,
                    min_brightness: 0,
                    max_brightness: max_b,
                    contrast,
                    volume,
                    input_source,
                    is_primary: raw.is_primary,
                    controllable: true,
                });
            }
        }

        Ok(results)
    }

    /// Reads a VCP code from a specific DDC/CI monitor identified by `monitor_id`.
    pub fn get_vcp_feature(monitor_id: &str, code: VcpCode) -> CoreResult<VcpValue> {
        let raw_displays = enumerate_raw_displays()?;
        for raw in raw_displays {
            let Ok(group) = PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) else {
                continue;
            };
            for (idx, pm) in group.as_slice().iter().enumerate() {
                if make_unique_id(&raw.hardware_id, &raw.device_name, idx) == monitor_id {
                    return read_vcp_with_retry(pm, code.as_byte()).ok_or_else(|| {
                        CoreError::DdcFailed {
                            op: "GetVCPFeatureAndVCPFeatureReply",
                            monitor_id: monitor_id.to_string(),
                            detail: format!("VCP 0x{:02X} returned 0 after retries", code.as_byte()),
                        }
                    });
                }
            }
        }
        Err(CoreError::MonitorNotFound(monitor_id.to_string()))
    }

    /// Sets a VCP code on a specific DDC/CI monitor identified by `monitor_id`.
    pub fn set_vcp_feature(monitor_id: &str, code: VcpCode, value: u32) -> CoreResult<()> {
        let raw_displays = enumerate_raw_displays()?;
        for raw in raw_displays {
            let Ok(group) = PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) else {
                continue;
            };
            for (idx, pm) in group.as_slice().iter().enumerate() {
                if make_unique_id(&raw.hardware_id, &raw.device_name, idx) == monitor_id {
                    if write_vcp_with_retry(pm, code.as_byte(), value) {
                        return Ok(());
                    }
                    return Err(CoreError::DdcFailed {
                        op: "SetVCPFeature",
                        monitor_id: monitor_id.to_string(),
                        detail: format!(
                            "VCP 0x{:02X} = {} failed after retries",
                            code.as_byte(),
                            value
                        ),
                    });
                }
            }
        }
        Err(CoreError::MonitorNotFound(monitor_id.to_string()))
    }

    fn read_capabilities_with_retry(pm: &PHYSICAL_MONITOR) -> Option<String> {
        let handle = pm.hPhysicalMonitor;
        for attempt in 0..DDC_RETRIES {
            let mut len: u32 = 0;
            // SAFETY: `handle` is a valid handle owned by `PhysicalMonitorGroup`.
            let len_ok = unsafe { GetCapabilitiesStringLength(handle, &mut len) };
            if len_ok != 0 && len > 0 {
                let mut buf = vec![0u8; len as usize];
                // SAFETY: `buf` has exact byte capacity reported by `GetCapabilitiesStringLength`.
                let cap_ok =
                    unsafe { CapabilitiesRequestAndCapabilitiesReply(handle, &mut buf) };
                if cap_ok != 0 {
                    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                    let s = String::from_utf8_lossy(&buf[..end]).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }

            if attempt + 1 < DDC_RETRIES {
                thread::sleep(Duration::from_millis(DDC_RETRY_DELAY_MS));
            }
        }
        None
    }

    /// Reads the raw MCCS capabilities string from a specific DDC/CI monitor.
    pub fn get_capabilities_string(monitor_id: &str) -> CoreResult<String> {
        let raw_displays = enumerate_raw_displays()?;
        for raw in raw_displays {
            let Ok(group) = PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) else {
                continue;
            };
            for (idx, pm) in group.as_slice().iter().enumerate() {
                if make_unique_id(&raw.hardware_id, &raw.device_name, idx) == monitor_id {
                    return read_capabilities_with_retry(pm).ok_or_else(|| {
                        CoreError::DdcFailed {
                            op: "CapabilitiesRequestAndCapabilitiesReply",
                            monitor_id: monitor_id.to_string(),
                            detail: "capabilities reply unavailable after retries".into(),
                        }
                    });
                }
            }
        }
        Err(CoreError::MonitorNotFound(monitor_id.to_string()))
    }

    /// Reads a raw VCP feature value by numeric MCCS code.
    pub fn probe_vcp_raw(monitor_id: &str, code: u8) -> CoreResult<VcpValue> {
        get_vcp_feature(monitor_id, VcpCode::Custom(code))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn enumerate_ddc_monitors() -> CoreResult<Vec<MonitorInfo>> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn get_vcp_feature(_monitor_id: &str, _code: VcpCode) -> CoreResult<VcpValue> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn set_vcp_feature(_monitor_id: &str, _code: VcpCode, _value: u32) -> CoreResult<()> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn get_capabilities_string(_monitor_id: &str) -> CoreResult<String> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn probe_vcp_raw(_monitor_id: &str, _code: u8) -> CoreResult<VcpValue> {
        Err(CoreError::UnsupportedPlatform)
    }
}

pub use imp::{
    enumerate_ddc_monitors, get_capabilities_string, get_vcp_feature, probe_vcp_raw,
    set_vcp_feature,
};
