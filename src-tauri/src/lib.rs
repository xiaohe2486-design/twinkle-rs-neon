pub mod commands;
pub mod hotkeys;
pub mod osd;
pub mod tray;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, WindowEvent};
use tracing::{error, info, warn};
use twinkle_config::scheduler::TimeScheduler;
use twinkle_config::{logging, store, AppConfig};
use twinkle_core::{
    get_idle_time_ms, spawn_system_event_listener, MonitorInfo, MonitorManager, SystemEvent,
    SystemEventHandle,
};

use crate::osd::{OsdController, OsdItem};

pub struct AppState {
    pub manager: MonitorManager,
    pub config: Arc<RwLock<AppConfig>>,
    pub event_handle: Mutex<Option<SystemEventHandle>>,
    pub osd: OsdController,
    pub last_shown: Arc<Mutex<Instant>>,
}

/// Returns the set of monitor IDs currently marked `hidden` in `AppConfig`.
pub fn hidden_monitor_ids(cfg: &AppConfig) -> HashSet<String> {
    cfg.monitors
        .iter()
        .filter(|(_, pref)| pref.hidden)
        .map(|(id, _)| id.clone())
        .collect()
}

/// Builds an `OsdItem` list for the specified monitor IDs using user custom names.
pub fn build_osd_items(
    monitors: &[MonitorInfo],
    cfg: &AppConfig,
    updated: &[(String, u32)],
) -> Vec<OsdItem> {
    updated
        .iter()
        .filter_map(|(id, level)| {
            let mon = monitors.iter().find(|m| &m.id == id)?;
            let name = cfg
                .monitors
                .get(id)
                .and_then(|p| p.custom_name.clone())
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| mon.name.clone());
            Some(OsdItem {
                id: mon.id.clone(),
                name,
                brightness: *level,
                backend: mon.backend,
                hdr_enabled: mon.hdr_enabled,
            })
        })
        .collect()
}

