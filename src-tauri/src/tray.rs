use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};
use twinkle_config::TrayIconStyle;

use crate::i18n::{self, Locale};
use crate::{commands, theme, tray_icons, AppState};

pub const MAIN_TRAY_ID: &str = "main-tray";
const BLUR_DOWN_SUPPRESS_MS: u64 = 300;
const BLUR_UP_SUPPRESS_MS: u64 = 350;

/// Prevents Windows tray click-to-close race where clicking the tray icon first fires
/// `WindowEvent::Focused(false)` (hiding the flyout) and then fires `TrayIconEvent::Click`
/// which would otherwise immediately re-open it.
#[derive(Debug, Default)]
pub struct TrayClickGate {
    last_blur_hide: Option<Instant>,
    suppress_next_up: bool,
    last_anchor: Option<(i32, i32)>,
}

impl TrayClickGate {
    pub fn on_blur_hide(&mut self, now: Instant) {
        self.last_blur_hide = Some(now);
    }

    pub fn on_explicit_hide(&mut self) {
        self.last_blur_hide = None;
        self.suppress_next_up = false;
    }

    pub fn last_anchor(&self) -> Option<(i32, i32)> {
        self.last_anchor
    }

    /// Returns `true` if the flyout should be hidden immediately on mouse-down.
    pub fn on_left_down(&mut self, currently_visible: bool, now: Instant, anchor: (i32, i32)) -> bool {
        self.last_anchor = Some(anchor);
        let recently_blurred = self
            .last_blur_hide
            .map(|t| now.saturating_duration_since(t) <= Duration::from_millis(BLUR_DOWN_SUPPRESS_MS))
            .unwrap_or(false);
        if currently_visible || recently_blurred {
            self.suppress_next_up = true;
            self.last_blur_hide = None;
            currently_visible
        } else {
            self.suppress_next_up = false;
            false
        }
    }

    /// Returns `true` if the flyout should be shown on mouse-up.
    pub fn on_left_up(&mut self, currently_visible: bool, now: Instant, anchor: (i32, i32)) -> bool {
        self.last_anchor = Some(anchor);
        if self.suppress_next_up {
            self.suppress_next_up = false;
            return false;
        }
        if currently_visible {
            self.last_blur_hide = None;
            return false;
        }
        let recently_blurred = self
            .last_blur_hide
            .take()
            .map(|t| now.saturating_duration_since(t) <= Duration::from_millis(BLUR_UP_SUPPRESS_MS))
            .unwrap_or(false);
        !recently_blurred
    }
}

/// Pure multi-monitor, taskbar-edge-aware positioning math using `work_area()` bounds.
///
/// Preserves negative coordinates for monitors positioned left of or above the primary monitor.
#[allow(clippy::too_many_arguments)]
pub fn compute_flyout_position(
    mon_pos: (i32, i32),
    mon_size: (u32, u32),
    work_pos: (i32, i32),
    work_size: (u32, u32),
    scale: f64,
    win_w: i32,
    win_h: i32,
    anchor: Option<(i32, i32)>,
) -> (i32, i32) {
    let margin = (12.0 * scale).round() as i32;

    let mon_left = mon_pos.0;
    let mon_top = mon_pos.1;
    let mon_right = mon_left + mon_size.0 as i32;
    let mon_bottom = mon_top + mon_size.1 as i32;

    let work_left = work_pos.0;
    let work_top = work_pos.1;
    let work_right = work_left + work_size.0 as i32;
    let work_bottom = work_top + work_size.1 as i32;

    let top_inset = work_top - mon_top;
    let bottom_inset = mon_bottom - work_bottom;
    let left_inset = work_left - mon_left;
    let right_inset = mon_right - work_right;

    let min_x = work_left + margin;
    let max_x = (work_right - win_w - margin).max(min_x);
    let min_y = work_top + margin;
    let max_y = (work_bottom - win_h - margin).max(min_y);

    let horizontal_from_anchor = |default_x: i32| -> i32 {
        match anchor {
            Some((ax, _)) => (ax - win_w / 2).clamp(min_x, max_x),
            None => default_x.clamp(min_x, max_x),
        }
    };

    let (raw_x, raw_y) = if top_inset > 0 && top_inset >= bottom_inset && top_inset >= left_inset && top_inset >= right_inset {
        // Top taskbar
        (horizontal_from_anchor(work_right - win_w - margin), work_top + margin)
    } else if left_inset > 0 && left_inset >= right_inset && left_inset >= bottom_inset {
        // Left taskbar
        let y = anchor
            .map(|(_, ay)| ay - win_h / 2)
            .unwrap_or(work_bottom - win_h - margin);
        (work_left + margin, y)
    } else if right_inset > 0 && right_inset >= bottom_inset {
        // Right taskbar
        let y = anchor
            .map(|(_, ay)| ay - win_h / 2)
            .unwrap_or(work_bottom - win_h - margin);
        (work_right - win_w - margin, y)
    } else {
        // Bottom taskbar (standard) or auto-hide taskbar
        (horizontal_from_anchor(work_right - win_w - margin), work_bottom - win_h - margin)
    };

    (raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y))
}

