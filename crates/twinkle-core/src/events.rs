//! Windows system event listeners:
//! - Display topology changes (`WM_DISPLAYCHANGE`) & sleep/wake resume (`WM_POWERBROADCAST`)
//! - User idle duration (`GetLastInputInfo`)
//! - Taskbar scroll wheel hook (`WH_MOUSE_LL` hit-testing `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`)

use std::sync::Arc;

/// High-level system events forwarded to the application layer.
#[derive(Debug, Clone)]
pub enum SystemEvent {
    /// Monitors were plugged, unplugged, or resolution/topology changed.
    DisplayChanged,
    /// System resumed from sleep/hibernation; DDC/CI handles should be refreshed.
    PowerResume,
    /// User scrolled mouse wheel while hovering over the Windows taskbar.
    /// Positive delta = scroll up (brighter), negative = scroll down (dimmer).
    TaskbarWheel { delta: i32 },
}

/// Returns how many milliseconds have elapsed since the last keyboard/mouse input.
#[cfg(windows)]
pub fn get_idle_time_ms() -> u64 {
    use std::mem::size_of;
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut lii = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `lii.cbSize` is initialized to the exact struct size.
    if unsafe { GetLastInputInfo(&mut lii) }.as_bool() {
        let now = unsafe { GetTickCount() };
        u64::from(now.wrapping_sub(lii.dwTime))
    } else {
        0
    }
}

#[cfg(not(windows))]
pub fn get_idle_time_ms() -> u64 {
    0
}

/// Spawns a dedicated background thread running a Win32 message-only window
/// and optional `WH_MOUSE_LL` hook to observe display, power, and taskbar wheel events.
#[cfg(windows)]
pub fn spawn_system_event_listener(
    enable_taskbar_wheel: Arc<std::sync::atomic::AtomicBool>,
    callback: Arc<dyn Fn(SystemEvent) + Send + Sync>,
) {
    use std::sync::atomic::Ordering;
    use std::sync::OnceLock;
    use std::thread;
    use tracing::warn;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::PtInRect;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW,
        GetMessageW, GetWindowRect, RegisterClassW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, HHOOK, HWND_MESSAGE, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_DISPLAYCHANGE, WM_MOUSEWHEEL, WM_POWERBROADCAST,
        WNDCLASSW,
    };

    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

    struct GlobalHookCtx {
        callback: Arc<dyn Fn(SystemEvent) + Send + Sync>,
        enable_wheel: Arc<std::sync::atomic::AtomicBool>,
    }

    static HOOK_CTX: OnceLock<GlobalHookCtx> = OnceLock::new();
    let _ = HOOK_CTX.set(GlobalHookCtx {
        callback,
        enable_wheel: enable_taskbar_wheel,
    });

    fn is_point_over_taskbar(pt: POINT) -> bool {
        // SAFETY: `FindWindowW` and `GetWindowRect` take standard static UTF-16 class names.
        unsafe {
            for class_name in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
                if let Ok(hwnd) = FindWindowW(class_name, None) {
                    if !hwnd.0.is_null() {
                        let mut rect = RECT::default();
                        if GetWindowRect(hwnd, &mut rect).is_ok()
                            && PtInRect(&rect, pt).as_bool()
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_DISPLAYCHANGE => {
                if let Some(ctx) = HOOK_CTX.get() {
                    (ctx.callback)(SystemEvent::DisplayChanged);
                }
            }
            WM_POWERBROADCAST => {
                if wparam.0 == PBT_APMRESUMESUSPEND || wparam.0 == PBT_APMRESUMEAUTOMATIC {
                    if let Some(ctx) = HOOK_CTX.get() {
                        (ctx.callback)(SystemEvent::PowerResume);
                    }
                }
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe extern "system" fn mouse_hook_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 && wparam.0 as u32 == WM_MOUSEWHEEL {
            if let Some(ctx) = HOOK_CTX.get() {
                if ctx.enable_wheel.load(Ordering::Relaxed) {
                    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                    if is_point_over_taskbar(info.pt) {
                        let wheel_delta = ((info.mouseData >> 16) as i16) as i32;
                        if wheel_delta != 0 {
                            (ctx.callback)(SystemEvent::TaskbarWheel {
                                delta: if wheel_delta > 0 { 1 } else { -1 },
                            });
                        }
                    }
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    let _ = thread::Builder::new()
        .name("twinkle-win32-events".to_string())
        .spawn(move || unsafe {
            let hinstance = match GetModuleHandleW(None) {
                Ok(h) => h,
                Err(e) => {
                    warn!("GetModuleHandleW failed: {e}");
                    return;
                }
            };

            let class_name = w!("TwinkleRsEventWindow");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let _hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class_name,
                w!("TwinkleRsEventSink"),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinstance,
                None,
            );

            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hinstance, 0).ok();

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if let Some(h) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
        });
}

#[cfg(not(windows))]
pub fn spawn_system_event_listener(
    _enable_taskbar_wheel: Arc<std::sync::atomic::AtomicBool>,
    _callback: Arc<dyn Fn(SystemEvent) + Send + Sync>,
) {
}
