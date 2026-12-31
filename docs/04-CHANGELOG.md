# Changelog

## `v0.2.0-m3` — 2026-12-31
- Extended `crates/twinkle-config/` with `CurvePoint`, `ScheduleTrigger`, `SolarLocationConfig`, `CustomVcpCode`, Safe Mode & DDC timing settings, per-monitor SDR/Gamma overrides, and legacy JSON deserialization defaults.
- Added multi-point monotonic calibration curve interpolation/inversion (`effective_curve`, `is_identity_curve`, `logical_to_hardware_curve`, `hardware_to_logical_curve`) to `remap.rs` with zero-bounce unification across `src-tauri/src/brightness.rs`.
- Added pure-Rust NOAA solar sunrise/sunset calculator (`crates/twinkle-config/src/solar.rs`), upgraded `scheduler.rs` with solar triggers/offsets and `transition_secs`, and wired smooth fade transitions (`brightness::transition_logical`, cancelable via `fade_generation`).
- Added safe in-place `clear_log()` (`set_len(0)` + `seek(0)` without unlinking open Windows log handles) and `read_log_tail()` in `logging.rs`.
- Upgraded `crates/twinkle-core/` (`ddc.rs`, `lib.rs`) with atomic runtime DDC retry timing, per-monitor SDR/Gamma overrides, Safe Mode minimal probing (VCP `0x10` only, blocking non-brightness VCP & capabilities), and `get_vcp_raw` / `get_capabilities`.
- Converted `open_settings_window` to `async fn` with Win11 Mica backdrop and full WebView2 destroy-on-close; added IPC commands for custom VCP read/write, capabilities, NOAA solar preview, Test OSD, diagnostics, log tail/clear, and open data folder; added `--safe-mode` CLI flag.
- Implemented full 6-tab React Settings UI (`ui/src/components/SettingsPanel.tsx`, `CurveEditor.tsx`, `HotkeyRecorder.tsx`, custom VCP sliders in `MonitorSlider.tsx`, full `zh-CN` / `en-US` i18n, blur/Enter-commit monitor names allowing spaces, click-to-record hotkeys without per-keystroke saves).
- **Verified**: UI `tsc` + `vite build` pass (1.30 s, 206.24 kB JS / 14.77 kB CSS); Linux Clippy 0 warnings; Linux unit tests **48/48** (`twinkle-config` 22/22, `twinkle-core` 26/26); Windows MSVC workspace Clippy (`--all-targets`) 0 warnings.

## `v0.2.0-m2` — 2026-12-31
- Added `crates/twinkle-config/src/remap.rs`: pure bidirectional `logical_to_hardware` / `hardware_to_logical` & `normalize_bounds` helpers with unit tests; added `TrayIconStyle` (5 styles) and `LanguageMode` (`system`, `en-US`, `zh-CN`) to `AppConfig` with legacy deserialization compatibility.
- Updated `crates/twinkle-config/src/autostart.rs` (`format_autostart_command`) to launch with `--minimized` (idempotently synced on startup when autostart is enabled).
- Added `SystemEvent::ThemeChanged` in `crates/twinkle-core/src/events.rs` handling `WM_SETTINGCHANGE("ImmersiveColorSet")` and `WM_DWMCOLORIZATIONCOLORCHANGED`.
- Added `src-tauri/src/i18n.rs`, `src-tauri/src/theme.rs` (HKCU Personalize + DWM AccentPalette reader, Acrylic/Mica tint sync, `system-theme-updated` event), `src-tauri/src/tray_icons.rs` (procedural 32×32 RGBA renderer for 5 adaptive icon styles), and `src-tauri/src/brightness.rs` (`LogicalBrightnessCache` zero-bounce projection + unified logical write helpers).
- Upgraded `src-tauri/src/tray.rs`: `TrayClickGate` blur-to-click race fix, pure `work_area()` multi-monitor / negative-coord / taskbar-edge-aware positioning, async non-blocking tray refresh (`spawn_refresh_async` with `AtomicBool` guard), and live tray icon/menu locale refresh.
- Upgraded `commands.rs` (`async fn refresh_monitors`, `get_system_theme`, `hide_flyout`, DPI-aware `set_flyout_height`, live theme/icon/lang/remap sync), `hotkeys.rs` (unified logical brightness + localized OSD notices), and `lib.rs` (`--minimized` launch handling while keeping startup flyout show + 800 ms blur grace for normal launches).
- Upgraded React frontend (`ui/src/i18n.ts`, `Icons.tsx`, `App.tsx`, `FlyoutPanel.tsx`, `MonitorSlider.tsx`, `OsdOverlay.tsx`, `SettingsPanel.tsx`, `styles.css`): 1:1 Win11 Fluent polish, dynamic `--accent` tokens, WinUI 3 slider ring, entrance animations (`prefers-reduced-motion` aware), wheel/arrow/`Shift`/`PageUp`/`PageDown`/`Esc`, 2nd-click confirmation for VCP `0xD6` Power Off (per-monitor and flyout footer), visual 5-style tray icon picker, expanded General/Monitors/Hotkeys settings, and full `zh-CN` / `en-US` i18n.
- **Verified**: UI `tsc` + `vite build` pass (2.15 s, 180.24 kB JS / 11.32 kB CSS); Linux Clippy 0 warnings; Linux unit tests **35/35** (`twinkle-config` 11/11, `twinkle-core` 24/24); Windows MSVC workspace Clippy (`--all-targets`) 0 warnings; MSVC release artifacts staged in `dist-artifacts/` (`twinkle-rs.exe` 5.87 MiB / 6,160,384 B, `probe.exe` 356.5 KiB / 365,056 B, `Twinkle RS_0.1.0_x64-setup.exe` 1.76 MiB / 1,844,524 B), COFF imports pure UCRT with zero MinGW DLLs.

