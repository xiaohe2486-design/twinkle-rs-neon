use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tracing::{debug, warn};
use twinkle_config::{store, HotkeyAction, HotkeyBinding};
use twinkle_core::VcpCode;

use crate::{build_osd_items, hidden_monitor_ids, osd, AppState};

/// Unregisters existing shortcuts and registers all active bindings from `AppConfig`.
pub fn reload_hotkeys(app: &AppHandle, bindings: &[HotkeyBinding]) -> Result<(), String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    let mut errors = Vec::new();
    for binding in bindings {
        if binding.accelerator.trim().is_empty() {
            continue;
        }
        match binding.accelerator.parse::<Shortcut>() {
            Ok(shortcut) => {
                if let Err(e) = manager.register(shortcut) {
                    errors.push(format!("{}: {}", binding.accelerator, e));
                } else {
                    debug!("Registered global hotkey: {}", binding.accelerator);
                }
            }
            Err(e) => {
                errors.push(format!("invalid accelerator `{}`: {}", binding.accelerator, e));
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Dispatches a pressed global shortcut against the current `AppConfig::hotkeys`.
pub fn handle_shortcut_event(app: &AppHandle, shortcut: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }

    let app_state = app.state::<AppState>();
    let cfg_snapshot = app_state
        .config
        .read()
        .map(|c| c.clone())
        .unwrap_or_default();
    let hidden = hidden_monitor_ids(&cfg_snapshot);

    let matched_bindings: Vec<HotkeyBinding> = cfg_snapshot
        .hotkeys
        .iter()
        .filter(|b| {
            b.accelerator
                .parse::<Shortcut>()
                .map(|s| s == *shortcut)
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    for binding in matched_bindings {
        match binding.action {
            HotkeyAction::IncreaseBrightness => {
                let delta = binding.value.abs().max(1);
                let updated = app_state.manager.adjust_brightness_filtered(
                    binding.monitor_id.as_deref(),
                    delta,
                    &hidden,
                );
                let snapshot = app_state.manager.list_cached();
                let _ = app.emit("monitors-updated", &snapshot);
                if !updated.is_empty() {
                    let items = build_osd_items(&snapshot, &cfg_snapshot, &updated);
                    osd::show_osd(app, items, None);
                }
            }
            HotkeyAction::DecreaseBrightness => {
                let delta = -binding.value.abs().max(1);
                let updated = app_state.manager.adjust_brightness_filtered(
                    binding.monitor_id.as_deref(),
                    delta,
                    &hidden,
                );
                let snapshot = app_state.manager.list_cached();
                let _ = app.emit("monitors-updated", &snapshot);
                if !updated.is_empty() {
                    let items = build_osd_items(&snapshot, &cfg_snapshot, &updated);
                    osd::show_osd(app, items, None);
                }
            }
            HotkeyAction::SetBrightness => {
                let target = binding.value.clamp(0, 100) as u32;
                let updated = if let Some(id) = binding.monitor_id.as_deref() {
                    match app_state.manager.set_brightness(id, target) {
                        Ok(val) => vec![(id.to_string(), val)],
                        Err(e) => {
                            warn!("Hotkey set_brightness failed: {e}");
                            Vec::new()
                        }
                    }
                } else {
                    app_state
                        .manager
                        .set_all_brightness_filtered(target, &hidden)
                };
                let snapshot = app_state.manager.list_cached();
                let _ = app.emit("monitors-updated", &snapshot);
                if !updated.is_empty() {
                    let items = build_osd_items(&snapshot, &cfg_snapshot, &updated);
                    osd::show_osd(app, items, None);
                }
            }
            HotkeyAction::SwitchInputSource => {
                let code = binding.value.max(0) as u32;
                if let Some(id) = binding.monitor_id.as_deref() {
                    let _ = app_state.manager.set_vcp(id, VcpCode::InputSource, code);
                } else {
                    for mon in app_state.manager.list_cached() {
                        if !hidden.contains(&mon.id) {
                            let _ = app_state
                                .manager
                                .set_vcp(&mon.id, VcpCode::InputSource, code);
                        }
                    }
                }
                let _ = app.emit("monitors-updated", app_state.manager.list_cached());
                osd::show_osd(
                    app,
                    Vec::new(),
                    Some(format!("Input → 0x{:02X}", code & 0xFF)),
                );
            }
            HotkeyAction::ToggleLinkAll => {
                let next_cfg = {
                    let mut guard = app_state.config.write().unwrap_or_else(|e| e.into_inner());
                    guard.link_all_displays = !guard.link_all_displays;
                    guard.clone()
                };
                if let Err(e) = store::save_config(&next_cfg) {
                    warn!("Failed to persist link_all_displays toggle: {e}");
                }
                let _ = app.emit("config-updated", &next_cfg);
                let msg = if next_cfg.link_all_displays {
                    "Displays Linked"
                } else {
                    "Displays Unlinked"
                };
                osd::show_osd(app, Vec::new(), Some(msg.to_string()));
            }
            HotkeyAction::PowerOff => {
                if let Some(id) = binding.monitor_id.as_deref() {
                    let _ = app_state.manager.set_vcp(id, VcpCode::PowerMode, 0x04);
                } else {
                    for mon in app_state.manager.list_cached() {
                        if !hidden.contains(&mon.id) {
                            let _ = app_state.manager.set_vcp(&mon.id, VcpCode::PowerMode, 0x04);
                        }
                    }
                }
                osd::show_osd(app, Vec::new(), Some("Display Standby Sent".to_string()));
            }
        }
    }
}
