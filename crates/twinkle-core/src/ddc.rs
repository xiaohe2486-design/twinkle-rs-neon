//! Safe RAII wrapper around Windows Dxva2 DDC/CI monitor APIs.
//!
//! Features:
//! - Owned `PHYSICAL_MONITOR` handles guaranteed to invoke `DestroyPhysicalMonitors` on drop.
//! - Per-monitor handle caching to avoid re-enumerating all displays on every brightness write.
//! - Automatic cache eviction + single re-acquire retry when a handle goes stale.
//! - MCCS capabilities-aware probing (avoids pointless retries on unsupported VCP codes).
//! - DisplayConfig stable IDs, WMI deduplication, HDR SDR white-level, and optional Gamma fallback.

use crate::display_config::DisplayTargetMeta;
use crate::error::{CoreError, CoreResult};
use crate::monitor::{MonitorInfo, VcpCode, VcpValue};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

static DDC_RETRIES: AtomicU32 = AtomicU32::new(3);
static DDC_RETRY_DELAY_MS: AtomicU64 = AtomicU64::new(45);

/// Configures runtime DDC/CI retry count (`1..=6`) and inter-retry delay (`15..=200` ms).
pub fn set_ddc_timing(retries: u32, retry_delay_ms: u64) {
    DDC_RETRIES.store(retries.clamp(1, 6), Ordering::Relaxed);
    DDC_RETRY_DELAY_MS.store(retry_delay_ms.clamp(15, 200), Ordering::Relaxed);
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::capabilities::MonitorCapabilities;
    use crate::display_config::wmi_instance_matches_device_path;
    use crate::monitor::{mask_input_source, normalize_vcp, MonitorBackend};
    use std::mem::size_of;
    use std::sync::{Arc, Mutex, OnceLock};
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

    /// Single owned `PHYSICAL_MONITOR` handle destroyed safely via `DestroyPhysicalMonitors`.
    struct OwnedPhysicalMonitor(PHYSICAL_MONITOR);

    // SAFETY: Win32 physical monitor handles are opaque kernel/driver handles guarded by a `Mutex`.
    unsafe impl Send for OwnedPhysicalMonitor {}

    impl OwnedPhysicalMonitor {
        fn inner(&self) -> &PHYSICAL_MONITOR {
            &self.0
        }
    }

    impl Drop for OwnedPhysicalMonitor {
        fn drop(&mut self) {
            // SAFETY: Owned uniquely by this wrapper and destroyed exactly once.
            if let Err(e) = unsafe { DestroyPhysicalMonitors(&[self.0]) } {
                warn!("DestroyPhysicalMonitors failed: {e}");
            }
        }
    }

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

        /// Transfers ownership of all handles into individual `OwnedPhysicalMonitor` guards.
        /// Clears `self.monitors` so `Drop` on the group does not double-destroy handles.
        fn into_owned_monitors(mut self) -> Vec<OwnedPhysicalMonitor> {
            std::mem::take(&mut self.monitors)
                .into_iter()
                .map(OwnedPhysicalMonitor)
                .collect()
        }
    }

    impl Drop for PhysicalMonitorGroup {
        fn drop(&mut self) {
            if !self.monitors.is_empty() {
                // SAFETY: `self.monitors` was populated by `GetPhysicalMonitorsFromHMONITOR`
                // and has not been transferred or destroyed yet.
                if let Err(e) = unsafe { DestroyPhysicalMonitors(&self.monitors) } {
                    warn!("DestroyPhysicalMonitors failed: {e}");
                }
            }
        }
    }

    type HandleCache = HashMap<String, Arc<Mutex<OwnedPhysicalMonitor>>>;

    fn handle_cache() -> &'static Mutex<HandleCache> {
        static CACHE: OnceLock<Mutex<HandleCache>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    /// Drops all cached `PHYSICAL_MONITOR` handles (called before full re-enumeration).
    pub fn invalidate_handle_cache() {
        if let Ok(mut cache) = handle_cache().lock() {
            cache.clear();
        }
    }

    fn cache_insert(id: String, owned: OwnedPhysicalMonitor) -> Arc<Mutex<OwnedPhysicalMonitor>> {
        let arc = Arc::new(Mutex::new(owned));
        if let Ok(mut cache) = handle_cache().lock() {
            cache.insert(id, Arc::clone(&arc));
        }
        arc
    }

    fn cache_get(id: &str) -> Option<Arc<Mutex<OwnedPhysicalMonitor>>> {
        handle_cache().lock().ok()?.get(id).cloned()
    }

    fn cache_remove(id: &str) {
        if let Ok(mut cache) = handle_cache().lock() {
            cache.remove(id);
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

    /// Returns the GDI device name (e.g. `\\.\DISPLAY1`) of the current primary display.
    pub fn primary_gdi_device_name() -> Option<String> {
        enumerate_raw_displays()
            .ok()?
            .into_iter()
            .find(|d| d.is_primary)
            .map(|d| d.device_name)
    }

    fn read_vcp_with_retry(pm: &PHYSICAL_MONITOR, code: u8) -> Option<VcpValue> {
        let handle = pm.hPhysicalMonitor;
        let retries = DDC_RETRIES.load(Ordering::Relaxed).clamp(1, 6) as usize;
        let delay = Duration::from_millis(DDC_RETRY_DELAY_MS.load(Ordering::Relaxed).clamp(15, 200));
        for attempt in 0..retries {
            let mut vcp_type = MC_VCP_CODE_TYPE::default();
            let mut current: u32 = 0;
            let mut max: u32 = 0;

            // SAFETY: `handle` is valid for the lifetime of the enclosing guard.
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

            if attempt + 1 < retries {
                thread::sleep(delay);
            }
        }
        None
    }

    fn write_vcp_with_retry(pm: &PHYSICAL_MONITOR, code: u8, value: u32) -> bool {
        let handle = pm.hPhysicalMonitor;
        let retries = DDC_RETRIES.load(Ordering::Relaxed).clamp(1, 6) as usize;
        let delay = Duration::from_millis(DDC_RETRY_DELAY_MS.load(Ordering::Relaxed).clamp(15, 200));
        for attempt in 0..retries {
            // SAFETY: `handle` is valid for the lifetime of the enclosing guard.
            let res = unsafe { SetVCPFeature(handle, code, value) };
            if res != 0 {
                return true;
            }
            if attempt + 1 < retries {
                thread::sleep(delay);
            }
        }
        false
    }

    fn read_capabilities_with_retry(pm: &PHYSICAL_MONITOR) -> Option<String> {
        let handle = pm.hPhysicalMonitor;
        let retries = DDC_RETRIES.load(Ordering::Relaxed).clamp(1, 6) as usize;
        let delay = Duration::from_millis(DDC_RETRY_DELAY_MS.load(Ordering::Relaxed).clamp(15, 200));
        for attempt in 0..retries {
            let mut len: u32 = 0;
            // SAFETY: `handle` is valid for the lifetime of the enclosing guard.
            let len_ok = unsafe { GetCapabilitiesStringLength(handle, &mut len) };
            if len_ok != 0 && len > 0 {
                let mut buf = vec![0u8; len as usize];
                // SAFETY: `buf` has exact byte capacity reported by `GetCapabilitiesStringLength`.
                let cap_ok = unsafe { CapabilitiesRequestAndCapabilitiesReply(handle, &mut buf) };
                if cap_ok != 0 {
                    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                    let s = String::from_utf8_lossy(&buf[..end]).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }

            if attempt + 1 < retries {
                thread::sleep(delay);
            }
        }
        None
    }

    fn make_stable_id(
        target: Option<&DisplayTargetMeta>,
        base_hw_id: &str,
        device_name: &str,
        sub_index: usize,
    ) -> String {
        let base = if let Some(t) = target {
            t.stable_id.clone()
        } else if !base_hw_id.is_empty() {
            base_hw_id.to_ascii_lowercase()
        } else {
            device_name.to_ascii_lowercase()
        };

        if sub_index == 0 {
            format!("ddc::{base}")
        } else {
            format!("ddc::{base}#{sub_index}")
        }
    }

    fn find_target<'a>(
        targets: &'a [DisplayTargetMeta],
        gdi_device_name: &str,
    ) -> Option<&'a DisplayTargetMeta> {
        targets
            .iter()
            .find(|t| t.gdi_device_name.eq_ignore_ascii_case(gdi_device_name))
    }

    fn acquire_and_cache_handle(monitor_id: &str) -> CoreResult<Arc<Mutex<OwnedPhysicalMonitor>>> {
        let targets = crate::display_config::enumerate_display_targets().unwrap_or_default();
        let raw_displays = enumerate_raw_displays()?;

        for raw in raw_displays {
            let target = find_target(&targets, &raw.device_name);
            let Ok(group) = PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) else {
                continue;
            };
            for (idx, owned) in group.into_owned_monitors().into_iter().enumerate() {
                let candidate_id = make_stable_id(target, &raw.hardware_id, &raw.device_name, idx);
                if candidate_id == monitor_id {
                    return Ok(cache_insert(candidate_id, owned));
                }
            }
        }
        Err(CoreError::MonitorNotFound(monitor_id.to_string()))
    }

    /// Enumerates external DDC/CI displays (plus HDR SDR-only and optional Gamma fallbacks),
    /// deduplicating internal laptop panels already controlled via WMI.
    pub fn enumerate_ddc_monitors(
        targets: &[DisplayTargetMeta],
        wmi_instances: &[String],
        enable_gamma_fallback: bool,
        gamma_overrides: &HashMap<String, bool>,
        safe_mode: bool,
    ) -> CoreResult<Vec<MonitorInfo>> {
        invalidate_handle_cache();
        let raw_displays = enumerate_raw_displays()?;
        let mut results = Vec::new();

        let gamma_for = |t: &DisplayTargetMeta| -> bool {
            gamma_overrides
                .get(&format!("gamma::{}", t.stable_id))
                .or_else(|| gamma_overrides.get(&format!("ddc::{}", t.stable_id)))
                .copied()
                .unwrap_or(enable_gamma_fallback)
        };

        for raw in raw_displays {
            let target = find_target(targets, &raw.device_name);

            // Skip internal laptop panel when WMI already owns it.
            if let Some(t) = target {
                if t.is_internal
                    && wmi_instances
                        .iter()
                        .any(|w| wmi_instance_matches_device_path(w, &t.device_path))
                {
                    debug!(
                        "Skipping DDC probe for internal WMI-owned panel {} ({})",
                        t.friendly_name, raw.device_name
                    );
                    continue;
                }
            }

            let group = match PhysicalMonitorGroup::from_hmonitor(raw.hmonitor) {
                Ok(g) => g,
                Err(e) => {
                    debug!(
                        "Skipping HMONITOR for {} (no physical monitors): {}",
                        raw.device_name, e
                    );
                    if let Some(t) = target {
                        if let Some(fb) = make_fallback_monitor(t, raw.is_primary, gamma_for(t)) {
                            results.push(fb);
                        }
                    }
                    continue;
                }
            };

            let owned_list = group.into_owned_monitors();
            for (idx, owned) in owned_list.into_iter().enumerate() {
                let id = make_stable_id(target, &raw.hardware_id, &raw.device_name, idx);
                let pm = owned.inner();

                // Copy field from packed PHYSICAL_MONITOR struct before slicing.
                let desc_buf = pm.szPhysicalMonitorDescription;
                let dxva_desc = utf16_to_string(&desc_buf);
                let name = target
                    .map(|t| t.friendly_name.trim())
                    .filter(|n| !n.is_empty())
                    .map(ToString::to_string)
                    .or_else(|| {
                        if !dxva_desc.is_empty()
                            && dxva_desc != "Generic PnP Monitor"
                            && dxva_desc != "Generic Non-PnP Monitor"
                        {
                            Some(dxva_desc)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| raw.friendly_name.clone());

                // Probe brightness VCP 0x10; if unavailable, fall back to HDR SDR or Gamma.
                let Some(brightness_vcp) = read_vcp_with_retry(pm, VcpCode::Brightness.as_byte())
                else {
                    debug!("Monitor {} does not respond to DDC/CI VCP 0x10", id);
                    if let Some(t) = target {
                        if let Some(fb) = make_fallback_monitor(t, raw.is_primary, gamma_for(t)) {
                            results.push(fb);
                        }
                    }
                    continue;
                };

                let max_b = brightness_vcp.max.max(1);
                let norm_b = normalize_vcp(brightness_vcp.current, 0, max_b);

                let (contrast, max_contrast, volume, max_volume, input_source, supported_inputs) =
                    if safe_mode {
                        debug!("Safe Mode active: probing VCP 0x10 only for {id}");
                        (None, 100, None, 100, None, Vec::new())
                    } else {
                        // Best-effort MCCS capabilities parse to avoid pointless retries on unsupported VCPs.
                        let caps = read_capabilities_with_retry(pm)
                            .map(|raw_caps| MonitorCapabilities::parse(&raw_caps));
                        let has_vcp_list = caps.as_ref().is_some_and(|c| !c.vcp_features.is_empty());

                        let should_probe = |code: u8| -> bool {
                            if has_vcp_list {
                                caps.as_ref().is_some_and(|c| c.supports_vcp(code))
                            } else {
                                true
                            }
                        };

                        let (contrast, max_contrast) = if should_probe(VcpCode::Contrast.as_byte()) {
                            read_vcp_with_retry(pm, VcpCode::Contrast.as_byte())
                                .map(|v| {
                                    let m = v.max.max(1);
                                    (Some(normalize_vcp(v.current, 0, m)), m)
                                })
                                .unwrap_or((None, 100))
                        } else {
                            (None, 100)
                        };

                        let (volume, max_volume) = if should_probe(VcpCode::Volume.as_byte()) {
                            read_vcp_with_retry(pm, VcpCode::Volume.as_byte())
                                .map(|v| {
                                    let m = v.max.max(1);
                                    (Some(normalize_vcp(v.current, 0, m)), m)
                                })
                                .unwrap_or((None, 100))
                        } else {
                            (None, 100)
                        };

                        let input_source = if should_probe(VcpCode::InputSource.as_byte()) {
                            read_vcp_with_retry(pm, VcpCode::InputSource.as_byte())
                                .map(|v| mask_input_source(v.current))
                        } else {
                            None
                        };

                        let supported_inputs = caps
                            .as_ref()
                            .map(MonitorCapabilities::input_sources)
                            .unwrap_or_default();

                        (
                            contrast,
                            max_contrast,
                            volume,
                            max_volume,
                            input_source,
                            supported_inputs,
                        )
                    };

                cache_insert(id.clone(), owned);

                results.push(MonitorInfo {
                    id,
                    name,
                    backend: MonitorBackend::DdcCi,
                    brightness: norm_b,
                    min_brightness: 0,
                    max_brightness: max_b,
                    contrast,
                    max_contrast,
                    volume,
                    max_volume,
                    input_source,
                    supported_inputs,
                    is_primary: raw.is_primary,
                    controllable: true,
                    gdi_device_name: Some(raw.device_name.clone()),
                    hdr_supported: target.is_some_and(|t| t.hdr_supported),
                    hdr_enabled: target.is_some_and(|t| t.hdr_enabled),
                    sdr_brightness: target.and_then(|t| t.sdr_white_level_pct),
                    adapter_luid_low: target.map(|t| t.adapter_luid_low),
                    adapter_luid_high: target.map(|t| t.adapter_luid_high),
                    target_id: target.map(|t| t.target_id),
                });
            }
        }

        Ok(results)
    }

    fn make_fallback_monitor(
        t: &DisplayTargetMeta,
        is_primary: bool,
        enable_gamma_fallback: bool,
    ) -> Option<MonitorInfo> {
        let name = if t.friendly_name.trim().is_empty() {
            t.gdi_device_name.clone()
        } else {
            t.friendly_name.clone()
        };

        if t.hdr_enabled {
            let sdr = t.sdr_white_level_pct.unwrap_or(50);
            return Some(MonitorInfo {
                id: format!("sdr::{}", t.stable_id),
                name,
                backend: MonitorBackend::SdrWhiteLevel,
                brightness: sdr,
                min_brightness: 0,
                max_brightness: 100,
                contrast: None,
                max_contrast: 100,
                volume: None,
                max_volume: 100,
                input_source: None,
                supported_inputs: Vec::new(),
                is_primary,
                controllable: true,
                gdi_device_name: (!t.gdi_device_name.is_empty()).then(|| t.gdi_device_name.clone()),
                hdr_supported: t.hdr_supported,
                hdr_enabled: true,
                sdr_brightness: Some(sdr),
                adapter_luid_low: Some(t.adapter_luid_low),
                adapter_luid_high: Some(t.adapter_luid_high),
                target_id: Some(t.target_id),
            });
        }

        if enable_gamma_fallback && !t.gdi_device_name.is_empty() {
            return Some(MonitorInfo {
                id: format!("gamma::{}", t.stable_id),
                name,
                backend: MonitorBackend::Gamma,
                brightness: 100,
                min_brightness: 0,
                max_brightness: 100,
                contrast: None,
                max_contrast: 100,
                volume: None,
                max_volume: 100,
                input_source: None,
                supported_inputs: Vec::new(),
                is_primary,
                controllable: true,
                gdi_device_name: Some(t.gdi_device_name.clone()),
                hdr_supported: t.hdr_supported,
                hdr_enabled: false,
                sdr_brightness: None,
                adapter_luid_low: Some(t.adapter_luid_low),
                adapter_luid_high: Some(t.adapter_luid_high),
                target_id: Some(t.target_id),
            });
        }

        None
    }

    fn with_monitor_handle<T>(
        monitor_id: &str,
        f: impl Fn(&PHYSICAL_MONITOR) -> Option<T>,
    ) -> CoreResult<Option<T>> {
        if let Some(arc) = cache_get(monitor_id) {
            if let Ok(guard) = arc.lock() {
                if let Some(val) = f(guard.inner()) {
                    return Ok(Some(val));
                }
            }
            debug!("Cached DDC handle stale for {monitor_id}; reacquiring");
            cache_remove(monitor_id);
        }

        let arc = acquire_and_cache_handle(monitor_id)?;
        let res = arc.lock().ok().and_then(|guard| f(guard.inner()));
        Ok(res)
    }

    /// Reads a VCP code from a specific DDC/CI monitor identified by `monitor_id`.
    pub fn get_vcp_feature(monitor_id: &str, code: VcpCode) -> CoreResult<VcpValue> {
        let byte = code.as_byte();
        with_monitor_handle(monitor_id, |pm| read_vcp_with_retry(pm, byte))?.ok_or_else(|| {
            CoreError::DdcFailed {
                op: "GetVCPFeatureAndVCPFeatureReply",
                monitor_id: monitor_id.to_string(),
                detail: format!("VCP 0x{byte:02X} returned 0 after retries"),
            }
        })
    }

    /// Sets a VCP code on a specific DDC/CI monitor using the cached handle (with 1x reacquire retry).
    pub fn set_vcp_feature(monitor_id: &str, code: VcpCode, value: u32) -> CoreResult<()> {
        let byte = code.as_byte();
        let ok = with_monitor_handle(monitor_id, |pm| {
            write_vcp_with_retry(pm, byte, value).then_some(())
        })?;
        if ok.is_some() {
            Ok(())
        } else {
            Err(CoreError::DdcFailed {
                op: "SetVCPFeature",
                monitor_id: monitor_id.to_string(),
                detail: format!("VCP 0x{byte:02X} = {value} failed after retries"),
            })
        }
    }

    /// Reads the raw MCCS capabilities string from a specific DDC/CI monitor.
    pub fn get_capabilities_string(monitor_id: &str) -> CoreResult<String> {
        with_monitor_handle(monitor_id, read_capabilities_with_retry)?.ok_or_else(|| {
            CoreError::DdcFailed {
                op: "CapabilitiesRequestAndCapabilitiesReply",
                monitor_id: monitor_id.to_string(),
                detail: "capabilities reply unavailable after retries".into(),
            }
        })
    }

    /// Reads a raw VCP feature value by numeric MCCS code.
    pub fn probe_vcp_raw(monitor_id: &str, code: u8) -> CoreResult<VcpValue> {
        get_vcp_feature(monitor_id, VcpCode::Custom(code))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn invalidate_handle_cache() {}

    pub fn primary_gdi_device_name() -> Option<String> {
        None
    }

    pub fn enumerate_ddc_monitors(
        _targets: &[DisplayTargetMeta],
        _wmi_instances: &[String],
        _enable_gamma_fallback: bool,
        _gamma_overrides: &HashMap<String, bool>,
        _safe_mode: bool,
    ) -> CoreResult<Vec<MonitorInfo>> {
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
    enumerate_ddc_monitors, get_capabilities_string, get_vcp_feature, invalidate_handle_cache,
    primary_gdi_device_name, probe_vcp_raw, set_vcp_feature,
};
