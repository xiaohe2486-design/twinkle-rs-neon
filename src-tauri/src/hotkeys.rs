use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tracing::{debug, warn};
use twinkle_config::{store, HotkeyAction, HotkeyBinding};
use twinkle_core::VcpCode;

use crate::{brightness, build_osd_items, hidden_monitor_ids, i18n, osd, AppState};

/// Unregisters existing shortcuts and registers all active bindings from `AppConfig`.
/// Returns a list of per-binding registration warning messages (empty if all succeeded).
pub fn reload_hotkeys(app: &AppHandle, bindings: &[HotkeyBinding]) -> Vec<String> {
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

    errors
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
    let locale = i18n::resolve_locale(cfg_snapshot.language);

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
                let updated =
                    brightness::adjust_logical(app, binding.monitor_id.as_deref(), delta);
                let snapshot = brightness::emit_monitors_updated(app);
                if !updated.is_empty() {
                    let items = build_osd_items(&snapshot, &cfg_snapshot, &updated);
                    osd::show_osd(app, items, None);
                }
            }
            HotkeyAction::DecreaseBrightness => {
                let delta = -binding.value.abs().max(1);
                let updated =
                    brightness::adjust_logical(app, binding.monitor_id.as_deref(), delta);
                let snapshot = brightness::emit_monitors_updated(app);
                if !updated.is_empty() {
                    let items = build_osd_items(&snapshot, &cfg_snapshot, &updated);
                    osd::show_osd(app, items, None);
                }
            }
            HotkeyAction::SetBrightness => {
                let target = binding.value.clamp(0, 100) as u32;
                let updated = if let Some(id) = binding.monitor_id.as_deref() {
                    match brightness::set_single_logical(app, id, target) {
                        Ok(val) => vec![(id.to_string(), val)],
                        Err(e) => {
                            warn!("Hotkey set_brightness failed: {e}");
                            Vec::new()
                        }
                    }
                } else {
                    brightness::set_all_logical(app, target)
                };
                let snapshot = brightness::emit_monitors_updated(app);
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
                let _ = brightness::emit_monitors_updated(app);
                osd::show_osd(
                    app,
                    Vec::new(),
                    Some(i18n::osd_input_switched(locale, code)),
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
                    i18n::osd_displays_linked(locale)
                } else {
                    i18n::osd_displays_unlinked(locale)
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
                osd::show_osd(
                    app,
                    Vec::new(),
                    Some(i18n::osd_standby_sent(locale).to_string()),
                );
            }
        }
    }
}
