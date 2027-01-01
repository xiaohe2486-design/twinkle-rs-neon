//! Independent focusless, click-through, fullscreen-aware OSD overlay controller.
//!
//! Uses `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`
//! and `SetWindowPos(..., SWP_NOACTIVATE | SWP_SHOWWINDOW)` on Windows so rapid
//! brightness hotkeys never steal focus or minimize exclusive fullscreen games.

use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use tracing::debug;
use twinkle_config::OsdPosition;
use twinkle_core::MonitorBackend;

use crate::AppState;

const OSD_WIDTH_LOGICAL: f64 = 296.0;
const OSD_EDGE_MARGIN_LOGICAL: f64 = 24.0;
const OSD_BOTTOM_CENTER_MARGIN_LOGICAL: f64 = 56.0;

#[derive(Debug, Clone, Serialize)]
pub struct OsdItem {
    pub id: String,
    pub name: String,
    pub brightness: u32,
    pub backend: MonitorBackend,
    pub hdr_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OsdPayload {
    pub items: Vec<OsdItem>,
    pub notice: Option<String>,
}

#[derive(Clone, Default)]
pub struct OsdController {
    seq: Arc<AtomicU64>,
    latest_payload: Arc<Mutex<Option<OsdPayload>>>,
}

impl OsdController {
    pub fn latest_payload(&self) -> Option<OsdPayload> {
        self.latest_payload.lock().ok().and_then(|g| g.clone())
    }
}

/// Shows or updates the OSD overlay for `items` (or a brief `notice`).
pub fn show_osd(app: &AppHandle, items: Vec<OsdItem>, notice: Option<String>) {
    let osd_cfg = {
        let state = app.state::<AppState>();
        let cfg = state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.osd.clone()
    };

    if !osd_cfg.enabled {
        return;
    }

    if osd_cfg.hide_in_fullscreen && twinkle_core::is_exclusive_fullscreen() {
        debug!("Suppressing OSD popup while exclusive fullscreen app is active");
        return;
    }

    let seq = app
        .state::<AppState>()
        .osd
        .seq
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    let duration = Duration::from_millis(osd_cfg.duration_ms.clamp(400, 6000));
    let position = osd_cfg.position;
    let payload = OsdPayload { items, notice };
    let payload_store = Arc::clone(&app.state::<AppState>().osd.latest_payload);
    if let Ok(mut guard) = payload_store.lock() {
        *guard = Some(payload.clone());
    }

    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        show_osd_on_main_thread(&handle, payload, position);
    });

    let hide_app = app.clone();
    let seq_ref = Arc::clone(&app.state::<AppState>().osd.seq);
    let _ = thread::Builder::new()
        .name("twinkle-osd-timer".to_string())
        .spawn(move || {
            thread::sleep(duration);
            if seq_ref.load(Ordering::SeqCst) == seq {
                if let Ok(mut guard) = payload_store.lock() {
                    *guard = None;
                }
                let target = hide_app.clone();
                let _ = hide_app.run_on_main_thread(move || {
                    if let Some(win) = target.get_webview_window("osd") {
                        hide_osd_window(&win);
                    }
                });
            }
        });
}

fn show_osd_on_main_thread(app: &AppHandle, payload: OsdPayload, position: OsdPosition) {
    let item_count = payload.items.len();
    let logical_h = if item_count == 0 {
        48.0
    } else {
        (16.0 + item_count as f64 * 40.0 + (item_count.saturating_sub(1) as f64) * 8.0)
            .clamp(56.0, 280.0)
    };

    let win = if let Some(existing) = app.get_webview_window("osd") {
        existing
    } else {
        match WebviewWindowBuilder::new(app, "osd", WebviewUrl::App("index.html#/osd".into()))
            .title("Twinkle RS OSD")
            .inner_size(OSD_WIDTH_LOGICAL, logical_h)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .build()
        {
            Ok(w) => {
                let _ = w.set_ignore_cursor_events(true);
                #[cfg(windows)]
                crate::theme::apply_dwm_corner_preference(&w, false);
                w
            }
            Err(e) => {
                debug!("Failed to create OSD window: {e}");
                return;
            }
        }
    };

    let _ = win.set_ignore_cursor_events(true);

    let (x, y, phys_w, phys_h) = compute_osd_geometry(&win, OSD_WIDTH_LOGICAL, logical_h, position);
    let _ = win.set_size(PhysicalSize::new(phys_w, phys_h));
    let _ = win.set_position(PhysicalPosition::new(x, y));

    #[cfg(windows)]
    show_noactivate_topmost(&win, x, y, phys_w as i32, phys_h as i32);

    #[cfg(not(windows))]
    let _ = win.show();

    let _ = app.emit_to("osd", "osd-update", &payload);
}

fn compute_osd_geometry(
    win: &tauri::WebviewWindow,
    logical_w: f64,
    logical_h: f64,
    position: OsdPosition,
) -> (i32, i32, u32, u32) {
    let Ok(Some(monitor)) = win.primary_monitor() else {
        return (100, 100, logical_w as u32, logical_h as u32);
    };
    let scale = monitor.scale_factor();
    let wa = monitor.work_area();
    let phys_w = (logical_w * scale).round() as u32;
    let phys_h = (logical_h * scale).round() as u32;
    let margin = (OSD_EDGE_MARGIN_LOGICAL * scale).round() as i32;
    let bottom_center_margin = (OSD_BOTTOM_CENTER_MARGIN_LOGICAL * scale).round() as i32;

    let wa_x = wa.position.x;
    let wa_y = wa.position.y;
    let wa_w = wa.size.width as i32;
    let wa_h = wa.size.height as i32;

    let (x, y) = match position {
        OsdPosition::TopLeft => (wa_x + margin, wa_y + margin),
        OsdPosition::TopCenter => (wa_x + (wa_w - phys_w as i32) / 2, wa_y + margin),
        OsdPosition::TopRight => (wa_x + wa_w - phys_w as i32 - margin, wa_y + margin),
        OsdPosition::BottomLeft => (wa_x + margin, wa_y + wa_h - phys_h as i32 - margin),
        OsdPosition::BottomCenter => (
            wa_x + (wa_w - phys_w as i32) / 2,
            wa_y + wa_h - phys_h as i32 - bottom_center_margin,
        ),
        OsdPosition::BottomRight => (
            wa_x + wa_w - phys_w as i32 - margin,
            wa_y + wa_h - phys_h as i32 - margin,
        ),
    };

    (x, y, phys_w, phys_h)
}

fn hide_osd_window(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

        if let Ok(raw_hwnd) = win.hwnd() {
            // SAFETY: Valid HWND owned by our Tauri webview window on the main UI thread.
            // Call SW_HIDE directly because `show_noactivate_topmost` bypasses tao's cached visibility flag.
            unsafe {
                let _ = ShowWindow(HWND(raw_hwnd.0), SW_HIDE);
            }
        }
    }
    let _ = win.hide();
}

#[cfg(windows)]
fn show_noactivate_topmost(win: &tauri::WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT,
    };

    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);

    // SAFETY: Valid HWND owned by our Tauri webview window on the main UI thread.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | extra);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
