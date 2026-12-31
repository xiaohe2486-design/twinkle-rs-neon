pub mod capabilities;
pub mod ddc;
pub mod error;
pub mod events;
pub mod monitor;
pub mod queue;
pub mod wmi_brightness;

use std::sync::{Arc, RwLock};
use tracing::{debug, warn};

pub use capabilities::MonitorCapabilities;
pub use error::{CoreError, CoreResult};
pub use events::{get_idle_time_ms, spawn_system_event_listener, SystemEvent};
pub use monitor::{
    InputSourceOption, MonitorBackend, MonitorInfo, VcpCode, VcpValue, COMMON_INPUT_SOURCES,
};
pub use queue::DebouncedVcpQueue;

/// High-level facade coordinating monitor discovery, cached state, and debounced hardware writes.
#[derive(Clone)]
pub struct MonitorManager {
    monitors: Arc<RwLock<Vec<MonitorInfo>>>,
    queue: DebouncedVcpQueue,
}

impl MonitorManager {
    pub fn new(debounce_ms: u64) -> Self {
        Self {
            monitors: Arc::new(RwLock::new(Vec::new())),
            queue: DebouncedVcpQueue::new(debounce_ms),
        }
    }

    /// Re-enumerates all WMI internal panels and external DDC/CI displays.
    pub fn refresh(&self) -> Vec<MonitorInfo> {
        let mut discovered = Vec::new();

        match wmi_brightness::enumerate_wmi_monitors() {
            Ok(mut wmi_list) => {
                debug!("Found {} WMI internal display(s)", wmi_list.len());
                discovered.append(&mut wmi_list);
            }
            Err(e) => {
                debug!("WMI display enumeration skipped/failed (normal on desktops): {e}");
            }
        }

        match ddc::enumerate_ddc_monitors() {
            Ok(mut ddc_list) => {
                debug!("Found {} DDC/CI external display(s)", ddc_list.len());
                discovered.append(&mut ddc_list);
            }
            Err(e) => {
                warn!("DDC/CI display enumeration failed: {e}");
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

    /// Schedules a debounced brightness update (0..=100) for a single display.
    pub fn set_brightness(&self, monitor_id: &str, brightness: u32) -> CoreResult<u32> {
        let clamped = brightness.min(100);
        let (backend, scaled_raw) = {
            let mut guard = self.monitors.write().unwrap_or_else(|e| e.into_inner());
            let mon = guard
                .iter_mut()
                .find(|m| m.id == monitor_id)
                .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

            mon.brightness = clamped;
            let raw = match mon.backend {
                MonitorBackend::DdcCi => ((clamped * mon.max_brightness.max(1)) + 50) / 100,
                MonitorBackend::Wmi => clamped,
            };
            (mon.backend, raw)
        };

        self.queue.enqueue(
            monitor_id.to_string(),
            backend,
            VcpCode::Brightness,
            scaled_raw,
        );
        Ok(clamped)
    }

    /// Adjusts brightness by a signed delta (`-100..=100`) for one monitor or all monitors.
    pub fn adjust_brightness(&self, monitor_id: Option<&str>, delta: i32) -> Vec<(String, u32)> {
        let targets: Vec<(String, u32)> = {
            let guard = self.monitors.read().unwrap_or_else(|e| e.into_inner());
            guard
                .iter()
                .filter(|m| monitor_id.is_none_or(|id| m.id == id))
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
        let ids: Vec<String> = self
            .list_cached()
            .into_iter()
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

    /// Schedules a debounced VCP write (contrast, volume, input source, power mode) on a DDC/CI display.
    pub fn set_vcp(&self, monitor_id: &str, code: VcpCode, value: u32) -> CoreResult<()> {
        let backend = {
            let mut guard = self.monitors.write().unwrap_or_else(|e| e.into_inner());
            let mon = guard
                .iter_mut()
                .find(|m| m.id == monitor_id)
                .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

            match code {
                VcpCode::Brightness => mon.brightness = value.min(100),
                VcpCode::Contrast => mon.contrast = Some(value.min(100)),
                VcpCode::Volume => mon.volume = Some(value.min(100)),
                VcpCode::InputSource => mon.input_source = Some(value),
                _ => {}
            }
            mon.backend
        };

        self.queue
            .enqueue(monitor_id.to_string(), backend, code, value);
        Ok(())
    }

    pub fn shutdown(&self) {
        self.queue.shutdown();
    }
}
