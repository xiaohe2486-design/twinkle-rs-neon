use std::time::Instant;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};

use crate::commands;

/// Builds the system tray icon with left-click flyout toggle and right-click context menu.
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let refresh_i = MenuItem::with_id(app, "refresh", "Refresh Displays", true, None::<&str>)?;
    let settings_i = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit Twinkle RS", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&refresh_i, &settings_i, &quit_i])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Twinkle RS — Display Brightness")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "refresh" => {
                let state = app.state::<crate::AppState>();
                let list = state.manager.refresh();
                let _ = tauri::Emitter::emit(app, "monitors-updated", &list);
            }
            "settings" => {
                let _ = commands::open_settings_window(app.clone());
            }
            "quit" => {
                let state = app.state::<crate::AppState>();
                state.manager.shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                toggle_flyout(app);
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

/// Toggles the main brightness flyout above the Windows system tray.
pub fn toggle_flyout(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };

    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    } else {
        if let Ok(mut ts) = app.state::<crate::AppState>().last_shown.lock() {
            *ts = Instant::now();
        }
        position_flyout_near_taskbar(&win);
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Positions the flyout cleanly at the bottom-right corner above the Windows 11 taskbar.
pub fn position_flyout_near_taskbar(win: &WebviewWindow) {
    let Ok(Some(monitor)) = win.primary_monitor() else {
        return;
    };
    let screen_size = monitor.size();
    let screen_pos = monitor.position();
    let scale = monitor.scale_factor();

    let win_size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(
        (360.0 * scale) as u32,
        (260.0 * scale) as u32,
    ));

    let margin = (12.0 * scale) as i32;
    let taskbar_offset = (56.0 * scale) as i32;

    let x = screen_pos.x + screen_size.width as i32 - win_size.width as i32 - margin;
    let y = screen_pos.y + screen_size.height as i32 - win_size.height as i32 - taskbar_offset;

    let _ = win.set_position(PhysicalPosition::new(x.max(0), y.max(0)));
}
