pub mod commands;
pub mod hotkeys;
pub mod tray;

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, WindowEvent};
use tracing::warn;
use twinkle_config::scheduler::TimeScheduler;
use twinkle_config::{store, AppConfig};
use twinkle_core::{get_idle_time_ms, spawn_system_event_listener, MonitorManager, SystemEvent};

pub struct AppState {
    pub manager: MonitorManager,
    pub config: Arc<RwLock<AppConfig>>,
    pub taskbar_wheel_enabled: Arc<AtomicBool>,
    pub last_shown: Arc<Mutex<Instant>>,
}

fn append_log(msg: &str) {
    let mut path = store::config_path();
    path.set_file_name("twinkle-rs.log");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{msg}");
    }
}

pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        append_log(&format!("[PANIC] {info}"));
    }));
    append_log("[INFO] Twinkle RS starting...");

    let initial_config = store::load_config();
    let manager = MonitorManager::new(initial_config.debounce_ms);
    let taskbar_wheel_enabled = Arc::new(AtomicBool::new(initial_config.taskbar_wheel_enabled));
    let config = Arc::new(RwLock::new(initial_config.clone()));
    let last_shown = Arc::new(Mutex::new(Instant::now()));

    let app_state = AppState {
        manager: manager.clone(),
        config: Arc::clone(&config),
        taskbar_wheel_enabled: Arc::clone(&taskbar_wheel_enabled),
        last_shown: Arc::clone(&last_shown),
    };

    let res = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    hotkeys::handle_shortcut_event(app, shortcut, event.state());
                })
                .build(),
        )
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::list_monitors,
            commands::refresh_monitors,
            commands::set_brightness,
            commands::set_all_brightness,
            commands::set_vcp,
            commands::list_input_sources,
            commands::get_config,
            commands::save_config,
            commands::set_flyout_height,
            commands::open_settings_window,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Apply Windows 11 Acrylic/Mica translucency & show flyout on first launch
            if let Some(main_win) = app.get_webview_window("main") {
                #[cfg(windows)]
                if window_vibrancy::apply_acrylic(&main_win, Some((24, 24, 24, 190))).is_err() {
                    let _ = window_vibrancy::apply_mica(&main_win, None);
                }
                if let Ok(mut ts) = app.state::<AppState>().last_shown.lock() {
                    *ts = Instant::now();
                }
                tray::position_flyout_near_taskbar(&main_win);
                let _ = main_win.show();
                let _ = main_win.set_focus();
                append_log("[INFO] Main flyout window positioned and shown.");
            }

            // Build system tray
            if let Err(e) = tray::setup_tray(&app_handle) {
                append_log(&format!("[WARN] Tray setup failed: {e}"));
            } else {
                append_log("[INFO] System tray icon initialized.");
            }

            // Register initial global hotkeys
            if let Err(e) = hotkeys::reload_hotkeys(&app_handle, &initial_config.hotkeys) {
                warn!("Initial hotkey registration warning: {e}");
                append_log(&format!("[WARN] Hotkeys: {e}"));
            }

            // Initial non-blocking hardware scan
            let scan_manager = manager.clone();
            let scan_app = app_handle.clone();
            std::thread::spawn(move || {
                let list = scan_manager.refresh();
                append_log(&format!(
                    "[INFO] Initial display scan complete: {} monitor(s) found.",
                    list.len()
                ));
                let _ = scan_app.emit("monitors-updated", &list);
            });

            // System event listener: display hot-plug, power resume, taskbar mouse wheel
            let evt_manager = manager.clone();
            let evt_config = Arc::clone(&config);
            let evt_app = app_handle.clone();
            spawn_system_event_listener(
                Arc::clone(&taskbar_wheel_enabled),
                Arc::new(move |event| match event {
                    SystemEvent::DisplayChanged | SystemEvent::PowerResume => {
                        let m = evt_manager.clone();
                        let a = evt_app.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1200));
                            let list = m.refresh();
                            let _ = a.emit("monitors-updated", &list);
                        });
                    }
                    SystemEvent::TaskbarWheel { delta } => {
                        let step = evt_config
                            .read()
                            .map(|c| c.scroll_step as i32)
                            .unwrap_or(5);
                        evt_manager.adjust_brightness(None, delta * step);
                        let _ = evt_app.emit("monitors-updated", evt_manager.list_cached());
                    }
                }),
            );

            // Background automation loop: Time Adjustments + Idle Dimming
            let bg_manager = manager.clone();
            let bg_config = Arc::clone(&config);
            let bg_app = app_handle.clone();
            std::thread::Builder::new()
                .name("twinkle-automation".to_string())
                .spawn(move || {
                    let mut scheduler = TimeScheduler::new();
                    let mut is_idle_dimmed = false;
                    let mut pre_idle_levels: HashMap<String, u32> = HashMap::new();

                    loop {
                        std::thread::sleep(Duration::from_secs(5));
                        let cfg = match bg_config.read() {
                            Ok(c) => c.clone(),
                            Err(_) => continue,
                        };

                        let due = scheduler.poll(&cfg.time_adjustments);
                        if !due.is_empty() {
                            for action in due {
                                if let Some(id) = action.monitor_id.as_deref() {
                                    let _ = bg_manager.set_brightness(id, action.brightness);
                                } else {
                                    bg_manager.set_all_brightness(action.brightness);
                                }
                            }
                            let _ = bg_app.emit("monitors-updated", bg_manager.list_cached());
                        }

                        if cfg.idle_dimming.enabled && cfg.idle_dimming.idle_minutes > 0 {
                            let threshold_ms = u64::from(cfg.idle_dimming.idle_minutes) * 60_000;
                            let idle_ms = get_idle_time_ms();

                            if !is_idle_dimmed && idle_ms >= threshold_ms {
                                pre_idle_levels =
                                    commands::snapshot_brightness(&bg_manager.list_cached());
                                bg_manager.set_all_brightness(cfg.idle_dimming.dim_level);
                                is_idle_dimmed = true;
                                let _ = bg_app.emit("monitors-updated", bg_manager.list_cached());
                            } else if is_idle_dimmed && idle_ms < 2_000 {
                                for (id, prev) in pre_idle_levels.drain() {
                                    let _ = bg_manager.set_brightness(&id, prev);
                                }
                                is_idle_dimmed = false;
                                let _ = bg_app.emit("monitors-updated", bg_manager.list_cached());
                            }
                        } else if is_idle_dimmed {
                            is_idle_dimmed = false;
                            pre_idle_levels.clear();
                        }
                    }
                })?;

            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Auto-hide on blur, ignoring transient WebView2 focus events right after showing
            WindowEvent::Focused(false) if window.label() == "main" => {
                let elapsed = window
                    .app_handle()
                    .state::<AppState>()
                    .last_shown
                    .lock()
                    .map(|t| t.elapsed())
                    .unwrap_or(Duration::from_secs(10));
                if elapsed > Duration::from_millis(800) {
                    let _ = window.hide();
                }
            }
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .run(tauri::generate_context!());

    if let Err(e) = res {
        append_log(&format!("[ERROR] Tauri runtime exited with error: {e}"));
    }
}
