pub mod brightness;
pub mod cli;
pub mod commands;
pub mod hotkeys;
pub mod i18n;
pub mod osd;
pub mod theme;
pub mod tray;
pub mod tray_icons;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WindowEvent};
use tracing::{error, info, warn};
use twinkle_config::app_profiles::{AppProfileEngine, ProfileAction};
use twinkle_config::cli::parse_cli_args;
use twinkle_config::scheduler::TimeScheduler;
use twinkle_config::{autostart, logging, store, AppConfig};
use twinkle_core::{
    get_idle_time_ms, spawn_system_event_listener, MonitorInfo, MonitorManager, SystemEvent,
    SystemEventHandle,
};

use crate::brightness::LogicalBrightnessCache;
use crate::osd::{OsdController, OsdItem};
use crate::tray::TrayClickGate;

pub struct AppState {
    pub manager: MonitorManager,
    pub config: Arc<RwLock<AppConfig>>,
    pub event_handle: Mutex<Option<SystemEventHandle>>,
    pub osd: OsdController,
    pub last_shown: Arc<Mutex<Instant>>,
    pub logical_cache: LogicalBrightnessCache,
    pub tray_gate: Arc<Mutex<TrayClickGate>>,
    pub refresh_in_flight: Arc<AtomicBool>,
    pub fade_generation: Arc<AtomicU64>,
    pub app_profiles: Mutex<AppProfileEngine>,
    pub hotkey_warnings: Mutex<Vec<String>>,
}

struct InFlightGuard(Arc<AtomicBool>);
impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Returns `true` when the `EVENT_SYSTEM_FOREGROUND` WinEvent hook should be attached.
pub fn wants_foreground_hook(cfg: &AppConfig) -> bool {
    !cfg.safe_mode
        && cfg
            .app_profiles
            .iter()
            .any(|r| r.enabled && !r.process_name.trim().is_empty())
}

/// Extracts per-monitor SDR-primary and Gamma-fallback override maps from `AppConfig`.
pub fn collect_monitor_overrides(cfg: &AppConfig) -> (HashMap<String, bool>, HashMap<String, bool>) {
    let mut sdr = HashMap::new();
    let mut gamma = HashMap::new();
    for (id, pref) in &cfg.monitors {
        if let Some(v) = pref.sdr_replaces_primary {
            sdr.insert(id.clone(), v);
        }
        if let Some(v) = pref.gamma_fallback {
            gamma.insert(id.clone(), v);
        }
    }
    (sdr, gamma)
}

