pub mod capabilities;
pub mod ddc;
pub mod display_config;
pub mod error;
pub mod events;
pub mod gamma;
pub mod monitor;
pub mod queue;
pub mod wmi_brightness;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use tracing::{debug, warn};

pub use capabilities::MonitorCapabilities;
pub use display_config::DisplayTargetMeta;
pub use error::{CoreError, CoreResult};
pub use events::{
    get_idle_time_ms, is_exclusive_fullscreen, list_running_window_processes,
    spawn_system_event_listener, SystemEvent, SystemEventHandle,
};
pub use monitor::{
    denormalize_vcp, mask_input_source, normalize_vcp, InputSourceOption, MonitorBackend,
    MonitorInfo, VcpCode, VcpValue, COMMON_INPUT_SOURCES,
};
pub use queue::{DebouncedVcpQueue, WriteCommand, WriteSlot, WriteTarget};

/// High-level facade coordinating monitor discovery, cached state,
/// dual SDR/HDR brightness memory, and isolated per-monitor hardware writes.
#[derive(Clone)]
pub struct MonitorManager {
    monitors: Arc<RwLock<Vec<MonitorInfo>>>,
    queue: DebouncedVcpQueue,
    sdr_replaces_primary: Arc<AtomicBool>,
    gamma_fallback_enabled: Arc<AtomicBool>,
    safe_mode: Arc<AtomicBool>,
    sdr_overrides: Arc<RwLock<HashMap<String, bool>>>,
    gamma_overrides: Arc<RwLock<HashMap<String, bool>>>,
    /// Independent brightness memory keyed by `(monitor_id, hdr_enabled)`.
    mode_levels: Arc<RwLock<HashMap<(String, bool), u32>>>,
}

impl MonitorManager {
    pub fn new(debounce_ms: u64) -> Self {
        Self::with_queue(DebouncedVcpQueue::new(debounce_ms))
    }

