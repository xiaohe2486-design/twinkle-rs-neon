//! Unified logical brightness projection (`0..=100`) and zero-bounce remap cache.
//!
//! Ensures UI sliders, Link All, hotkeys, taskbar scroll wheel, time rules, and idle dimming
//! all share the exact same `min_remap` / `max_remap` mapping without rounding bounce.

use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use twinkle_config::{remap, AppConfig};
use twinkle_core::MonitorInfo;

use crate::{hidden_monitor_ids, AppState};

#[derive(Default)]
pub struct LogicalBrightnessCache(Mutex<HashMap<String, (u32, u32)>>);

impl LogicalBrightnessCache {
    pub fn invalidate_all(&self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.clear();
        }
    }

    pub fn invalidate_monitor(&self, monitor_id: &str) {
        if let Ok(mut guard) = self.0.lock() {
            guard.remove(monitor_id);
        }
    }

    pub fn record(&self, monitor_id: &str, logical: u32, hw: u32) {
        if let Ok(mut guard) = self.0.lock() {
            guard.insert(monitor_id.to_string(), (logical, hw));
        }
    }

    /// Projects hardware brightness values into logical `0..=100` space while avoiding rounding bounce.
    pub fn project_monitors(&self, mut raw: Vec<MonitorInfo>, cfg: &AppConfig) -> Vec<MonitorInfo> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for mon in &mut raw {
            let Some(pref) = cfg.monitors.get(&mon.id) else {
                guard.remove(&mon.id);
                continue;
            };
            let (lo, hi) = remap::normalize_bounds(pref.min_remap, pref.max_remap);
            if lo == 0 && hi == 100 {
                guard.remove(&mon.id);
                continue;
            }
            if let Some(&(saved_logical, saved_hw)) = guard.get(&mon.id) {
                if saved_hw == mon.brightness {
                    mon.brightness = saved_logical;
                    continue;
                }
            }
            let logical = remap::hardware_to_logical(mon.brightness, lo, hi);
            guard.insert(mon.id.clone(), (logical, mon.brightness));
            mon.brightness = logical;
        }
        raw
    }
}

fn bounds_for(cfg: &AppConfig, monitor_id: &str) -> (u32, u32) {
    cfg.monitors
        .get(monitor_id)
        .map(|p| remap::normalize_bounds(p.min_remap, p.max_remap))
        .unwrap_or((0, 100))
}

/// Emits the projected monitor snapshot to all windows and returns it.
pub fn emit_monitors_updated(app: &AppHandle) -> Vec<MonitorInfo> {
    let state = app.state::<AppState>();
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let projected = state
        .logical_cache
        .project_monitors(state.manager.list_cached(), &cfg);
    let _ = app.emit("monitors-updated", &projected);
    projected
}

/// Sets a single monitor using logical `0..=100` brightness and records `(logical, hw)` in cache.
pub fn set_single_logical(
    app: &AppHandle,
    monitor_id: &str,
    logical_pct: u32,
) -> Result<u32, String> {
    let clamped = logical_pct.min(100);
    let state = app.state::<AppState>();
    let (lo, hi) = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        bounds_for(&cfg, monitor_id)
    };
    let hw = remap::logical_to_hardware(clamped, lo, hi);
    let applied_hw = state
        .manager
        .set_brightness(monitor_id, hw)
        .map_err(|e| e.to_string())?;
    if lo != 0 || hi != 100 {
        state.logical_cache.record(monitor_id, clamped, applied_hw);
    } else {
        state.logical_cache.invalidate_monitor(monitor_id);
    }
    Ok(clamped)
}

/// Sets all visible monitors to the same logical `0..=100` brightness.
pub fn set_all_logical(app: &AppHandle, logical_pct: u32) -> Vec<(String, u32)> {
    let clamped = logical_pct.min(100);
    let state = app.state::<AppState>();
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let hidden = hidden_monitor_ids(&cfg);

    let ids: Vec<String> = state
        .manager
        .list_cached()
        .into_iter()
        .filter(|m| !hidden.contains(&m.id))
        .map(|m| m.id)
        .collect();

    let mut updated = Vec::with_capacity(ids.len());
    for id in ids {
        if let Ok(logical) = set_single_logical(app, &id, clamped) {
            updated.push((id, logical));
        }
    }
    updated
}

/// Adjusts one monitor (or all visible monitors when `monitor_id` is `None`) by signed logical delta.
pub fn adjust_logical(
    app: &AppHandle,
    monitor_id: Option<&str>,
    delta: i32,
) -> Vec<(String, u32)> {
    let state = app.state::<AppState>();
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let hidden = hidden_monitor_ids(&cfg);
    let projected = state
        .logical_cache
        .project_monitors(state.manager.list_cached(), &cfg);

    let targets: Vec<(String, u32)> = projected
        .into_iter()
        .filter(|m| match monitor_id {
            Some(id) => m.id == id,
            None => !hidden.contains(&m.id),
        })
        .map(|m| {
            let next = (m.brightness as i32 + delta).clamp(0, 100) as u32;
            (m.id, next)
        })
        .collect();

    let mut updated = Vec::with_capacity(targets.len());
    for (id, next) in targets {
        if let Ok(logical) = set_single_logical(app, &id, next) {
            updated.push((id, logical));
        }
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    use twinkle_config::MonitorPreference;
    use twinkle_core::MonitorBackend;

    fn mock_mon(id: &str, brightness: u32) -> MonitorInfo {
        MonitorInfo {
            id: id.into(),
            name: "Test".into(),
            backend: MonitorBackend::DdcCi,
            brightness,
            min_brightness: 0,
            max_brightness: 100,
            contrast: None,
            max_contrast: 100,
            volume: None,
            max_volume: 100,
            input_source: None,
            supported_inputs: Vec::new(),
            is_primary: true,
            controllable: true,
            gdi_device_name: None,
            hdr_supported: false,
            hdr_enabled: false,
            sdr_brightness: None,
            adapter_luid_low: None,
            adapter_luid_high: None,
            target_id: None,
        }
    }

    #[test]
    fn projection_prevents_rounding_bounce_when_hw_matches_and_updates_when_external() {
        let cache = LogicalBrightnessCache::default();
        let mut cfg = AppConfig::default();
        cfg.monitors.insert(
            "m1".into(),
            MonitorPreference {
                min_remap: 20,
                max_remap: 80,
                ..Default::default()
            },
        );

        // User sets logical 3 -> hw = 20 + ((3*60)+50)/100 = 22.
        // Reverse alone would yield ((22-20)*100+30)/60 = 3, test logical 1 -> hw=21, reverse = 2.
        let hw = remap::logical_to_hardware(1, 20, 80);
        assert_eq!(hw, 21);
        assert_eq!(remap::hardware_to_logical(hw, 20, 80), 2);

        cache.record("m1", 1, hw);
        let projected = cache.project_monitors(vec![mock_mon("m1", 21)], &cfg);
        assert_eq!(projected[0].brightness, 1);

        // External OSD changes hardware to 50 -> cache refreshes to logical 50.
        let external = cache.project_monitors(vec![mock_mon("m1", 50)], &cfg);
        assert_eq!(external[0].brightness, 50);
    }
}
