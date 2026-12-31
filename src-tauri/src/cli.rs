//! CLI execution module for Twinkle Tray-compatible command-line flags.
//!
//! Supports both standalone info output (`--List`, `--help` via `AttachConsole`)
//! and runtime execution (either directly in-process or forwarded via single-instance).

use tauri::{AppHandle, Manager};
use tracing::warn;
use twinkle_config::cli::{parse_cli_args, resolve_cli_targets, CliMonitorTarget, CliOptions};
use twinkle_config::{remap, store, AppConfig};
use twinkle_core::{MonitorInfo, MonitorManager, VcpCode};

use crate::{brightness, build_osd_items, i18n, osd, tray, AppState};

#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: Standard Win32 console attach for GUI-subsystem CLI flags.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn build_cli_targets(monitors: &[MonitorInfo], cfg: &AppConfig) -> Vec<CliMonitorTarget> {
    monitors
        .iter()
        .map(|m| {
            let pref = cfg.monitors.get(&m.id);
            CliMonitorTarget {
                id: m.id.clone(),
                name: m.name.clone(),
                custom_name: pref.and_then(|p| p.custom_name.clone()),
                hidden: pref.is_some_and(|p| p.hidden),
                order: pref.map(|p| p.order).unwrap_or(0),
            }
        })
        .collect()
}

fn print_help() {
    println!(
        "Twinkle RS v{}\n\
Usage: twinkle-rs.exe [OPTIONS]\n\n\
Display Selection:\n\
  --MonitorNum <N>       Target 1-based visible display number\n\
  --MonitorID <ID>       Target display by exact ID or name substring\n\
  --All                  Target all visible displays (default)\n\n\
Actions:\n\
  --List                 List detected displays and exit\n\
  --Set <0..100>         Set logical brightness percentage\n\
  --Offset <-100..100>   Adjust logical brightness by signed delta\n\
  --VCP <code:value>     Write DDC/CI VCP code (hex 0x or decimal; also accepts `code value`)\n\
  --Overlay              Show focusless OSD overlay after applying changes\n\
  --Panel                Open the brightness flyout panel\n\n\
Startup Flags:\n\
  --minimized, -m        Launch silently into system tray\n\
  --safe-mode            Probe VCP 0x10 only; pause hotkeys, hooks, schedules & extra VCP\n\
  --help, -h             Show this help text\n\n\
Examples:\n\
  twinkle-rs.exe --List\n\
  twinkle-rs.exe --MonitorNum 1 --Set 70 --Overlay\n\
  twinkle-rs.exe --All --Offset -10\n\
  twinkle-rs.exe --MonitorID DEL --VCP 0x60:0x11",
        env!("CARGO_PKG_VERSION")
    );
}

