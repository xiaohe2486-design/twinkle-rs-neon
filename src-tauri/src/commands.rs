use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Manager, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};
use twinkle_config::{autostart, logging, solar, store, AppConfig, CurvePoint};
use twinkle_core::{MonitorInfo, VcpCode, VcpValue, COMMON_INPUT_SOURCES};

use crate::theme::SystemThemeInfo;
use crate::{brightness, collect_monitor_overrides, hotkeys, i18n, osd, theme, tray, AppState};

#[derive(Debug, Clone, Serialize)]
pub struct SolarPreview {
    pub sunrise_hhmm: String,
    pub sunset_hhmm: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsInfo {
    pub version: String,
    pub portable_mode: bool,
    pub safe_mode: bool,
    pub config_path: String,
    pub log_path: String,
    pub monitor_count: usize,
}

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

/// Sets logical brightness (`0..=100`) for a single display via unified curve/remap logic.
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
    brightness::cancel_active_fade(&app);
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

/// Writes an arbitrary numeric DDC/CI VCP feature code.
#[tauri::command]
pub fn set_vcp_raw(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    code: u8,
    value: u32,
) -> Result<(), String> {
    state
        .manager
        .set_vcp(&monitor_id, VcpCode::Custom(code), value)
        .map_err(|e| e.to_string())?;
    brightness::emit_monitors_updated(&app);
    Ok(())
}

/// Reads an arbitrary numeric DDC/CI VCP feature code off the UI thread.
#[tauri::command]
pub async fn read_vcp_raw(
    state: State<'_, AppState>,
    monitor_id: String,
    code: u8,
) -> Result<VcpValue, String> {
    let manager = state.manager.clone();
    tauri::async_runtime::spawn_blocking(move || manager.get_vcp_raw(&monitor_id, code))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Reads raw MCCS capabilities string for diagnostics off the UI thread.
#[tauri::command]
pub async fn get_monitor_capabilities(
    state: State<'_, AppState>,
    monitor_id: String,
) -> Result<String, String> {
    let manager = state.manager.clone();
    tauri::async_runtime::spawn_blocking(move || manager.get_capabilities(&monitor_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Returns today's NOAA sunrise/sunset preview for the given coordinates.
#[tauri::command]
pub fn get_solar_preview(latitude: f64, longitude: f64) -> Option<SolarPreview> {
    let loc = twinkle_config::SolarLocationConfig {
        latitude,
        longitude,
    };
    solar::today_solar_times(&loc).map(|t| SolarPreview {
        sunrise_hhmm: solar::format_minutes_hhmm(t.sunrise_minutes),
        sunset_hhmm: solar::format_minutes_hhmm(t.sunset_minutes),
    })
}

/// Displays a focusless OSD preview popup using current settings.
#[tauri::command]
pub fn test_osd(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let hidden = crate::hidden_monitor_ids(&cfg);
    let projected = state
        .logical_cache
        .project_monitors(state.manager.list_cached(), &cfg);
    let visible: Vec<(String, u32)> = projected
        .iter()
        .filter(|m| !hidden.contains(&m.id))
        .take(2)
        .map(|m| (m.id.clone(), m.brightness))
        .collect();
    if visible.is_empty() {
        let locale = i18n::resolve_locale(cfg.language);
        osd::show_osd(
            &app,
            Vec::new(),
            Some(i18n::osd_test_preview(locale).to_string()),
        );
    } else {
        let items = crate::build_osd_items(&projected, &cfg, &visible);
        osd::show_osd(&app, items, None);
    }
    Ok(())
}

/// Returns the latest active OSD payload so a newly mounted OSD webview can avoid first-show races.
#[tauri::command]
pub fn get_osd_payload(state: State<'_, AppState>) -> Option<crate::osd::OsdPayload> {
    state.osd.latest_payload()
}

/// Returns any global hotkey registration warnings from startup or the latest hotkey save.
#[tauri::command]
pub fn get_hotkey_warnings(state: State<'_, AppState>) -> Vec<String> {
    state
        .hotkey_warnings
        .lock()
        .map(|w| w.clone())
        .unwrap_or_default()
}

/// Returns runtime diagnostic metadata (paths, mode, version, monitor count).
#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> DiagnosticsInfo {
    let safe_mode = state
        .config
        .read()
        .map(|c| c.safe_mode)
        .unwrap_or(false);
    DiagnosticsInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        portable_mode: store::is_portable_mode(),
        safe_mode,
        config_path: store::config_path().display().to_string(),
        log_path: logging::log_path().display().to_string(),
        monitor_count: state.manager.list_cached().len(),
    }
}

/// Returns sorted executable basenames of currently visible top-level desktop apps.
#[tauri::command]
pub fn list_running_apps() -> Vec<String> {
    twinkle_core::list_running_window_processes()
}

/// Reads the trailing lines of `twinkle-rs.log`.
#[tauri::command]
pub fn read_log_tail(max_lines: Option<usize>) -> Result<String, String> {
    logging::read_log_tail(max_lines.unwrap_or(200).clamp(10, 1000)).map_err(|e| e.to_string())
}

/// Truncates `twinkle-rs.log` safely in place.
#[tauri::command]
pub fn clear_log() -> Result<(), String> {
    logging::clear_log().map_err(|e| e.to_string())
}

/// Opens the directory holding `config.json` and `twinkle-rs.log`.
#[tauri::command]
pub fn open_data_folder() -> Result<(), String> {
    let dir = store::config_path()
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Ok(())
    }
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
    let (mode, ui_style, use_acrylic) = state
        .config
        .read()
        .map(|c| (c.theme, c.ui_style, c.use_acrylic))
        .unwrap_or_default();
    theme::resolve_system_theme(mode, ui_style, use_acrylic)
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

type CurveMap = HashMap<String, (u32, u32, Vec<CurvePoint>)>;

/// Persists updated configuration, rebinds hotkeys, and syncs live theme, tray, and backend flags.
#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let (
        prev_autostart,
        prev_gamma,
        prev_gamma_ov,
        prev_safe_mode,
        prev_hotkeys,
        prev_theme,
        prev_ui_style,
        prev_use_acrylic,
        prev_icon,
        prev_lang,
        prev_curves,
    ) = state
        .config
        .read()
        .map(|c| {
            let curves: CurveMap = c
                .monitors
                .iter()
                .map(|(id, p)| (id.clone(), (p.min_remap, p.max_remap, p.calibration_curve.clone())))
                .collect();
            let (_, gamma_ov) = collect_monitor_overrides(&c);
            (
                c.autostart,
                c.gamma_fallback_enabled,
                gamma_ov,
                c.safe_mode,
                c.hotkeys.clone(),
                c.theme,
                c.ui_style,
                c.use_acrylic,
                c.tray_icon,
                c.language,
                curves,
            )
        })
        .unwrap_or_default();

    if config.autostart != prev_autostart {
        autostart::set_autostart(config.autostart).map_err(|e| e.to_string())?;
    }

    let (next_sdr_ov, next_gamma_ov) = collect_monitor_overrides(&config);
    state.manager.set_debounce_ms(config.debounce_ms);
    state
        .manager
        .set_sdr_replaces_primary(config.sdr_replaces_primary);
    state
        .manager
        .set_gamma_fallback_enabled(config.gamma_fallback_enabled);
    state.manager.set_safe_mode(config.safe_mode);
    state
        .manager
        .set_ddc_timing(config.ddc_retries, config.ddc_retry_delay_ms);
    state
        .manager
        .set_monitor_overrides(next_sdr_ov, next_gamma_ov.clone());

    let want_fg = crate::wants_foreground_hook(&config);
    if let Ok(guard) = state.event_handle.lock() {
        if let Some(handle) = guard.as_ref() {
            handle.set_taskbar_wheel_enabled(!config.safe_mode && config.taskbar_wheel_enabled);
            handle.set_foreground_hook_enabled(want_fg);
        }
    }
    if !want_fg {
        if let Ok(mut eng) = state.app_profiles.lock() {
            eng.reset();
        }
    }

    store::save_config(&config).map_err(|e| e.to_string())?;

    if let Ok(mut guard) = state.config.write() {
        *guard = config.clone();
    }

    if config.safe_mode != prev_safe_mode || config.hotkeys != prev_hotkeys {
        let warnings = if config.safe_mode {
            hotkeys::reload_hotkeys(&app, &[])
        } else {
            hotkeys::reload_hotkeys(&app, &config.hotkeys)
        };
        if !warnings.is_empty() {
            tracing::warn!("Some hotkeys failed to register: {}", warnings.join("; "));
        }
        if let Ok(mut w) = state.hotkey_warnings.lock() {
            *w = warnings.clone();
        }
        let _ = tauri::Emitter::emit(&app, "hotkey-warnings-updated", &warnings);
    }

    let next_curves: CurveMap = config
        .monitors
        .iter()
        .map(|(id, p)| (id.clone(), (p.min_remap, p.max_remap, p.calibration_curve.clone())))
        .collect();
    if next_curves != prev_curves {
        state.logical_cache.invalidate_all();
        brightness::emit_monitors_updated(&app);
    }

    if config.theme != prev_theme
        || config.ui_style != prev_ui_style
        || config.use_acrylic != prev_use_acrylic
        || config.tray_icon != prev_icon
    {
        let sys_theme =
            theme::apply_window_theme(&app, config.theme, config.ui_style, config.use_acrylic);
        tray::update_tray_icon(&app, config.tray_icon, sys_theme.taskbar_is_light);
        if config.ui_style != prev_ui_style {
            if let Some(win) = app.get_webview_window("main") {
                let anchor = state.tray_gate.lock().ok().and_then(|g| g.last_anchor());
                tray::position_flyout_for_anchor(&win, anchor, None);
            }
        }
    }

    if config.language != prev_lang {
        let locale = i18n::resolve_locale(config.language);
        tray::refresh_tray_menu(&app, locale);
        if let Some(settings_win) = app.get_webview_window("settings") {
            let _ = settings_win.set_title(i18n::settings_window_title(locale));
        }
    }

    if config.gamma_fallback_enabled != prev_gamma
        || next_gamma_ov != prev_gamma_ov
        || config.safe_mode != prev_safe_mode
    {
        crate::spawn_refresh_async(&app);
    }

    let _ = tauri::Emitter::emit(&app, "config-updated", &config);
    Ok(config)
}

/// Resizes the flyout window dynamically using official Twinkle Tray widths and target monitor DPI.
#[tauri::command]
pub fn set_flyout_height(
    app: AppHandle,
    state: State<'_, AppState>,
    height: u32,
) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let (mode, ui_style, use_acrylic) = state
            .config
            .read()
            .map(|c| (c.theme, c.ui_style, c.use_acrylic))
            .unwrap_or_default();
        let is_win11 =
            theme::resolve_system_theme(mode, ui_style, use_acrylic).effective_ui_style == "win11";