/// Spawns a deduplicated background hardware refresh and emits projected updates.
pub fn spawn_refresh_async(app: &AppHandle) {
    let state = app.state::<AppState>();
    let flag = Arc::clone(&state.refresh_in_flight);
    if flag
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let manager = state.manager.clone();
    let app_handle = app.clone();
    let res = std::thread::Builder::new()
        .name("twinkle-refresh".to_string())
        .spawn(move || {
            let _guard = InFlightGuard(flag);
            let list = manager.refresh();
            let st = app_handle.state::<AppState>();
            st.logical_cache.invalidate_all();
            let projected = brightness::emit_monitors_updated(&app_handle);
            info!(
                "Display scan complete: {} monitor(s) found ({} projected).",
                list.len(),
                projected.len()
            );
        });
    if let Err(e) = res {
        state.refresh_in_flight.store(false, Ordering::Release);
        warn!("Failed to spawn refresh thread: {e}");
    }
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
    let launch_args: Vec<String> = std::env::args().collect();

    // Handle standalone CLI queries (--help, --List) before WebView2 / Tauri startup.
    if let Some(code) = cli::try_handle_standalone_info(&launch_args) {
        std::process::exit(code);
    }

    logging::init_logging();
    let startup_cli = parse_cli_args(&launch_args).unwrap_or_else(|e| {
        warn!("CLI parse warning: {e}");
        Default::default()
    });
    let standalone_cli_exit = startup_cli.has_hardware_action() && !startup_cli.panel;
    let start_minimized = startup_cli.minimized || standalone_cli_exit;
    info!(
        "Twinkle RS v{} starting (portable={}, minimized={start_minimized}, safe_mode_flag={}, cli_exit={standalone_cli_exit})...",
        env!("CARGO_PKG_VERSION"),
        store::is_portable_mode(),
        startup_cli.safe_mode
    );

    let mut initial_config = store::load_config();
    if startup_cli.safe_mode {
        initial_config.safe_mode = true;
    }

    let manager = MonitorManager::new(initial_config.debounce_ms);
    let (sdr_ov, gamma_ov) = collect_monitor_overrides(&initial_config);
    manager.set_sdr_replaces_primary(initial_config.sdr_replaces_primary);
    manager.set_gamma_fallback_enabled(initial_config.gamma_fallback_enabled);
    manager.set_safe_mode(initial_config.safe_mode);
    manager.set_ddc_timing(initial_config.ddc_retries, initial_config.ddc_retry_delay_ms);
    manager.set_monitor_overrides(sdr_ov, gamma_ov);

    let config = Arc::new(RwLock::new(initial_config.clone()));
    let last_shown = Arc::new(Mutex::new(Instant::now()));

    let app_state = AppState {
        manager: manager.clone(),
        config: Arc::clone(&config),
        event_handle: Mutex::new(None),
        osd: OsdController::default(),
        last_shown: Arc::clone(&last_shown),
        logical_cache: LogicalBrightnessCache::default(),
        tray_gate: Arc::new(Mutex::new(TrayClickGate::default())),
        refresh_in_flight: Arc::new(AtomicBool::new(false)),
        fade_generation: Arc::new(AtomicU64::new(0)),
        app_profiles: Mutex::new(AppProfileEngine::new()),
        hotkey_warnings: Mutex::new(Vec::new()),
    };

    let startup_cli_setup = startup_cli.clone();
    let res = tauri::Builder::default()
        // Single-instance MUST be registered first (ADR-004).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            info!("Secondary instance invoked with args: {:?}", args);
            match parse_cli_args(&args) {
                Ok(opts) if opts.has_runtime_action() => {
                    cli::execute_cli_in_app(app, &opts);
                }
                Ok(opts) if !opts.minimized => {
                    tray::show_flyout(app, None);
                }
                Ok(_) => {}
                Err(e) => {
                    warn!("Invalid forwarded CLI args: {e}");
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
            commands::set_vcp_raw,
            commands::read_vcp_raw,
            commands::get_monitor_capabilities,
            commands::get_solar_preview,
            commands::test_osd,
            commands::get_osd_payload,
            commands::get_hotkey_warnings,
            commands::get_diagnostics,
            commands::list_running_apps,
            commands::read_log_tail,
            commands::clear_log,
            commands::open_data_folder,
            commands::list_input_sources,
            commands::get_config,
            commands::save_config,
            commands::get_system_theme,
            commands::hide_flyout,
            commands::set_flyout_height,
            commands::open_settings_window,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Sync system theme, UI style, transparency & Accent palette before showing windows.
            theme::apply_window_theme(
                &app_handle,
                initial_config.theme,
                initial_config.ui_style,
                initial_config.use_acrylic,
            );

            // Idempotently ensure existing HKCU autostart entries include `--minimized` (release builds only).
            if !cfg!(debug_assertions) && initial_config.autostart && !standalone_cli_exit {
                if let Err(e) = autostart::set_autostart(true) {
                    warn!("Failed to sync autostart entry with --minimized: {e}");
                }
            } else if cfg!(debug_assertions) && initial_config.autostart && !standalone_cli_exit {
                tracing::debug!("Skipping passive autostart registry sync in debug build.");
            }

            if start_minimized {
                if let Some(main_win) = app.get_webview_window("main") {
                    tray::position_flyout_for_anchor(&main_win, None, None);
                }
                info!("Started minimized to system tray.");
            } else {
                tray::show_flyout(&app_handle, None);
                info!("Main flyout window positioned and shown.");
            }

            // Standalone one-shot CLI hardware execution (--Set / --Offset / --VCP without --Panel)
            if standalone_cli_exit {
                let cli_app = app_handle.clone();
                let cli_opts = startup_cli_setup.clone();
                let debounce_ms = initial_config.debounce_ms;
                let osd_duration = initial_config.osd.duration_ms.clamp(400, 6000);
                std::thread::Builder::new()
                    .name("twinkle-cli".to_string())
                    .spawn(move || {
                        let st = cli_app.state::<AppState>();
                        let _ = st.manager.refresh();
                        st.logical_cache.invalidate_all();
                        cli::execute_cli_in_app(&cli_app, &cli_opts);
                        let wait_ms = if cli_opts.overlay {
                            (osd_duration + 250).max(debounce_ms + 350)
                        } else {
                            debounce_ms + 350
                        };
                        std::thread::sleep(Duration::from_millis(wait_ms));
                        st.manager.shutdown();
                        let exit_app = cli_app.clone();
                        let _ = cli_app.run_on_main_thread(move || {
                            for (_, win) in exit_app.webview_windows() {
                                let _ = win.destroy();
                            }
                            exit_app.exit(0);
                        });
                    })?;
                return Ok(());
            }

            // Build system tray
            if let Err(e) = tray::setup_tray(&app_handle) {
                warn!("Tray setup failed: {e}");
            } else {
                info!("System tray icon initialized.");
            }

            // Register initial global hotkeys (skipped in Safe Mode)
            if !initial_config.safe_mode {
                let warnings = hotkeys::reload_hotkeys(&app_handle, &initial_config.hotkeys);
                if !warnings.is_empty() {
                    warn!("Initial hotkey registration warning: {}", warnings.join("; "));
                }
                if let Ok(mut w) = app.state::<AppState>().hotkey_warnings.lock() {
                    *w = warnings;
                }
            } else {
                info!("Safe Mode enabled: hotkeys, hooks, extra VCP, and schedules paused.");
            }

            // Initial non-blocking hardware scan (optionally followed by startup CLI action w/ --Panel)
            if startup_cli_setup.has_runtime_action() {
                let cli_app = app_handle.clone();
                let cli_opts = startup_cli_setup.clone();
                std::thread::Builder::new()
                    .name("twinkle-cli-init".to_string())
                    .spawn(move || {
                        let st = cli_app.state::<AppState>();
                        let _ = st.manager.refresh();
                        st.logical_cache.invalidate_all();
                        cli::execute_cli_in_app(&cli_app, &cli_opts);
                    })?;
            } else {
                spawn_refresh_async(&app_handle);
            }

            // System event listener: display hot-plug, Modern Standby wake, theme changes,
            // on-demand taskbar wheel hook, and on-demand foreground App Profiles hook.
            let evt_config = Arc::clone(&config);
            let evt_app = app_handle.clone();
            let rescan_seq = Arc::new(AtomicU64::new(0));
            let event_handle = spawn_system_event_listener(
                !initial_config.safe_mode && initial_config.taskbar_wheel_enabled,
                wants_foreground_hook(&initial_config),
                Arc::new(move |event| match event {
                    SystemEvent::DisplayChanged | SystemEvent::PowerResume => {
                        let seq = rescan_seq.fetch_add(1, Ordering::SeqCst) + 1;
                        let seq_ref = Arc::clone(&rescan_seq);
                        let a = evt_app.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1200));
                            if seq_ref.load(Ordering::SeqCst) != seq {
                                return;
                            }
                            spawn_refresh_async(&a);
                        });
                    }
                    SystemEvent::TaskbarWheel { delta } => {
                        let cfg = evt_config
                            .read()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        if cfg.safe_mode {
                            return;
                        }
                        let step = cfg.scroll_step as i32;
                        let updated = brightness::adjust_logical(&evt_app, None, delta * step);
                        let snapshot = brightness::emit_monitors_updated(&evt_app);
                        if !updated.is_empty() {
                            let items = build_osd_items(&snapshot, &cfg, &updated);
                            osd::show_osd(&evt_app, items, None);
                        }
                    }
                    SystemEvent::ThemeChanged => {
                        let cfg = evt_config
                            .read()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        let sys_theme = theme::apply_window_theme(
                            &evt_app,
                            cfg.theme,
                            cfg.ui_style,
                            cfg.use_acrylic,
                        );
                        tray::update_tray_icon(
                            &evt_app,
                            cfg.tray_icon,
                            sys_theme.taskbar_is_light,
                        );
                    }
                    SystemEvent::ForegroundAppChanged { exe_path } => {
                        let cfg = evt_config
                            .read()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        if cfg.safe_mode || cfg.app_profiles.is_empty() {
                            return;
                        }
                        let st = evt_app.state::<AppState>();
                        let hidden = hidden_monitor_ids(&cfg);
                        let projected = st
                            .logical_cache
                            .project_monitors(st.manager.list_cached(), &cfg);
                        let visible: Vec<MonitorInfo> = projected
                            .into_iter()
                            .filter(|m| !hidden.contains(&m.id))
                            .collect();
                        let current_levels = commands::snapshot_brightness(&visible);

                        let action = st
                            .app_profiles
                            .lock()
                            .map(|mut eng| {
                                eng.on_foreground_change(
                                    &exe_path,
                                    &cfg.app_profiles,
                                    cfg.app_profiles_restore_previous,
                                    &current_levels,
                                )
                            })
                            .unwrap_or(ProfileAction::NoChange);

                        match action {
                            ProfileAction::NoChange => {}
                            ProfileAction::Apply {
                                rule_id,
                                monitor_id,
                                brightness,
                            } => {
                                info!("App profile `{rule_id}` matched `{exe_path}` -> {brightness}%");
                                if let Some(id) = monitor_id.as_deref() {
                                    let _ = brightness::set_single_logical(&evt_app, id, brightness);
                                } else {
                                    brightness::set_all_logical(&evt_app, brightness);
                                }
                                brightness::emit_monitors_updated(&evt_app);
                            }
                            ProfileAction::Restore(prev_levels) => {
                                info!("Restoring pre-profile brightness levels after leaving profiled app");
                                for (id, prev) in prev_levels {
                                    let _ = brightness::set_single_logical(&evt_app, &id, prev);
                                }
                                brightness::emit_monitors_updated(&evt_app);
                            }
                        }
                    }
                }),
            );
            if let Ok(mut guard) = app.state::<AppState>().event_handle.lock() {
                *guard = Some(event_handle);
            }

            // Background automation loop: Time/Solar Adjustments (smooth fade) + Idle Dimming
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
                        if cfg.safe_mode {
                            if is_idle_dimmed {
                                is_idle_dimmed = false;
                                pre_idle_levels.clear();
                            }
                            continue;
                        }
                        let hidden = hidden_monitor_ids(&cfg);

                        let due = scheduler
                            .poll_with_location(&cfg.time_adjustments, &cfg.solar_location);
                        if !due.is_empty() {
                            for action in due {
                                brightness::transition_logical(
                                    &bg_app,
                                    action.monitor_id.as_deref(),
                                    action.brightness,
                                    action.transition_secs,
                                );
                            }
                        }

                        if cfg.idle_dimming.enabled && cfg.idle_dimming.idle_minutes > 0 {
                            let threshold_ms = u64::from(cfg.idle_dimming.idle_minutes) * 60_000;
                            let idle_ms = get_idle_time_ms();

                            if !is_idle_dimmed && idle_ms >= threshold_ms {
                                let state = bg_app.state::<AppState>();
                                let projected = state
                                    .logical_cache
                                    .project_monitors(state.manager.list_cached(), &cfg);
                                let visible: Vec<MonitorInfo> = projected
                                    .into_iter()
                                    .filter(|m| !hidden.contains(&m.id))
                                    .collect();
                                pre_idle_levels = commands::snapshot_brightness(&visible);
                                brightness::set_all_logical(&bg_app, cfg.idle_dimming.dim_level);
                                is_idle_dimmed = true;
                                info!(
                                    "Idle dimming triggered (idle={}ms >= {}ms)",
                                    idle_ms, threshold_ms
                                );
                                brightness::emit_monitors_updated(&bg_app);
                            } else if is_idle_dimmed && idle_ms < threshold_ms {
                                for (id, prev) in pre_idle_levels.drain() {
                                    let _ = brightness::set_single_logical(&bg_app, &id, prev);
                                }
                                is_idle_dimmed = false;
                                info!("Idle dimming restored (idle={}ms)", idle_ms);
                                brightness::emit_monitors_updated(&bg_app);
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
                let state = window.app_handle().state::<AppState>();
                let elapsed = state
                    .last_shown
                    .lock()
                    .map(|t| t.elapsed())
                    .unwrap_or(Duration::from_secs(10));
                if elapsed > Duration::from_millis(800) && window.is_visible().unwrap_or(false) {
                    if let Ok(mut gate) = state.tray_gate.lock() {
                        gate.on_blur_hide(Instant::now());
                    }
                    let _ = window.hide();
                }
            }
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                if let Ok(mut gate) = window.app_handle().state::<AppState>().tray_gate.lock() {
                    gate.on_explicit_hide();
                }
                let _ = window.hide();
            }
            // Allow "settings" window to close and destroy WebView2 completely to minimize idle RAM.
            WindowEvent::Destroyed if window.label() == "settings" => {
                info!("Settings window closed; WebView2 released.");
            }
            _ => {}
        })
        .run(tauri::generate_context!());

    if let Err(e) = res {
        error!("Tauri runtime exited with error: {e}");
    }
}