/// Handles `--help` and `--List` before Tauri/WebView2 initialization.
pub fn try_handle_standalone_info(args: &[String]) -> Option<i32> {
    let opts = match parse_cli_args(args) {
        Ok(o) => o,
        Err(e) => {
            attach_parent_console();
            eprintln!("twinkle-rs: {e}");
            return Some(1);
        }
    };

    if opts.help {
        attach_parent_console();
        print_help();
        return Some(0);
    }

    if !opts.list {
        return None;
    }

    attach_parent_console();
    let cfg = store::load_config();
    let mgr = MonitorManager::new(cfg.debounce_ms);
    let (sdr_ov, gamma_ov) = crate::collect_monitor_overrides(&cfg);
    mgr.set_sdr_replaces_primary(cfg.sdr_replaces_primary);
    mgr.set_gamma_fallback_enabled(cfg.gamma_fallback_enabled);
    mgr.set_safe_mode(cfg.safe_mode || opts.safe_mode);
    mgr.set_ddc_timing(cfg.ddc_retries, cfg.ddc_retry_delay_ms);
    mgr.set_monitor_overrides(sdr_ov, gamma_ov);

    let mut monitors = mgr.refresh();
    mgr.shutdown();

    monitors.sort_by_key(|m| cfg.monitors.get(&m.id).map(|p| p.order).unwrap_or(0));
    let mut visible_num = 1usize;
    println!(
        "Twinkle RS v{} ({})",
        env!("CARGO_PKG_VERSION"),
        if store::is_portable_mode() {
            "Portable"
        } else {
            "Standard"
        }
    );
    if monitors.is_empty() {
        println!("No controllable displays detected.");
        return Some(0);
    }
    for m in &monitors {
        let pref = cfg.monitors.get(&m.id);
        let hidden = pref.is_some_and(|p| p.hidden);
        let (lo, hi, curve) = pref
            .map(|p| (p.min_remap, p.max_remap, p.calibration_curve.as_slice()))
            .unwrap_or((0, 100, &[]));
        let logical = remap::hardware_to_logical_curve(m.brightness, lo, hi, curve);
        let display_name = pref
            .and_then(|p| p.custom_name.as_deref())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&m.name);
        let num_col = if hidden {
            "hid".to_string()
        } else {
            let s = format!("#{visible_num}");
            visible_num += 1;
            s
        };
        println!(
            "{num_col:>3} | {logical:>3}% | {:?} | {display_name} | {}",
            m.backend, m.id
        );
    }
    Some(0)
}

/// Executes parsed CLI actions against the active Tauri `AppHandle`.
pub fn execute_cli_in_app(app: &AppHandle, opts: &CliOptions) {
    let state = app.state::<AppState>();
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let monitors = state.manager.list_cached();
    let cli_targets = build_cli_targets(&monitors, &cfg);
    let target_ids = resolve_cli_targets(&cli_targets, opts);
    let locale = i18n::resolve_locale(cfg.language);

    let mut updated_items: Vec<(String, u32)> = Vec::new();
    let mut vcp_notice: Option<String> = None;

    if let Some(level) = opts.set_brightness {
        for id in &target_ids {
            if let Ok(applied) = brightness::set_single_logical(app, id, level) {
                updated_items.push((id.clone(), applied));
            }
        }
    }

    if let Some(delta) = opts.offset_brightness {
        for id in &target_ids {
            let mut next = brightness::adjust_logical(app, Some(id), delta);
            updated_items.append(&mut next);
        }
    }

    if let Some((code, value)) = opts.vcp {
        for id in &target_ids {
            let feature = match code {
                0x10 => VcpCode::Brightness,
                0x12 => VcpCode::Contrast,
                0x60 => VcpCode::InputSource,
                0x62 => VcpCode::Volume,
                0xD6 => VcpCode::PowerMode,
                other => VcpCode::Custom(other),
            };
            if let Err(e) = state.manager.set_vcp(id, feature, value) {
                warn!("CLI --VCP 0x{code:02X}={value} failed on {id}: {e}");
            }
        }
        vcp_notice = Some(format!("VCP 0x{code:02X} → {value}"));
    }

    let snapshot = brightness::emit_monitors_updated(app);

    if opts.overlay {
        if !updated_items.is_empty() {
            let items = build_osd_items(&snapshot, &cfg, &updated_items);
            osd::show_osd(app, items, vcp_notice);
        } else if let Some(notice) = vcp_notice {
            osd::show_osd(app, Vec::new(), Some(notice));
        } else if !target_ids.is_empty() {
            let current: Vec<(String, u32)> = snapshot
                .iter()
                .filter(|m| target_ids.contains(&m.id))
                .map(|m| (m.id.clone(), m.brightness))
                .collect();
            let items = build_osd_items(&snapshot, &cfg, &current);
            osd::show_osd(app, items, None);
        } else {
            osd::show_osd(
                app,
                Vec::new(),
                Some(i18n::osd_test_preview(locale).to_string()),
            );
        }
    }

    if opts.panel {
        tray::show_flyout(app, None);
    }
}