## `v0.2.0-m1` — 2026-12-30
- Added `docs/05-TOKEN-LEDGER.md` Obsidian token usage ledger (`9b9bc60`).
- Added `crates/twinkle-core/src/display_config.rs`: `QueryDisplayConfig` EDID names, stable `monitorDevicePath` IDs, WMI-to-CCD matcher, HDR detection, and SDR white-level read/write (`DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL = 11` / `-18` packet).
- Added `crates/twinkle-core/src/gamma.rs`: optional safe non-blackout GDI Gamma Ramp software dimming fallback (off by default).
- Upgraded `ddc.rs` & `wmi_brightness.rs`: per-monitor `OwnedPhysicalMonitor` handle cache (evict + 1x reacquire retry), caps-aware VCP discovery, WMI/DDC deduplication, accurate WMI `is_primary`, SDR/Gamma fallbacks.
- Refactored `queue.rs` to isolated per-monitor worker threads with EEPROM write deduplication and `clear_dedup_cache()` on refresh.
- Fixed `events.rs`: top-level hidden window for broadcast `WM_DISPLAYCHANGE` / `WM_POWERBROADCAST`, Modern Standby `GUID_CONSOLE_DISPLAY_STATE`, async `mpsc` dispatch thread, occlusion-safe on-demand `WH_MOUSE_LL` (`WindowFromPoint` + `GA_ROOT` + `WM_APP + 1`), and `is_exclusive_fullscreen()`.
- Upgraded `MonitorManager` (`lib.rs`) with dual SDR/HDR brightness memory (fixes Twinkle Tray Issue #1357), bidirectional `normalize_vcp`/`denormalize_vcp` scaling, `input_source & 0xFF` masking, and `hidden`-filtered batch methods; upgraded `probe.exe --verbose` to print `DisplayConfig` targets.
- Added `tauri-plugin-single-instance v2.5.5` (first in plugin chain), fixed idle dimming restore (`idle_ms < threshold_ms` + 500 ms poll while dimmed), debounced display/power rescans, extended `AppConfig` (`OsdConfig`, `sdr_replaces_primary`, `gamma_fallback_enabled`, `ToggleLinkAll`, `PowerOff`), and built focusless click-through fullscreen-aware OSD (`src-tauri/src/osd.rs` + `ui/src/components/OsdOverlay.tsx`).
- **Verified**: UI `tsc` + `vite build` pass (1.12 s); Linux Clippy 0 warnings; unit tests **30/30** (`twinkle-config` 6/6, `twinkle-core` 24/24); Windows MSVC workspace Clippy 0 warnings; MSVC release artifacts staged in `dist-artifacts/` (`twinkle-rs.exe` 5.80 MiB / 6,083,584 B, `probe.exe` 356 KiB / 364,544 B, `Twinkle RS_0.1.0_x64-setup.exe` 1.74 MiB / 1,822,804 B).

## `v0.2.0-m0` — 2026-12-30
- Added `AGENTS.md` and Obsidian-compatible `docs/` vault (`00-ROADMAP.md`–`04-CHANGELOG.md`, `handover/M0.md`).
- Fixed Clippy blockers across Linux & Windows MSVC: `is_none_or` (`twinkle-core/src/lib.rs`), `#[derive(Default)]` on `ThemeMode` (`twinkle-config/src/lib.rs`), gated `MonitorBackend` imports for non-Windows builds, `collapsible_match` (`events.rs`).
- Removed duplicate `window-vibrancy = "0.5"` and unused `tokio` (direct + workspace dep); migrated Acrylic/Mica setup to Tauri v2 native `EffectsBuilder` / `set_effects`.
- Added `crates/twinkle-config/src/logging.rs`: lightweight `tracing` file subscriber writing to `twinkle-rs.log` with 512 KB startup truncation (keeps trailing 128 KB) and panic hook support.
- Added `crates/twinkle-core/src/capabilities.rs`: pure-Rust MCCS capabilities parser; wired Dxva2 `GetCapabilitiesStringLength` / `CapabilitiesRequestAndCapabilitiesReply` (2-arg `&mut [u8]` signature in `windows 0.58`) and upgraded `probe.exe --verbose`.
- Optimized `.github/workflows/build.yml` (`npm ci`, removed duplicate `cargo build --release` before `tauri build`).
- **Verified**: UI `tsc` + `vite build` pass; Linux Clippy 0 warnings; unit tests **11/11** (`twinkle-config` 5/5, `twinkle-core` 6/6); Windows MSVC (`x86_64-pc-windows-msvc`) workspace Clippy 0 warnings; MSVC release artifacts staged in `dist-artifacts/` (`twinkle-rs.exe` 5.61 MiB / 5,879,808 B, `probe.exe` 304 KiB / 311,296 B, `Twinkle RS_0.1.0_x64-setup.exe` 1.69 MiB / 1,770,859 B).

## `v0.1.0-baseline` — 2026-12-30
- Initial import from `twinkle-rs-neon-v3-source.zip` (47 tracked files; removed pre-generated `src-tauri/gen`).
