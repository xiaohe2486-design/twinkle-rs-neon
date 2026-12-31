//! Unified logical brightness projection (`0..=100`), multi-point curve cache, and smooth fades.
//!
//! Ensures UI sliders, Link All, hotkeys, taskbar scroll wheel, time/solar rules, app profiles,
//! CLI, and idle dimming all share the exact same `min_remap`/`max_remap` + calibration curve
//! mapping without rounding bounce.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use twinkle_config::{remap, AppConfig, CurvePoint};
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
            if remap::is_identity_curve(lo, hi, &pref.calibration_curve) {
                guard.remove(&mon.id);
                continue;
            }
            if let Some(&(saved_logical, saved_hw)) = guard.get(&mon.id) {
                if saved_hw == mon.brightness {
                    mon.brightness = saved_logical;
                    continue;
                }
            }
            let logical =
                remap::hardware_to_logical_curve(mon.brightness, lo, hi, &pref.calibration_curve);
            guard.insert(mon.id.clone(), (logical, mon.brightness));
            mon.brightness = logical;
        }
        raw
    }
}

fn mapping_for(cfg: &AppConfig, monitor_id: &str) -> (u32, u32, Vec<CurvePoint>) {
    cfg.monitors
        .get(monitor_id)
        .map(|p| {
            let (lo, hi) = remap::normalize_bounds(p.min_remap, p.max_remap);
            (lo, hi, p.calibration_curve.clone())
        })
        .unwrap_or((0, 100, Vec::new()))
}

/// Cancels any currently running smooth brightness fade transition.
pub fn cancel_active_fade(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.fade_generation.fetch_add(1, Ordering::SeqCst);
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

fn set_single_logical_inner(
    app: &AppHandle,
    monitor_id: &str,
    logical_pct: u32,
) -> Result<u32, String> {
    let clamped = logical_pct.min(100);
    let state = app.state::<AppState>();
    let (lo, hi, curve) = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        mapping_for(&cfg, monitor_id)
    };
    let hw = remap::logical_to_hardware_curve(clamped, lo, hi, &curve);
    let applied_hw = state
        .manager
        .set_brightness(monitor_id, hw)
        .map_err(|e| e.to_string())?;
    if !remap::is_identity_curve(lo, hi, &curve) {
        state.logical_cache.record(monitor_id, clamped, applied_hw);
    } else {
        state.logical_cache.invalidate_monitor(monitor_id);
    }
    Ok(clamped)
}

/// Sets a single monitor using logical `0..=100` brightness and cancels any active fade.
pub fn set_single_logical(
    app: &AppHandle,
    monitor_id: &str,
    logical_pct: u32,
) -> Result<u32, String> {
    cancel_active_fade(app);
    set_single_logical_inner(app, monitor_id, logical_pct)
}

/// Sets all visible monitors to the same logical `0..=100` brightness.
pub fn set_all_logical(app: &AppHandle, logical_pct: u32) -> Vec<(String, u32)> {
    cancel_active_fade(app);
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
        if let Ok(logical) = set_single_logical_inner(app, &id, clamped) {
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
    cancel_active_fade(app);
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
        if let Ok(logical) = set_single_logical_inner(app, &id, next) {
            updated.push((id, logical));
        }
    }
    updated
}

/// Smoothly fades one or all visible monitors to `target_logical` over `duration_secs` (up to 600s).
///
/// Any manual brightness change or subsequent fade automatically cancels the in-flight transition.
pub fn transition_logical(
    app: &AppHandle,
    monitor_id: Option<&str>,
    target_logical: u32,
    duration_secs: u32,
) {
    let target = target_logical.min(100);
    if duration_secs == 0 {
        if let Some(id) = monitor_id {
            let _ = set_single_logical(app, id, target);
        } else {
            let _ = set_all_logical(app, target);
        }
        emit_monitors_updated(app);
        return;
    }

    let clamped_secs = duration_secs.clamp(1, 600);
    let state = app.state::<AppState>();
    let gen = state.fade_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let gen_ref = Arc::clone(&state.fade_generation);

    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let hidden = hidden_monitor_ids(&cfg);
    let starts: Vec<(String, u32)> = state
        .logical_cache
        .project_monitors(state.manager.list_cached(), &cfg)
        .into_iter()
        .filter(|m| match monitor_id {
            Some(id) => m.id == id,
            None => !hidden.contains(&m.id),
        })
        .map(|m| (m.id, m.brightness.min(100)))
        .collect();

    if starts.is_empty() {
        return;
    }

    let total_ms = u64::from(clamped_secs) * 1000;
    let steps = ((total_ms / 250).clamp(1, 48)) as usize;
    let step_delay = Duration::from_millis((total_ms / steps as u64).max(250));
    let app_handle = app.clone();

    let _ = std::thread::Builder::new()
        .name("twinkle-fade".to_string())
        .spawn(move || {
            let mut last_sent: HashMap<String, u32> =
                starts.iter().map(|(id, v)| (id.clone(), *v)).collect();

            for step in 1..=steps {
                std::thread::sleep(step_delay);
                if gen_ref.load(Ordering::SeqCst) != gen {
                    return;
                }
                let progress = step as f64 / steps as f64;
                let mut changed = false;
                for (id, start) in &starts {
                    let next = (f64::from(*start)
                        + (f64::from(target) - f64::from(*start)) * progress)
                        .round()
                        .clamp(0.0, 100.0) as u32;
                    if last_sent.get(id).copied() != Some(next)
                        && set_single_logical_inner(&app_handle, id, next).is_ok()
                    {
                        last_sent.insert(id.clone(), next);
                        changed = true;
                    }
                }
                if changed {
                    emit_monitors_updated(&app_handle);
                }
            }
        });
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

        let hw = remap::logical_to_hardware(1, 20, 80);
        assert_eq!(hw, 21);
        assert_eq!(remap::hardware_to_logical(hw, 20, 80), 2);

        cache.record("m1", 1, hw);
        let projected = cache.project_monitors(vec![mock_mon("m1", 21)], &cfg);
        assert_eq!(projected[0].brightness, 1);

        let external = cache.project_monitors(vec![mock_mon("m1", 50)], &cfg);
        assert_eq!(external[0].brightness, 50);
    }

    #[test]
    fn projection_uses_multipoint_calibration_curve_without_bounce() {
        let cache = LogicalBrightnessCache::default();
        let mut cfg = AppConfig::default();
        let curve = vec![
            CurvePoint {
                logical: 0,
                hardware: 10,
            },
            CurvePoint {
                logical: 50,
                hardware: 25,
            },
            CurvePoint {
                logical: 100,
                hardware: 90,
            },
        ];
        cfg.monitors.insert(
            "m1".into(),
            MonitorPreference {
                min_remap: 10,
                max_remap: 90,
                calibration_curve: curve.clone(),
                ..Default::default()
            },
        );

        let hw = remap::logical_to_hardware_curve(3, 10, 90, &curve);
        cache.record("m1", 3, hw);
        let projected = cache.project_monitors(vec![mock_mon("m1", hw)], &cfg);
        assert_eq!(projected[0].brightness, 3);

        // External update to midpoint hardware value 25 resolves to logical 50.
        let mid = cache.project_monitors(vec![mock_mon("m1", 25)], &cfg);
        assert_eq!(mid[0].brightness, 50);
    }
}