fn build_tray_menu(app: &AppHandle, locale: Locale) -> tauri::Result<Menu<tauri::Wry>> {
    use tauri::menu::{PredefinedMenuItem, Submenu};

    let p100 = MenuItem::with_id(app, "preset-100", "100%", true, None::<&str>)?;
    let p75 = MenuItem::with_id(app, "preset-75", "75%", true, None::<&str>)?;
    let p50 = MenuItem::with_id(app, "preset-50", "50%", true, None::<&str>)?;
    let p25 = MenuItem::with_id(app, "preset-25", "25%", true, None::<&str>)?;
    let p0 = MenuItem::with_id(app, "preset-0", "0%", true, None::<&str>)?;
    let presets = Submenu::with_items(
        app,
        i18n::menu_presets(locale),
        true,
        &[&p100, &p75, &p50, &p25, &p0],
    )?;

    let standby_i = MenuItem::with_id(app, "standby", i18n::menu_standby(locale), true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let refresh_i = MenuItem::with_id(app, "refresh", i18n::menu_refresh(locale), true, None::<&str>)?;
    let settings_i = MenuItem::with_id(app, "settings", i18n::menu_settings(locale), true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_i = MenuItem::with_id(app, "quit", i18n::menu_quit(locale), true, None::<&str>)?;
    Menu::with_items(
        app,
        &[&presets, &standby_i, &sep1, &refresh_i, &settings_i, &sep2, &quit_i],
    )
}

/// Builds the system tray icon with left-click race-free toggle and right-click context menu.
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let (style, locale, taskbar_is_light) = {
        let state = app.state::<AppState>();
        let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
        let sys_theme = theme::resolve_system_theme(cfg.theme);
        (
            cfg.tray_icon,
            i18n::resolve_locale(cfg.language),
            sys_theme.taskbar_is_light,
        )
    };

    let menu = build_tray_menu(app, locale)?;
    let icon = tray_icons::render_tray_icon(style, taskbar_is_light);

    TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .icon(icon)
        .tooltip(i18n::tray_tooltip(locale))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(level_str) = id.strip_prefix("preset-") {
                if let Ok(level) = level_str.parse::<u32>() {
                    let updated = crate::brightness::set_all_logical(app, level);
                    let snapshot = crate::brightness::emit_monitors_updated(app);
                    if !updated.is_empty() {
                        let cfg = app
                            .state::<AppState>()
                            .config
                            .read()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        let items = crate::build_osd_items(&snapshot, &cfg, &updated);
                        crate::osd::show_osd(app, items, None);
                    }
                }
                return;
            }
            match id {
                "standby" => {
                    let state = app.state::<AppState>();
                    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
                    let hidden = crate::hidden_monitor_ids(&cfg);
                    for mon in state.manager.list_cached() {
                        if !hidden.contains(&mon.id) {
                            let _ = state.manager.set_vcp(
                                &mon.id,
                                twinkle_core::VcpCode::PowerMode,
                                0x04,
                            );
                        }
                    }
                    let locale = i18n::resolve_locale(cfg.language);
                    crate::osd::show_osd(
                        app,
                        Vec::new(),
                        Some(i18n::osd_standby_sent(locale).to_string()),
                    );
                }
                "refresh" => {
                    crate::spawn_refresh_async(app);
                }
                "settings" => {
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = commands::open_settings_window(h).await;
                    });
                }
                "quit" => {
                    let state = app.state::<AppState>();
                    state.manager.shutdown();
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state,
                position,
                ..
            } = event
            {
                let app = tray.app_handle();
                let anchor = (position.x.round() as i32, position.y.round() as i32);
                handle_tray_left_click(app, button_state, anchor);
            }
        })
        .build(app)?;

    Ok(())
}

fn handle_tray_left_click(app: &AppHandle, button_state: MouseButtonState, anchor: (i32, i32)) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let visible = win.is_visible().unwrap_or(false);
    let now = Instant::now();
    let gate_arc = app.state::<AppState>().tray_gate.clone();

    match button_state {
        MouseButtonState::Down => {
            let should_hide = gate_arc
                .lock()
                .map(|mut g| g.on_left_down(visible, now, anchor))
                .unwrap_or(false);
            if should_hide {
                let _ = win.hide();
            }
        }
        MouseButtonState::Up => {
            let should_show = gate_arc
                .lock()
                .map(|mut g| g.on_left_up(visible, now, anchor))
                .unwrap_or(!visible);
            if should_show {
                show_flyout(app, Some(anchor));
            } else if visible {
                let _ = win.hide();
            }
        }
    }
}

/// Refreshes the tray context menu and tooltip text for the active locale.
pub fn refresh_tray_menu(app: &AppHandle, locale: Locale) {
    if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, locale) {
            let _ = tray.set_menu(Some(menu));
        }
        let _ = tray.set_tooltip(Some(i18n::tray_tooltip(locale)));
    }
}