pub fn run() {
    logging::init_logging();
    info!("Twinkle RS starting...");

    let initial_config = store::load_config();
    let manager = MonitorManager::new(initial_config.debounce_ms);
    manager.set_sdr_replaces_primary(initial_config.sdr_replaces_primary);
    manager.set_gamma_fallback_enabled(initial_config.gamma_fallback_enabled);

    let config = Arc::new(RwLock::new(initial_config.clone()));
    let last_shown = Arc::new(Mutex::new(Instant::now()));

    let app_state = AppState {
        manager: manager.clone(),
        config: Arc::clone(&config),
        event_handle: Mutex::new(None),
        osd: OsdController::default(),
        last_shown: Arc::clone(&last_shown),
    };

    let res = tauri::Builder::default()
        // Single-instance MUST be registered first (ADR-004).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            info!("Secondary instance invoked with args: {:?}", args);
            if args.len() <= 1 {
                if let Some(main_win) = app.get_webview_window("main") {
                    if let Ok(mut ts) = app.state::<AppState>().last_shown.lock() {
                        *ts = Instant::now();
                    }
                    tray::position_flyout_near_taskbar(&main_win);
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
            }
        }))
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
            commands::set_sdr_brightness,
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
                {
                    use tauri::window::{Color, Effect, EffectsBuilder};
                    let acrylic = EffectsBuilder::new()
                        .effect(Effect::Acrylic)
                        .color(Color(24, 24, 24, 190))
                        .build();
                    if main_win.set_effects(acrylic).is_err() {
                        let mica = EffectsBuilder::new().effect(Effect::Mica).build();
                        let _ = main_win.set_effects(mica);
                    }
                }
                if let Ok(mut ts) = app.state::<AppState>().last_shown.lock() {
                    *ts = Instant::now();
                }
                tray::position_flyout_near_taskbar(&main_win);
                let _ = main_win.show();
                let _ = main_win.set_focus();
                info!("Main flyout window positioned and shown.");
            }

            // Build system tray
            if let Err(e) = tray::setup_tray(&app_handle) {
                warn!("Tray setup failed: {e}");
            } else {
                info!("System tray icon initialized.");
            }

            // Register initial global hotkeys
            if let Err(e) = hotkeys::reload_hotkeys(&app_handle, &initial_config.hotkeys) {
                warn!("Initial hotkey registration warning: {e}");
            }

            // Initial non-blocking hardware scan
            let scan_manager = manager.clone();
            let scan_app = app_handle.clone();
            std::thread::spawn(move || {
                let list = scan_manager.refresh();
                info!(
                    "Initial display scan complete: {} monitor(s) found.",
                    list.len()
                );
                let _ = scan_app.emit("monitors-updated", &list);
            });

            // System event listener: display hot-plug, Modern Standby wake, on-demand taskbar wheel
            let evt_manager = manager.clone();
            let evt_config = Arc::clone(&config);
            let evt_app = app_handle.clone();
            let rescan_seq = Arc::new(AtomicU64::new(0));
            let event_handle = spawn_system_event_listener(
                initial_config.taskbar_wheel_enabled,
                Arc::new(move |event| match event {
                    SystemEvent::DisplayChanged | SystemEvent::PowerResume => {
                        let seq = rescan_seq.fetch_add(1, Ordering::SeqCst) + 1;
                        let seq_ref = Arc::clone(&rescan_seq);
                        let m = evt_manager.clone();
                        let a = evt_app.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1200));
                            if seq_ref.load(Ordering::SeqCst) != seq {
                                return;
                            }
                            let list = m.refresh();
                            info!(
                                "Display/power event rescan complete: {} monitor(s).",
                                list.len()
                            );
                            let _ = a.emit("monitors-updated", &list);
                        });
                    }
                    SystemEvent::TaskbarWheel { delta } => {
                        let cfg = evt_config
                            .read()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        let step = cfg.scroll_step as i32;
                        let hidden = hidden_monitor_ids(&cfg);
                        let updated =
                            evt_manager.adjust_brightness_filtered(None, delta * step, &hidden);
                        let snapshot = evt_manager.list_cached();
                        let _ = evt_app.emit("monitors-updated", &snapshot);
                        if !updated.is_empty() {
                            let items = build_osd_items(&snapshot, &cfg, &updated);
                            osd::show_osd(&evt_app, items, None);
                        }
                    }
                }),
            );
            if let Ok(mut guard) = app.state::<AppState>().event_handle.lock() {
                *guard = Some(event_handle);
            }

            // Background automation loop: Time Adjustments + Idle Dimming (fast restore while dimmed)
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
                        let sleep_ms = if is_idle_dimmed { 500 } else { 2000 };
                        std::thread::sleep(Duration::from_millis(sleep_ms));

                        let cfg = match bg_config.read() {
                            Ok(c) => c.clone(),
                            Err(_) => continue,
                        };
                        let hidden = hidden_monitor_ids(&cfg);

                        let due = scheduler.poll(&cfg.time_adjustments);
                        if !due.is_empty() {
                            for action in due {
                                if let Some(id) = action.monitor_id.as_deref() {
                                    let _ = bg_manager.set_brightness(id, action.brightness);
                                } else {
                                    bg_manager
                                        .set_all_brightness_filtered(action.brightness, &hidden);
                                }
                            }
                            let _ = bg_app.emit("monitors-updated", bg_manager.list_cached());
                        }

                        if cfg.idle_dimming.enabled && cfg.idle_dimming.idle_minutes > 0 {
                            let threshold_ms = u64::from(cfg.idle_dimming.idle_minutes) * 60_000;
                            let idle_ms = get_idle_time_ms();

                            if !is_idle_dimmed && idle_ms >= threshold_ms {
                                let visible: Vec<MonitorInfo> = bg_manager
                                    .list_cached()
                                    .into_iter()
                                    .filter(|m| !hidden.contains(&m.id))
                                    .collect();
                                pre_idle_levels = commands::snapshot_brightness(&visible);
                                bg_manager.set_all_brightness_filtered(
                                    cfg.idle_dimming.dim_level,
                                    &hidden,
                                );
                                is_idle_dimmed = true;
                                info!(
                                    "Idle dimming triggered (idle={}ms >= {}ms)",
                                    idle_ms, threshold_ms
                                );
                                let _ = bg_app.emit("monitors-updated", bg_manager.list_cached());
                            } else if is_idle_dimmed && idle_ms < threshold_ms {
                                for (id, prev) in pre_idle_levels.drain() {
                                    let _ = bg_manager.set_brightness(&id, prev);
                                }
                                is_idle_dimmed = false;
                                info!("Idle dimming restored (idle={}ms)", idle_ms);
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
        error!("Tauri runtime exited with error: {e}");
    }
}
