use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tracing::{debug, warn};
use twinkle_config::{HotkeyAction, HotkeyBinding};
use twinkle_core::VcpCode;

use crate::AppState;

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
    let matched_bindings: Vec<HotkeyBinding> = {
        let cfg = app_state.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.hotkeys
            .iter()
            .filter(|b| {
                b.accelerator
                    .parse::<Shortcut>()
                    .map(|s| s == *shortcut)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    };

    for binding in matched_bindings {
        match binding.action {
            HotkeyAction::IncreaseBrightness => {
                let delta = binding.value.abs().max(1);
                app_state
                    .manager
                    .adjust_brightness(binding.monitor_id.as_deref(), delta);
            }
            HotkeyAction::DecreaseBrightness => {
                let delta = -binding.value.abs().max(1);
                app_state
                    .manager
                    .adjust_brightness(binding.monitor_id.as_deref(), delta);
            }
            HotkeyAction::SetBrightness => {
                let target = binding.value.clamp(0, 100) as u32;
                if let Some(id) = binding.monitor_id.as_deref() {
                    if let Err(e) = app_state.manager.set_brightness(id, target) {
                        warn!("Hotkey set_brightness failed: {e}");
                    }
                } else {
                    app_state.manager.set_all_brightness(target);
                }
            }
            HotkeyAction::SwitchInputSource => {
                let code = binding.value.max(0) as u32;
                if let Some(id) = binding.monitor_id.as_deref() {
                    let _ = app_state.manager.set_vcp(id, VcpCode::InputSource, code);
                } else {
                    for mon in app_state.manager.list_cached() {
                        let _ = app_state
                            .manager
                            .set_vcp(&mon.id, VcpCode::InputSource, code);
                    }
                }
            }
        }
        let _ = app.emit("monitors-updated", app_state.manager.list_cached());
    }
}
