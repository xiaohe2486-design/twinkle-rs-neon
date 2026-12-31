//! Windows system event listeners:
//! - Top-level hidden window receiving broadcast `WM_DISPLAYCHANGE` & `WM_POWERBROADCAST`
//! - Modern Standby wake detection via `RegisterPowerSettingNotification(GUID_CONSOLE_DISPLAY_STATE)`
//! - User idle duration (`GetLastInputInfo`)
//! - Exclusive fullscreen detection (`SHQueryUserNotificationState`)
//! - On-demand, occlusion-safe taskbar scroll wheel hook (`WH_MOUSE_LL` + `WindowFromPoint` / `GA_ROOT`)
//! - Asynchronous `mpsc` dispatch thread so Win32 callbacks return immediately.

use std::sync::Arc;

/// High-level system events forwarded to the application layer.
#[derive(Debug, Clone)]
pub enum SystemEvent {
    /// Monitors were plugged, unplugged, or resolution/topology changed.
    DisplayChanged,
    /// System resumed from sleep, hibernation, or Modern Standby screen-off.
    PowerResume,
    /// User scrolled mouse wheel while hovering over an unobstructed Windows taskbar.
    /// Positive delta = scroll up (brighter), negative = scroll down (dimmer).
    TaskbarWheel { delta: i32 },
    /// Windows theme, transparency, or accent colorization changed.
    ThemeChanged,
}

/// Control handle for dynamically enabling/disabling the taskbar wheel hook.
#[derive(Clone)]
pub struct SystemEventHandle {
    #[cfg(windows)]
    wheel_enabled: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(windows)]
    hwnd_raw: Arc<std::sync::atomic::AtomicIsize>,
}

impl SystemEventHandle {
    /// Dynamically attaches or detaches `WH_MOUSE_LL` on the Win32 listener thread.
    pub fn set_taskbar_wheel_enabled(&self, enabled: bool) {
        #[cfg(windows)]
        {
            use std::sync::atomic::Ordering;
            use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

            self.wheel_enabled.store(enabled, Ordering::Relaxed);
            let raw = self.hwnd_raw.load(Ordering::Relaxed);
            if raw != 0 {
                // SAFETY: `raw` points to our top-level hidden listener window.
                unsafe {
                    let _ = PostMessageW(
                        HWND(raw as *mut core::ffi::c_void),
                        WM_APP_SYNC_WHEEL,
                        WPARAM(usize::from(enabled)),
                        LPARAM(0),
                    );
                }
            }
        }
        #[cfg(not(windows))]
        let _ = enabled;
    }
}

#[cfg(windows)]
const WM_APP_SYNC_WHEEL: u32 = 0x8000 + 1; // WM_APP + 1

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

/// Returns true when Windows reports an exclusive fullscreen D3D game or busy presentation app.
#[cfg(windows)]
pub fn is_exclusive_fullscreen() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    // SAFETY: Standard stateless Win32 shell query.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY,
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn is_exclusive_fullscreen() -> bool {
    false
}