/// Updates the tray icon image live when icon style or Windows taskbar theme changes.
pub fn update_tray_icon(app: &AppHandle, style: TrayIconStyle, taskbar_is_light: bool) {
    if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
        let icon = tray_icons::render_tray_icon(style, taskbar_is_light);
        let _ = tray.set_icon(Some(icon));
    }
}

/// Finds the monitor containing `anchor`, falling back to current or primary monitor.
pub fn find_target_monitor(win: &WebviewWindow, anchor: Option<(i32, i32)>) -> Option<Monitor> {
    if let Some((ax, ay)) = anchor {
        if let Ok(monitors) = win.available_monitors() {
            for mon in monitors {
                let pos = mon.position();
                let size = mon.size();
                if ax >= pos.x
                    && ax < pos.x + size.width as i32
                    && ay >= pos.y
                    && ay < pos.y + size.height as i32
                {
                    return Some(mon);
                }
            }
        }
    }
    win.current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten())
}

/// Positions the flyout cleanly inside the target monitor's `work_area()` near the taskbar.
pub fn position_flyout_for_anchor(
    win: &WebviewWindow,
    anchor: Option<(i32, i32)>,
    explicit_size: Option<(u32, u32)>,
) {
    let Some(monitor) = find_target_monitor(win, anchor) else {
        return;
    };
    let scale = monitor.scale_factor();
    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let work = monitor.work_area();

    let (win_w, win_h) = match explicit_size {
        Some((w, h)) => (w as i32, h as i32),
        None => {
            let s = win.outer_size().unwrap_or(PhysicalSize::new(
                (360.0 * scale) as u32,
                (260.0 * scale) as u32,
            ));
            (s.width as i32, s.height as i32)
        }
    };

    let (x, y) = compute_flyout_position(
        (mon_pos.x, mon_pos.y),
        (mon_size.width, mon_size.height),
        (work.position.x, work.position.y),
        (work.size.width, work.size.height),
        scale,
        win_w,
        win_h,
        anchor,
    );

    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Shows, positions, focuses, and notifies the main flyout window.
pub fn show_flyout(app: &AppHandle, anchor: Option<(i32, i32)>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<AppState>();
    let effective_anchor = anchor.or_else(|| {
        state.tray_gate.lock().ok().and_then(|g| g.last_anchor())
    });
    if let Ok(mut ts) = state.last_shown.lock() {
        *ts = Instant::now();
    }
    position_flyout_for_anchor(&win, effective_anchor, None);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit_to("main", "flyout-shown", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_click_gate_prevents_blur_reopen_race() {
        let mut gate = TrayClickGate::default();
        let t0 = Instant::now();

        // Flyout is open -> clicking tray icon blurs and hides at t0.
        gate.on_blur_hide(t0);
        // MouseDown arrives 40ms later while flyout is already hidden.
        let hide_on_down = gate.on_left_down(false, t0 + Duration::from_millis(40), (1800, 1060));
        assert!(!hide_on_down);
        // MouseUp arrives 90ms later -> must NOT immediately re-open.
        let show_on_up = gate.on_left_up(false, t0 + Duration::from_millis(90), (1800, 1060));
        assert!(!show_on_up);

        // Next clean click after grace period opens normally.
        let t1 = t0 + Duration::from_millis(600);
        assert!(!gate.on_left_down(false, t1, (1800, 1060)));
        assert!(gate.on_left_up(false, t1 + Duration::from_millis(40), (1800, 1060)));

        // Clicking while still visible hides on down and suppresses up.
        let t2 = t1 + Duration::from_secs(2);
        assert!(gate.on_left_down(true, t2, (1800, 1060)));
        assert!(!gate.on_left_up(false, t2 + Duration::from_millis(40), (1800, 1060)));
    }

    #[test]
    fn flyout_position_preserves_negative_coordinates_on_left_monitor() {
        // Secondary monitor at x=-1920..0, bottom taskbar of 48px.
        let (x, y) = compute_flyout_position(
            (-1920, 0),
            (1920, 1080),
            (-1920, 0),
            (1920, 1032),
            1.0,
            360,
            260,
            Some((-120, 1060)),
        );
        assert!(x < 0);
        assert_eq!(x, -300); // centered around -120
        assert_eq!(y, 1032 - 260 - 12);
    }

    #[test]
    fn flyout_position_respects_top_and_left_taskbars() {
        // Top taskbar (work_y = 48)
        let (tx, ty) = compute_flyout_position(
            (0, 0),
            (1920, 1080),
            (0, 48),
            (1920, 1032),
            1.0,
            360,
            260,
            Some((1880, 24)),
        );
        assert_eq!(tx, 1920 - 360 - 12);
        assert_eq!(ty, 48 + 12);

        // Left taskbar (work_x = 64)
        let (lx, ly) = compute_flyout_position(
            (0, 0),
            (1920, 1080),
            (64, 0),
            (1856, 1080),
            1.0,
            360,
            260,
            Some((32, 950)),
        );
        assert_eq!(lx, 64 + 12);
        assert_eq!(ly, 1080 - 260 - 12);
    }
}
