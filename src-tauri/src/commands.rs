use std::collections::HashMap;
use tauri::{AppHandle, Manager, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};
use twinkle_config::{autostart, store, AppConfig};
use twinkle_core::{MonitorInfo, VcpCode, COMMON_INPUT_SOURCES};

use crate::theme::SystemThemeInfo;
use crate::{brightness, hotkeys, i18n, theme, tray, AppState};

/// Returns all discovered monitors projected into unified logical `0..=100` space.
#[tauri::command]
pub fn list_monitors(state: State<'_, AppState>) -> Vec<MonitorInfo> {
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    state
        .logical_cache
        .project_monitors(state.manager.list_cached(), &cfg)
}

/// Forces a non-blocking CCD + WMI + DDC/CI hardware scan off the UI thread.
#[tauri::command]
pub async fn refresh_monitors(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<MonitorInfo>, String> {
    let manager = state.manager.clone();
    tauri::async_runtime::spawn_blocking(move || manager.refresh())
        .await
        .map_err(|e| e.to_string())?;
    state.logical_cache.invalidate_all();
    Ok(brightness::emit_monitors_updated(&app))
}

/// Sets logical brightness (`0..=100`) for a single display via unified remap logic.
#[tauri::command]
pub fn set_brightness(
    app: AppHandle,
    monitor_id: String,
    brightness: u32,
) -> Result<u32, String> {
    let applied = brightness::set_single_logical(&app, &monitor_id, brightness)?;
    brightness::emit_monitors_updated(&app);
    Ok(applied)
}

/// Explicitly sets Windows SDR content white level (`0..=100%`) on an HDR display.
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
    state.logical_cache.invalidate_monitor(&monitor_id);
    brightness::emit_monitors_updated(&app);
    Ok(applied)
}

/// Sets unified logical brightness across all visible monitors (Link all displays).
#[tauri::command]
pub fn set_all_brightness(app: AppHandle, brightness: u32) -> Vec<(String, u32)> {
    let updated = brightness::set_all_logical(&app, brightness);
    brightness::emit_monitors_updated(&app);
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
    brightness::emit_monitors_updated(&app);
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

/// Returns the current Windows theme, transparency, Accent palette, and system locale.
#[tauri::command]
pub fn get_system_theme(state: State<'_, AppState>) -> SystemThemeInfo {
    let mode = state.config.read().map(|c| c.theme).unwrap_or_default();
    theme::resolve_system_theme(mode)
}

/// Hides the main flyout explicitly (e.g. pressing `Esc`).
#[tauri::command]
pub fn hide_flyout(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut gate) = state.tray_gate.lock() {
        gate.on_explicit_hide();
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    Ok(())
}

/// Persists updated configuration, rebinds hotkeys, and syncs live theme, tray, and backend flags.
#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let (prev_autostart, prev_gamma, prev_theme, prev_icon, prev_lang, prev_remaps) = state
        .config
        .read()
        .map(|c| {
            let remaps: HashMap<String, (u32, u32)> = c
                .monitors
                .iter()
                .map(|(id, p)| (id.clone(), (p.min_remap, p.max_remap)))
                .collect();
            (
                c.autostart,
                c.gamma_fallback_enabled,
                c.theme,
                c.tray_icon,
                c.language,
                remaps,
            )
        })
        .unwrap_or_default();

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

    let next_remaps: HashMap<String, (u32, u32)> = config
        .monitors
        .iter()
        .map(|(id, p)| (id.clone(), (p.min_remap, p.max_remap)))
        .collect();
    if next_remaps != prev_remaps {
        state.logical_cache.invalidate_all();
        brightness::emit_monitors_updated(&app);
    }

    if config.theme != prev_theme || config.tray_icon != prev_icon {
        let sys_theme = theme::apply_window_theme(&app, config.theme);
        tray::update_tray_icon(&app, config.tray_icon, sys_theme.taskbar_is_light);
    }

    if config.language != prev_lang {
        let locale = i18n::resolve_locale(config.language);
        tray::refresh_tray_menu(&app, locale);
        if let Some(settings_win) = app.get_webview_window("settings") {
            let _ = settings_win.set_title(i18n::settings_window_title(locale));
        }
    }

    if config.gamma_fallback_enabled != prev_gamma {
        crate::spawn_refresh_async(&app);
    }

    let _ = tauri::Emitter::emit(&app, "config-updated", &config);
    Ok(config)
}

/// Resizes the flyout window dynamically using the target monitor's DPI scale and work area.
#[tauri::command]
pub fn set_flyout_height(
    app: AppHandle,
    state: State<'_, AppState>,
    height: u32,
) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let anchor = state.tray_gate.lock().ok().and_then(|g| g.last_anchor());
        let scale = tray::find_target_monitor(&win, anchor)
            .map(|m| m.scale_factor())
            .or_else(|| win.scale_factor().ok())
            .unwrap_or(1.0);
        let clamped = height.clamp(140, 680);
        let phys_w = (360.0 * scale).round() as u32;
        let phys_h = (clamped as f64 * scale).round() as u32;
        win.set_size(PhysicalSize::new(phys_w, phys_h))
            .map_err(|e| e.to_string())?;
        tray::position_flyout_for_anchor(&win, anchor, Some((phys_w, phys_h)));
    }
    Ok(())
}

/// Opens or focuses the Settings window with localized title and synced Windows theme.
#[tauri::command]
pub fn open_settings_window(app: AppHandle) -> Result<(), String> {
    let (mode, lang) = {
        let state = app.state::<AppState>();
        state
            .config
            .read()
            .map(|c| (c.theme, c.language))
            .unwrap_or_default()
    };
    let locale = i18n::resolve_locale(lang);

    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.set_title(i18n::settings_window_title(locale));
        let _ = existing.show();
        let _ = existing.set_focus();
        theme::apply_window_theme(&app, mode);
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(
        &app,
        "settings",
        WebviewUrl::App("index.html#/settings".into()),
    )
    .title(i18n::settings_window_title(locale))
    .inner_size(760.0, 580.0)
    .min_inner_size(620.0, 460.0)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| e.to_string())?;

    theme::apply_window_theme(&app, mode);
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