        let anchor = state.tray_gate.lock().ok().and_then(|g| g.last_anchor());
        let scale = tray::find_target_monitor(&win, anchor)
            .map(|m| m.scale_factor())
            .or_else(|| win.scale_factor().ok())
            .unwrap_or(1.0);
        let logical_w = if is_win11 { 380.0 } else { 356.0 };
        let logical_h = (height + if is_win11 { 24 } else { 0 }).clamp(96, 720) as f64;
        let phys_w = (logical_w * scale).round() as u32;
        let phys_h = (logical_h * scale).round() as u32;
        win.set_size(PhysicalSize::new(phys_w, phys_h))
            .map_err(|e| e.to_string())?;
        tray::position_flyout_for_anchor(&win, anchor, Some((phys_w, phys_h)));
    }
    Ok(())
}

/// Opens or focuses the frameless official-style Settings window asynchronously.
/// Closing the Settings window destroys its WebView2 completely to minimize idle RAM.
#[tauri::command]
pub async fn open_settings_window(app: AppHandle) -> Result<(), String> {
    let (mode, ui_style, use_acrylic, lang) = {
        let state = app.state::<AppState>();
        state
            .config
            .read()
            .map(|c| (c.theme, c.ui_style, c.use_acrylic, c.language))
            .unwrap_or_default()
    };
    let locale = i18n::resolve_locale(lang);

    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.unminimize();
        let _ = existing.set_title(i18n::settings_window_title(locale));
        theme::apply_window_theme(&app, mode, ui_style, use_acrylic);
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(
        &app,
        "settings",
        WebviewUrl::App("index.html#/settings".into()),
    )
    .title(i18n::settings_window_title(locale))
    .inner_size(1024.0, 720.0)
    .min_inner_size(600.0, 450.0)
    .decorations(false)
    .transparent(true)
    .maximizable(true)
    .minimizable(true)
    .resizable(true)
    .visible(false)
    .center()
    .build()
    .map_err(|e| e.to_string())?;

    theme::apply_window_theme(&app, mode, ui_style, use_acrylic);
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