    pub fn with_queue(queue: DebouncedVcpQueue) -> Self {
        Self {
            monitors: Arc::new(RwLock::new(Vec::new())),
            queue,
            sdr_replaces_primary: Arc::new(AtomicBool::new(true)),
            gamma_fallback_enabled: Arc::new(AtomicBool::new(false)),
            safe_mode: Arc::new(AtomicBool::new(false)),
            sdr_overrides: Arc::new(RwLock::new(HashMap::new())),
            gamma_overrides: Arc::new(RwLock::new(HashMap::new())),
            mode_levels: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn set_debounce_ms(&self, ms: u64) {
        self.queue.set_debounce_ms(ms);
    }

    pub fn set_sdr_replaces_primary(&self, enabled: bool) {
        self.sdr_replaces_primary.store(enabled, Ordering::Relaxed);
    }

    pub fn set_gamma_fallback_enabled(&self, enabled: bool) {
        self.gamma_fallback_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_safe_mode(&self, enabled: bool) {
        self.safe_mode.store(enabled, Ordering::Relaxed);
    }

    pub fn is_safe_mode(&self) -> bool {
        self.safe_mode.load(Ordering::Relaxed)
    }

    pub fn set_ddc_timing(&self, retries: u32, delay_ms: u64) {
        ddc::set_ddc_timing(retries, delay_ms);
    }

    pub fn set_monitor_overrides(&self, sdr: HashMap<String, bool>, gamma: HashMap<String, bool>) {
        if let Ok(mut g) = self.sdr_overrides.write() {
            *g = sdr;
        }
        if let Ok(mut g) = self.gamma_overrides.write() {
            *g = gamma;
        }
    }

    fn effective_sdr_primary(&self, monitor_id: &str) -> bool {
        let global = self.sdr_replaces_primary.load(Ordering::Relaxed);
        self.sdr_overrides
            .read()
            .ok()
            .and_then(|map| map.get(monitor_id).copied())
            .unwrap_or(global)
    }

    /// Re-enumerates CCD targets, WMI internal panels, and external DDC/SDR/Gamma displays.
    pub fn refresh(&self) -> Vec<MonitorInfo> {
        ddc::invalidate_handle_cache();
        self.queue.clear_dedup_cache();

        let targets = match display_config::enumerate_display_targets() {
            Ok(list) => {
                debug!("Discovered {} DisplayConfig target(s)", list.len());
                list
            }
            Err(e) => {
                debug!("DisplayConfig enumeration unavailable/failed: {e}");
                Vec::new()
            }
        };

        let primary_gdi = ddc::primary_gdi_device_name();
        let mut discovered = Vec::new();
        let mut wmi_instances = Vec::new();

        match wmi_brightness::enumerate_wmi_monitors(&targets, primary_gdi.as_deref()) {
            Ok(mut wmi_list) => {
                debug!("Found {} WMI internal display(s)", wmi_list.len());
                for m in &wmi_list {
                    if let Some(inst) = m.id.strip_prefix("wmi::") {
                        wmi_instances.push(inst.to_string());
                    }
                }
                discovered.append(&mut wmi_list);
            }
            Err(e) => {
                debug!("WMI display enumeration skipped/failed (normal on desktops): {e}");
            }
        }

        let gamma_enabled = self.gamma_fallback_enabled.load(Ordering::Relaxed);
        let safe_mode = self.safe_mode.load(Ordering::Relaxed);
        let gamma_ov = self
            .gamma_overrides
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        match ddc::enumerate_ddc_monitors(&targets, &wmi_instances, gamma_enabled, &gamma_ov, safe_mode) {
            Ok(mut ddc_list) => {
                debug!("Found {} DDC/SDR/Gamma display(s)", ddc_list.len());
                discovered.append(&mut ddc_list);
            }
            Err(e) => {
                warn!("DDC/CI display enumeration failed: {e}");
            }
        }

        // Preserve independent SDR/HDR brightness readings across refreshes.
        if let Ok(mut levels) = self.mode_levels.write() {
            for mon in &mut discovered {
                let sdr_primary = self.effective_sdr_primary(&mon.id);
                let effective = if mon.hdr_enabled && sdr_primary {
                    mon.sdr_brightness.unwrap_or(mon.brightness)
                } else {
                    mon.brightness
                };
                if mon.hdr_enabled && sdr_primary {
                    mon.brightness = effective;
                }
                levels.entry((mon.id.clone(), mon.hdr_enabled)).or_insert(effective);
            }
        }

        if let Ok(mut guard) = self.monitors.write() {
            *guard = discovered.clone();
        }
        discovered
    }

    /// Returns the last discovered monitor snapshot without blocking on DDC/CI I/O.
    pub fn list_cached(&self) -> Vec<MonitorInfo> {
        self.monitors
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Replaces cached monitors directly (useful for deterministic unit tests).
    #[cfg(test)]
    pub fn seed_monitors(&self, monitors: Vec<MonitorInfo>) {
        if let Ok(mut guard) = self.monitors.write() {
            *guard = monitors;
        }
    }

    /// Reads the remembered brightness for a monitor in a specific SDR/HDR mode, if any.
    pub fn remembered_level(&self, monitor_id: &str, hdr_enabled: bool) -> Option<u32> {
        self.mode_levels
            .read()
            .ok()?
            .get(&(monitor_id.to_string(), hdr_enabled))
            .copied()
    }

    /// Schedules a debounced brightness update (0..=100) for a single display.
    ///
    /// Routes HDR displays to `SdrWhiteLevel` when `sdr_replaces_primary` is enabled
    /// (or when the display's primary backend is `SdrWhiteLevel`).
    pub fn set_brightness(&self, monitor_id: &str, brightness: u32) -> CoreResult<u32> {
        let clamped = brightness.min(100);
        let sdr_primary = self.effective_sdr_primary(monitor_id);

        let (cmd, hdr_mode) = {
            let mut guard = self.monitors.write().unwrap_or_else(|e| e.into_inner());
            let mon = guard
                .iter_mut()
                .find(|m| m.id == monitor_id)
                .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

            let use_sdr = mon.backend == MonitorBackend::SdrWhiteLevel
                || (mon.hdr_enabled && sdr_primary && has_sdr_target(mon));

            mon.brightness = clamped;
            if use_sdr {
                mon.sdr_brightness = Some(clamped);
                let cmd = WriteCommand {
                    slot: WriteSlot::SdrWhiteLevel,
                    target: WriteTarget::SdrWhiteLevel {
                        adapter_luid_low: mon.adapter_luid_low.unwrap_or(0),
                        adapter_luid_high: mon.adapter_luid_high.unwrap_or(0),
                        target_id: mon.target_id.unwrap_or(0),
                        pct: clamped,
                    },
                    force: false,
                };
                (cmd, true)
            } else {
                let cmd = match mon.backend {
                    MonitorBackend::DdcCi => {
                        let raw = denormalize_vcp(clamped, mon.min_brightness, mon.max_brightness);
                        WriteCommand {
                            slot: WriteSlot::Vcp(VcpCode::Brightness),
                            target: WriteTarget::DdcCi {
                                code: VcpCode::Brightness,
                                raw_value: raw,
                            },
                            force: false,
                        }
                    }
                    MonitorBackend::Wmi => WriteCommand {
                        slot: WriteSlot::Vcp(VcpCode::Brightness),
                        target: WriteTarget::WmiBrightness(clamped),
                        force: false,
                    },
                    MonitorBackend::Gamma => WriteCommand {
                        slot: WriteSlot::Gamma,
                        target: WriteTarget::Gamma {
                            gdi_device_name: mon.gdi_device_name.clone().unwrap_or_default(),
                            pct: clamped,
                        },
                        force: false,
                    },
                    MonitorBackend::SdrWhiteLevel => WriteCommand {
                        slot: WriteSlot::SdrWhiteLevel,
                        target: WriteTarget::SdrWhiteLevel {
                            adapter_luid_low: mon.adapter_luid_low.unwrap_or(0),
                            adapter_luid_high: mon.adapter_luid_high.unwrap_or(0),
                            target_id: mon.target_id.unwrap_or(0),
                            pct: clamped,
                        },
                        force: false,
                    },
                };
                (cmd, mon.hdr_enabled)
            }
        };

        if let Ok(mut levels) = self.mode_levels.write() {
            levels.insert((monitor_id.to_string(), hdr_mode), clamped);
        }

        self.queue.enqueue(monitor_id.to_string(), cmd);
        Ok(clamped)
    }

    /// Explicitly sets Windows SDR content white level (0..=100%) on an HDR display.
    pub fn set_sdr_brightness(&self, monitor_id: &str, pct: u32) -> CoreResult<u32> {
        let clamped = pct.min(100);
        let sdr_primary = self.effective_sdr_primary(monitor_id);
        let cmd = {
            let mut guard = self.monitors.write().unwrap_or_else(|e| e.into_inner());
            let mon = guard
                .iter_mut()
                .find(|m| m.id == monitor_id)
                .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

            if !has_sdr_target(mon) {
                return Err(CoreError::Win32 {
                    api: "DisplayConfigSetDeviceInfo(SET_SDR_WHITE_LEVEL)",
                    detail: format!("monitor {monitor_id} has no CCD target metadata"),
                });
            }

            mon.sdr_brightness = Some(clamped);
            if mon.backend == MonitorBackend::SdrWhiteLevel || (mon.hdr_enabled && sdr_primary) {
                mon.brightness = clamped;
            }
            WriteCommand {
                slot: WriteSlot::SdrWhiteLevel,
                target: WriteTarget::SdrWhiteLevel {
                    adapter_luid_low: mon.adapter_luid_low.unwrap_or(0),
                    adapter_luid_high: mon.adapter_luid_high.unwrap_or(0),
                    target_id: mon.target_id.unwrap_or(0),
                    pct: clamped,
                },
                force: false,
            }
        };

        if let Ok(mut levels) = self.mode_levels.write() {
            levels.insert((monitor_id.to_string(), true), clamped);
        }

        self.queue.enqueue(monitor_id.to_string(), cmd);
        Ok(clamped)
    }

    /// Adjusts brightness by a signed delta (`-100..=100`) for one or all monitors.
    pub fn adjust_brightness(&self, monitor_id: Option<&str>, delta: i32) -> Vec<(String, u32)> {
        self.adjust_brightness_filtered(monitor_id, delta, &HashSet::new())
    }

    /// Adjusts brightness by a signed delta while skipping IDs in `excluded_ids`.
    pub fn adjust_brightness_filtered(
        &self,
        monitor_id: Option<&str>,
        delta: i32,
        excluded_ids: &HashSet<String>,
    ) -> Vec<(String, u32)> {
        let targets: Vec<(String, u32)> = {
            let guard = self.monitors.read().unwrap_or_else(|e| e.into_inner());
            guard
                .iter()
                .filter(|m| {
                    if let Some(id) = monitor_id {
                        m.id == id
                    } else {
                        !excluded_ids.contains(&m.id)
                    }
                })
                .map(|m| {
                    let next = (m.brightness as i32 + delta).clamp(0, 100) as u32;
                    (m.id.clone(), next)
                })
                .collect()
        };

        let mut updated = Vec::with_capacity(targets.len());
        for (id, next) in targets {
            if let Ok(val) = self.set_brightness(&id, next) {
                updated.push((id, val));
            }
        }
        updated
    }

    /// Sets brightness across all discovered monitors simultaneously.
    pub fn set_all_brightness(&self, brightness: u32) -> Vec<(String, u32)> {
        self.set_all_brightness_filtered(brightness, &HashSet::new())
    }

    /// Sets brightness across all monitors except IDs in `excluded_ids`.
    pub fn set_all_brightness_filtered(
        &self,
        brightness: u32,
        excluded_ids: &HashSet<String>,
    ) -> Vec<(String, u32)> {
        let ids: Vec<String> = self
            .list_cached()
            .into_iter()
            .filter(|m| !excluded_ids.contains(&m.id))
            .map(|m| m.id)
            .collect();
        let mut updated = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(val) = self.set_brightness(&id, brightness) {
                updated.push((id, val));
            }
        }
        updated
    }

    /// Schedules a debounced VCP write (contrast, volume, input source, power mode, or custom).
    ///
    /// Scales `Contrast` / `Volume` against each display's hardware maximum and masks `InputSource`.
    pub fn set_vcp(&self, monitor_id: &str, code: VcpCode, value: u32) -> CoreResult<()> {
        if self.is_safe_mode() && code != VcpCode::Brightness {
            return Err(CoreError::DdcFailed {
                op: "SafeMode",
                monitor_id: monitor_id.to_string(),
                detail: format!(
                    "VCP 0x{:02X} write blocked while Safe Mode is enabled",
                    code.as_byte()
                ),
            });
        }

        let cmd = {
            let mut guard = self.monitors.write().unwrap_or_else(|e| e.into_inner());
            let mon = guard
                .iter_mut()
                .find(|m| m.id == monitor_id)
                .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

            if mon.backend != MonitorBackend::DdcCi {
                if code == VcpCode::Brightness {
                    drop(guard);
                    let _ = self.set_brightness(monitor_id, value)?;
                }
                return Ok(());
            }

            let raw_value = match code {
                VcpCode::Brightness => {
                    let pct = value.min(100);
                    mon.brightness = pct;
                    denormalize_vcp(pct, mon.min_brightness, mon.max_brightness)
                }
                VcpCode::Contrast => {
                    let pct = value.min(100);
                    mon.contrast = Some(pct);
                    denormalize_vcp(pct, 0, mon.max_contrast.max(1))
                }
                VcpCode::Volume => {
                    let pct = value.min(100);
                    mon.volume = Some(pct);
                    denormalize_vcp(pct, 0, mon.max_volume.max(1))
                }
                VcpCode::InputSource => {
                    let masked = mask_input_source(value);
                    mon.input_source = Some(masked);
                    masked
                }
                _ => value,
            };

            WriteCommand {
                slot: WriteSlot::Vcp(code),
                target: WriteTarget::DdcCi { code, raw_value },
                force: matches!(code, VcpCode::PowerMode | VcpCode::InputSource),
            }
        };

        self.queue.enqueue(monitor_id.to_string(), cmd);
        Ok(())
    }

    /// Reads a raw VCP feature value from a display (blocked in Safe Mode except `0x10`).
    pub fn get_vcp_raw(&self, monitor_id: &str, code: u8) -> CoreResult<VcpValue> {
        if self.is_safe_mode() && code != VcpCode::Brightness.as_byte() {
            return Err(CoreError::DdcFailed {
                op: "SafeMode",
                monitor_id: monitor_id.to_string(),
                detail: format!("VCP 0x{code:02X} read blocked while Safe Mode is enabled"),
            });
        }
        ddc::probe_vcp_raw(monitor_id, code)
    }

    /// Reads the raw MCCS capabilities string from a display (blocked in Safe Mode).
    pub fn get_capabilities(&self, monitor_id: &str) -> CoreResult<String> {
        if self.is_safe_mode() {
            return Err(CoreError::DdcFailed {
                op: "SafeMode",
                monitor_id: monitor_id.to_string(),
                detail: "MCCS capabilities read blocked while Safe Mode is enabled".into(),
            });
        }
        ddc::get_capabilities_string(monitor_id)
    }

    pub fn shutdown(&self) {
        self.queue.shutdown();
    }
}

fn has_sdr_target(mon: &MonitorInfo) -> bool {
    mon.adapter_luid_low.is_some() && mon.adapter_luid_high.is_some() && mon.target_id.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::thread;
    use std::time::Duration;

    fn mock_ddc(id: &str, hdr_enabled: bool) -> MonitorInfo {
        MonitorInfo {
            id: id.into(),
            name: "Mock Monitor".into(),
            backend: MonitorBackend::DdcCi,
            brightness: 50,
            min_brightness: 0,
            max_brightness: 100,
            contrast: Some(50),
            max_contrast: 255,
            volume: Some(40),
            max_volume: 200,
            input_source: Some(0x11),
            supported_inputs: vec![0x0F, 0x11],
            is_primary: true,
            controllable: true,
            gdi_device_name: Some(r"\\.\DISPLAY1".into()),
            hdr_supported: true,
            hdr_enabled,
            sdr_brightness: hdr_enabled.then_some(60),
            adapter_luid_low: Some(123),
            adapter_luid_high: Some(0),
            target_id: Some(456),
        }
    }

    #[test]
    fn routes_hdr_brightness_to_sdr_and_keeps_dual_mode_cache() {
        let log = Arc::new(Mutex::new(Vec::<WriteTarget>::new()));
        let log_c = Arc::clone(&log);
        let q = DebouncedVcpQueue::with_writer(
            25,
            Arc::new(move |_id, cmd| {
                log_c.lock().unwrap().push(cmd.target.clone());
                Ok(())
            }),
        );
        let mgr = MonitorManager::with_queue(q);
        mgr.set_sdr_replaces_primary(true);

        // SDR mode write
        mgr.seed_monitors(vec![mock_ddc("m1", false)]);
        mgr.set_brightness("m1", 35).unwrap();
        // HDR mode write
        mgr.seed_monitors(vec![mock_ddc("m1", true)]);
        mgr.set_brightness("m1", 85).unwrap();
        thread::sleep(Duration::from_millis(80));
        mgr.shutdown();

        assert_eq!(mgr.remembered_level("m1", false), Some(35));
        assert_eq!(mgr.remembered_level("m1", true), Some(85));

        let captured = log.lock().unwrap().clone();
        assert_eq!(captured.len(), 2);
        assert!(captured.iter().any(|t| matches!(
            t,
            WriteTarget::DdcCi {
                code: VcpCode::Brightness,
                raw_value: 35
            }
        )));
        assert!(captured.iter().any(|t| matches!(
            t,
            WriteTarget::SdrWhiteLevel {
                target_id: 456,
                pct: 85,
                ..
            }
        )));
    }

    #[test]
    fn scales_contrast_volume_and_masks_input_source() {
        let log = Arc::new(Mutex::new(Vec::<WriteTarget>::new()));
        let log_c = Arc::clone(&log);
        let q = DebouncedVcpQueue::with_writer(
            25,
            Arc::new(move |_id, cmd| {
                log_c.lock().unwrap().push(cmd.target.clone());
                Ok(())
            }),
        );
        let mgr = MonitorManager::with_queue(q);
        mgr.seed_monitors(vec![mock_ddc("m1", false)]);

        mgr.set_vcp("m1", VcpCode::Contrast, 50).unwrap(); // 50% of 255 = 128
        mgr.set_vcp("m1", VcpCode::Volume, 50).unwrap(); // 50% of 200 = 100
        mgr.set_vcp("m1", VcpCode::InputSource, 0x011B).unwrap(); // masked = 0x1B
        thread::sleep(Duration::from_millis(80));
        mgr.shutdown();

        let captured = log.lock().unwrap();
        assert!(captured.contains(&WriteTarget::DdcCi {
            code: VcpCode::Contrast,
            raw_value: 128
        }));
        assert!(captured.contains(&WriteTarget::DdcCi {
            code: VcpCode::Volume,
            raw_value: 100
        }));
        assert!(captured.contains(&WriteTarget::DdcCi {
            code: VcpCode::InputSource,
            raw_value: 0x1B
        }));
    }

    #[test]
    fn filtered_adjust_skips_hidden_monitors() {
        let q = DebouncedVcpQueue::with_writer(25, Arc::new(|_, _| Ok(())));
        let mgr = MonitorManager::with_queue(q);
        mgr.seed_monitors(vec![mock_ddc("vis", false), mock_ddc("hid", false)]);
        let mut hidden = HashSet::new();
        hidden.insert("hid".to_string());

        let updated = mgr.adjust_brightness_filtered(None, 10, &hidden);
        mgr.shutdown();

        assert_eq!(updated, vec![("vis".to_string(), 60)]);
    }

    #[test]
    fn safe_mode_blocks_non_brightness_vcp_and_capabilities() {
        let q = DebouncedVcpQueue::with_writer(25, Arc::new(|_, _| Ok(())));
        let mgr = MonitorManager::with_queue(q);
        mgr.seed_monitors(vec![mock_ddc("m1", false)]);
        mgr.set_safe_mode(true);

        assert!(mgr.set_vcp("m1", VcpCode::Contrast, 40).is_err());
        assert!(mgr.set_vcp("m1", VcpCode::Custom(0xE1), 10).is_err());
        assert!(mgr.get_vcp_raw("m1", 0x12).is_err());
        assert!(mgr.get_capabilities("m1").is_err());
        // Brightness VCP 0x10 remains allowed.
        assert!(mgr.set_vcp("m1", VcpCode::Brightness, 70).is_ok());
        mgr.shutdown();
    }

    #[test]
    fn per_monitor_sdr_override_takes_precedence_over_global() {
        let log = Arc::new(Mutex::new(Vec::<WriteTarget>::new()));
        let log_c = Arc::clone(&log);
        let q = DebouncedVcpQueue::with_writer(
            25,
            Arc::new(move |_id, cmd| {
                log_c.lock().unwrap().push(cmd.target.clone());
                Ok(())
            }),
        );
        let mgr = MonitorManager::with_queue(q);
        mgr.set_sdr_replaces_primary(true);
        let mut sdr_ov = HashMap::new();
        sdr_ov.insert("m1".to_string(), false);
        mgr.set_monitor_overrides(sdr_ov, HashMap::new());
        mgr.seed_monitors(vec![mock_ddc("m1", true)]);

        mgr.set_brightness("m1", 42).unwrap();
        thread::sleep(Duration::from_millis(80));
        mgr.shutdown();

        let captured = log.lock().unwrap();
        assert_eq!(
            captured.as_slice(),
            &[WriteTarget::DdcCi {
                code: VcpCode::Brightness,
                raw_value: 42
            }]
        );
    }
}
