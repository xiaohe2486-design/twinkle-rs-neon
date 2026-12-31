use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};
use twinkle_config::{autostart, store, AppConfig};
use twinkle_core::{MonitorInfo, VcpCode, COMMON_INPUT_SOURCES};

use crate::hotkeys;
use crate::AppState;

/// Returns all discovered monitors from the non-blocking cache.
#[tauri::command]
pub fn list_monitors(state: State<'_, AppState>) -> Vec<MonitorInfo> {
    state.manager.list_cached()
}

/// Forces a fresh CCD + WMI + DDC/CI hardware scan and notifies all windows.
#[tauri::command]
pub fn refresh_monitors(app: AppHandle, state: State<'_, AppState>) -> Vec<MonitorInfo> {
    let list = state.manager.refresh();
    let _ = app.emit("monitors-updated", &list);
    list
}

/// Sets brightness (0..=100) for a single display (respecting optional min/max remap).
#[tauri::command]
pub fn set_brightness(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    brightness: u32,
) -> Result<u32, String> {
    let clamped = brightness.min(100);
    let mapped = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        if let Some(pref) = cfg.monitors.get(&monitor_id) {
            let lo = pref.min_remap.min(100);
            let hi = pref.max_remap.clamp(lo, 100);
            lo + ((clamped * (hi - lo)) + 50) / 100
        } else {
            clamped
        }
    };

    let applied = state
        .manager
        .set_brightness(&monitor_id, mapped)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("monitors-updated", state.manager.list_cached());
    Ok(applied)
}

/// Explicitly sets Windows SDR content white level (0..=100%) on an HDR display.
#[tauri::command]
pub fn set_sdr_brightness(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    brightness: u32,
) -> Result<u32, String> {
    let applied = state
        .manager
        .set_sdr_brightness(&monitor_id, brightness.min(100))
        .map_err(|e| e.to_string())?;
    let _ = app.emit("monitors-updated", state.manager.list_cached());
    Ok(applied)
}

/// Sets brightness across all visible monitors (Link all displays).
#[tauri::command]
pub fn set_all_brightness(
    app: AppHandle,
    state: State<'_, AppState>,
    brightness: u32,
) -> Vec<(String, u32)> {
    let hidden = {
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        crate::hidden_monitor_ids(&cfg)
    };
    let updated = state
        .manager
        .set_all_brightness_filtered(brightness.min(100), &hidden);
    let _ = app.emit("monitors-updated", state.manager.list_cached());
    updated
}

/// Sets a DDC/CI VCP feature (contrast, volume, input_source, power_mode).
#[tauri::command]
pub fn set_vcp(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    feature: VcpCode,
    value: u32,
) -> Result<(), String> {
    state
        .manager
        .set_vcp(&monitor_id, feature, value)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("monitors-updated", state.manager.list_cached());
    Ok(())
}

/// Returns common MCCS input source codes & labels for the UI dropdown.
#[tauri::command]
pub fn list_input_sources() -> Vec<(u32, String)> {
    COMMON_INPUT_SOURCES
        .iter()
        .map(|opt| (opt.code, opt.label.to_string()))
        .collect()
}

/// Returns the current application configuration.
#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state
        .config
        .read()
        .map(|c| c.clone())
        .unwrap_or_default()
}

/// Persists updated configuration, rebinds hotkeys, and syncs live backend flags.
#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let (prev_autostart, prev_gamma) = state
        .config
        .read()
        .map(|c| (c.autostart, c.gamma_fallback_enabled))
        .unwrap_or((false, false));

    if config.autostart != prev_autostart {
        autostart::set_autostart(config.autostart).map_err(|e| e.to_string())?;
    }

    state.manager.set_debounce_ms(config.debounce_ms);
    state
        .manager
        .set_sdr_replaces_primary(config.sdr_replaces_primary);
    state
        .manager
        .set_gamma_fallback_enabled(config.gamma_fallback_enabled);

    if let Ok(guard) = state.event_handle.lock() {
        if let Some(handle) = guard.as_ref() {
            handle.set_taskbar_wheel_enabled(config.taskbar_wheel_enabled);
        }
    }

    store::save_config(&config).map_err(|e| e.to_string())?;

    if let Ok(mut guard) = state.config.write() {
        *guard = config.clone();
    }

    if let Err(e) = hotkeys::reload_hotkeys(&app, &config.hotkeys) {
        tracing::warn!("Some hotkeys failed to register: {e}");
    }

    if config.gamma_fallback_enabled != prev_gamma {
        let m = state.manager.clone();
        let a = app.clone();
        std::thread::spawn(move || {
            let list = m.refresh();
            let _ = a.emit("monitors-updated", &list);
        });
    }

    let _ = app.emit("config-updated", &config);
    Ok(config)
}

/// Resizes the flyout window dynamically to fit the number of visible monitors.
#[tauri::command]
pub fn set_flyout_height(app: AppHandle, height: u32) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let clamped = height.clamp(140, 680);
        let scale = win.scale_factor().unwrap_or(1.0);
        let phys_w = (360.0 * scale) as u32;
        let phys_h = (clamped as f64 * scale) as u32;
        win.set_size(PhysicalSize::new(phys_w, phys_h))
            .map_err(|e| e.to_string())?;
        crate::tray::position_flyout_near_taskbar(&win);
    }
    Ok(())
}

/// Opens or focuses the Settings window.
#[tauri::command]
pub fn open_settings_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(
        &app,
        "settings",
        WebviewUrl::App("index.html#/settings".into()),
    )
    .title("Twinkle RS — Settings")
    .inner_size(720.0, 540.0)
    .min_inner_size(600.0, 440.0)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| e.to_string())?;

    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

/// Helper to build a map of monitor_id -> brightness for idle restore.
pub fn snapshot_brightness(monitors: &[MonitorInfo]) -> HashMap<String, u32> {
    monitors
        .iter()
        .map(|m| (m.id.clone(), m.brightness))
        .collect()
}