/// Spawns a dedicated Win32 listener thread (top-level hidden window for broadcast messages)
/// plus an async event dispatcher thread. `WH_MOUSE_LL` is only installed while wheel dimming is enabled.
#[cfg(windows)]
pub fn spawn_system_event_listener(
    initial_wheel_enabled: bool,
    callback: Arc<dyn Fn(SystemEvent) + Send + Sync>,
) -> SystemEventHandle {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{mpsc, OnceLock};
    use std::thread;
    use tracing::warn;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{
        RegisterPowerSettingNotification, UnregisterPowerSettingNotification, POWERBROADCAST_SETTING,
    };
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetAncestor,
        GetClassNameW, GetMessageW, RegisterClassW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, WindowFromPoint, DEVICE_NOTIFY_WINDOW_HANDLE, GA_ROOT, HHOOK, MSG,
        MSLLHOOKSTRUCT, PBT_POWERSETTINGCHANGE, WH_MOUSE_LL, WINDOW_EX_STYLE, WM_DISPLAYCHANGE,
        WM_MOUSEWHEEL, WM_POWERBROADCAST, WM_SETTINGCHANGE, WNDCLASSW, WS_OVERLAPPED,
    };

    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    const WM_DWMCOLORIZATIONCOLORCHANGED: u32 = 0x0320;

    struct GlobalHookCtx {
        tx: mpsc::Sender<SystemEvent>,
        enable_wheel: Arc<AtomicBool>,
    }

    static HOOK_CTX: OnceLock<GlobalHookCtx> = OnceLock::new();

    let wheel_enabled = Arc::new(AtomicBool::new(initial_wheel_enabled));
    let hwnd_raw = Arc::new(AtomicIsize::new(0));

    let (tx, rx) = mpsc::channel::<SystemEvent>();
    let _ = HOOK_CTX.set(GlobalHookCtx {
        tx,
        enable_wheel: Arc::clone(&wheel_enabled),
    });

    // Dedicated dispatch thread keeps wnd_proc and WH_MOUSE_LL non-blocking.
    let _ = thread::Builder::new()
        .name("twinkle-event-dispatch".to_string())
        .spawn(move || {
            for event in rx {
                callback(event);
            }
        });

    unsafe fn is_immersive_color_set(lparam: LPARAM) -> bool {
        if lparam.0 == 0 {
            return true;
        }
        let ptr = lparam.0 as *const u16;
        let mut buf = [0u16; 64];
        let mut len = 0usize;
        while len < buf.len() {
            let ch = *ptr.add(len);
            if ch == 0 {
                break;
            }
            buf[len] = ch;
            len += 1;
        }
        String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case("ImmersiveColorSet")
    }

    fn is_point_over_unobstructed_taskbar(pt: POINT) -> bool {
        // SAFETY: Standard Win32 hit-testing APIs with stack-allocated UTF-16 buffer.
        unsafe {
            let hwnd = WindowFromPoint(pt);
            if hwnd.0.is_null() {
                return false;
            }
            let root = GetAncestor(hwnd, GA_ROOT);
            let target = if root.0.is_null() { hwnd } else { root };
            let mut buf = [0u16; 64];
            let len = GetClassNameW(target, &mut buf);
            if len <= 0 {
                return false;
            }
            let class_name = String::from_utf16_lossy(&buf[..len as usize]);
            class_name == "Shell_TrayWnd" || class_name == "Shell_SecondaryTrayWnd"
        }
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
                    let _ = ctx.tx.send(SystemEvent::DisplayChanged);
                }
            }
            WM_POWERBROADCAST
                if wparam.0 == PBT_APMRESUMESUSPEND || wparam.0 == PBT_APMRESUMEAUTOMATIC =>
            {
                if let Some(ctx) = HOOK_CTX.get() {
                    let _ = ctx.tx.send(SystemEvent::PowerResume);
                }
            }
            WM_POWERBROADCAST if wparam.0 == PBT_POWERSETTINGCHANGE as usize && lparam.0 != 0 => {
                let setting = &*(lparam.0 as *const POWERBROADCAST_SETTING);
                if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE
                    && setting.DataLength >= 1
                    && setting.Data[0] == 1
                {
                    if let Some(ctx) = HOOK_CTX.get() {
                        let _ = ctx.tx.send(SystemEvent::PowerResume);
                    }
                }
            }
            WM_SETTINGCHANGE if is_immersive_color_set(lparam) => {
                if let Some(ctx) = HOOK_CTX.get() {
                    let _ = ctx.tx.send(SystemEvent::ThemeChanged);
                }
            }
            WM_DWMCOLORIZATIONCOLORCHANGED => {
                if let Some(ctx) = HOOK_CTX.get() {
                    let _ = ctx.tx.send(SystemEvent::ThemeChanged);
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
                    if is_point_over_unobstructed_taskbar(info.pt) {
                        let wheel_delta = ((info.mouseData >> 16) as i16) as i32;
                        if wheel_delta != 0 {
                            let _ = ctx.tx.send(SystemEvent::TaskbarWheel {
                                delta: if wheel_delta > 0 { 1 } else { -1 },
                            });
                        }
                    }
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    let hwnd_raw_thread = Arc::clone(&hwnd_raw);
    let wheel_enabled_thread = Arc::clone(&wheel_enabled);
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

            // Top-level hidden window (NOT HWND_MESSAGE) so broadcast WM_DISPLAYCHANGE
            // and WM_POWERBROADCAST messages are actually delivered by Windows.
            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class_name,
                w!("TwinkleRsEventSink"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                HWND::default(),
                None,
                hinstance,
                None,
            ) {
                Ok(h) => h,
                Err(e) => {
                    warn!("CreateWindowExW for event listener failed: {e}");
                    return;
                }
            };
            hwnd_raw_thread.store(hwnd.0 as isize, Ordering::Relaxed);

            let power_notify = RegisterPowerSettingNotification(
                hwnd,
                &GUID_CONSOLE_DISPLAY_STATE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
            .ok();

            let mut hook: Option<HHOOK> = if wheel_enabled_thread.load(Ordering::Relaxed) {
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hinstance, 0).ok()
            } else {
                None
            };

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_APP_SYNC_WHEEL {
                    let want = msg.wParam.0 != 0;
                    if want && hook.is_none() {
                        hook =
                            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hinstance, 0).ok();
                    } else if !want {
                        if let Some(h) = hook.take() {
                            let _ = UnhookWindowsHookEx(h);
                        }
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if let Some(h) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
            if let Some(pn) = power_notify {
                let _ = UnregisterPowerSettingNotification(pn);
            }
        });

    SystemEventHandle {
        wheel_enabled,
        hwnd_raw,
    }
}

#[cfg(not(windows))]
pub fn spawn_system_event_listener(
    _initial_wheel_enabled: bool,
    _callback: Arc<dyn Fn(SystemEvent) + Send + Sync>,
) -> SystemEventHandle {
    SystemEventHandle {}
}
