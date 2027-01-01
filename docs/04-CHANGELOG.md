---
title: Changelog
type: workflow
summary: 从基线到 v0.2.0 及本地 Win11 修复的变更与验证记录
code_paths:
  - crates/
  - src-tauri/
  - ui/
tags: [changelog, releases, verification]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[00-ROADMAP]] | [[03-PITFALLS]]

# Changelog

## Unreleased (Local Windows 11 Verification & Fixes) — 2027-01-02 (`72ea08e`)
- Fixed P0/P1/P2 bugs found during physical Windows 11 testing (see [[03-PITFALLS]] B12–B18):
  - OSD stuck visible (`ShowWindow(SW_HIDE)`) and first-show blank race (`latest_payload` + `get_osd_payload`).
  - Double startup display scan (`last_display_state` sentinel in `events.rs`).
  - Debug build autostart registry hijack (`!cfg!(debug_assertions)` guard), standalone CLI `Chrome_WidgetWin_0 Error = 1412` on exit, and unknown CLI flags launching full GUI.
  - Conditional global hotkey reload (`safe_mode`/`hotkeys` diff) with conflict warnings (`get_hotkey_warnings` / `hotkey-warnings-updated` + Settings `.warning-banner`).
  - UI/UX fixes: slider focus ring, `Debug` label clipping & Win11 bottom pinning, light-mode OSD styling, buffered numeric inputs (`BufferedNumberInput`) + timer cleanup, and Custom VCP initial hardware value read.
- **Verified**: UI `tsc` + `vite build` pass; `twinkle-config`/`twinkle-core` tests **56/56**; workspace Clippy **0 warnings**; `cargo build -p twinkle-rs` + live Windows 11 regression pass.

## `v0.2.0` (1:1 Official UI Replica & Code Signing) — 2026-12-31
- Added `UiStyle` (`win10` default, `win11`, `system`), `use_acrylic` (`true` default), and `PanelVcpFeatures` (all `false` default) to `crates/twinkle-config/src/lib.rs` with backward-compatible legacy JSON deserialization and unit tests.
- Upgraded `src-tauri/src/theme.rs`, `tray.rs`, `commands.rs`, `lib.rs`, `osd.rs`, `i18n.rs`, `Cargo.toml`, and `capabilities/default.json`:
  - Detected OS Windows 11 build (`CurrentBuildNumber >= 22000`), `ColorPrevalence` colored taskbar flag, and full Explorer `AccentPalette` slots (`light1..3`, `dark1..3`, `light`, `medium`, `dark`).
  - Applied DWM corner preference (`DWMWCP_DONOTROUND` in Win10 / flyout / OSD, `DWMWCP_ROUND` in Win11 Settings) and cleared Acrylic/Mica effects cleanly when disabled or switching styles.
  - Updated `compute_flyout_position` to dock flush (`margin = 0`) against the taskbar work-area edge matching official `repositionPanel`, emit `taskbar-position`, and resize `"main"` to exact official widths (`356px` Win10 / `380px` Win11 with `12px` transparent drop-shadow margin).
  - Converted Settings window to frameless `1024×720` (`min 600×450`) matching official Twinkle Tray and granted window control permissions in `capabilities/default.json`.
- Rewrote React UI (`ui/src/`) as a 1:1 port of official `xanderfrangos/twinkle-tray` Win10 & Win11 styles while preserving all M0–M4 functionality (`Titlebar.tsx`, `SettingsOption.tsx`, `MonitorSlider.tsx`, `FlyoutPanel.tsx`, `SettingsPanel.tsx`, `OsdOverlay.tsx`, `App.tsx`, `i18n.ts`, `styles.css`).
- Added public-release code signing & SmartScreen remediation infrastructure: MIT `LICENSE`, `src-tauri/app.manifest` (`asInvoker`), `src-tauri/build.rs`, Windows bundle/NSIS `currentUser` metadata in `tauri.conf.json`, `scripts/sign-windows.ps1` (Azure Artifact Signing + PFX + NSIS `*.tmp` uninstaller handling), upgraded `.github/workflows/build.yml` (inline signing + optional SignPath Foundation OSS job) & `publish-release.yml` (auto-prefer signed artifact + dynamic setup `.exe` name), `README.md#code-signing-policy`, and `docs/06-CODE-SIGNING.md`.
- **Verified**: UI `tsc` + `vite build` pass (2.00 s, 234.68 kB JS / 30.14 kB CSS); Linux Clippy 0 warnings; Linux unit tests **55/55** (`twinkle-config` 29/29, `twinkle-core` 26/26); Windows MSVC workspace Clippy (`--all-targets`) 0 warnings; MSVC release artifacts (`twinkle-rs.exe` **6.22 MiB** / 6,524,928 B, `probe.exe` **360.5 KiB** / 369,152 B, `Twinkle RS_0.2.0_x64-setup.exe` **1.87 MiB** / 1,957,245 B); `llvm-readobj --coff-imports` verified pure UCRT + `dwmapi.dll`/`dxva2.dll` with zero MinGW DLLs; `llvm-readobj --coff-resources` verified embedded `ICON`, `GROUP_ICON`, `VERSIONINFO`, and `MANIFEST` (`asInvoker` + Win10/11 GUID); JSON & workflow YAML parsed cleanly.

## `v0.2.0-rc1` — 2026-12-31
- Added Portable Mode detection (`crates/twinkle-config/src/store.rs`): checks sibling `portable/` folder first, then `.portable` marker file, routing both `config.json` and `twinkle-rs.log` into the portable directory; exposed live `portable_mode` in Diagnostics UI.
- Added Per-App Brightness Profiles (`crates/twinkle-config/src/app_profiles.rs`, `crates/twinkle-core/src/events.rs`, `src-tauri/src/lib.rs`, `ui/src/components/SettingsPanel.tsx`): on-demand `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` (strictly zero hook overhead when rule list is empty or Safe Mode is active), self-process exclusion (`twinkle-rs.exe`), A→B→unprofiled original baseline restoration, and visible running-app picker (`list_running_apps`).
- Added Twinkle Tray-compatible CLI parser & executor (`crates/twinkle-config/src/cli.rs`, `src-tauri/src/cli.rs`): supports `--List`, `--MonitorNum`, `--MonitorID`, `--All`, `--Set`, `--Offset` (including negative deltas), `--VCP` (hex/decimal `:` `,` or 2-arg), `--Overlay`, `--Panel`, `--minimized`/`-m`, `--safe-mode`, and `--help`/`-h` via both standalone execution (`AttachConsole(ATTACH_PARENT_PROCESS)`) and `tauri-plugin-single-instance` argument forwarding.
- Added tray Quick Presets submenu (`100%`, `75%`, `50%`, `25%`, `0%`) and Display Standby action in `src-tauri/src/tray.rs` with bilingual `en-US`/`zh-CN` labels.
- Polished `SettingsPanel.tsx` to sync `calibration_curve` endpoints and monotonic bounds when `min_remap`/`max_remap` change numerically and fixed `max_remap = 0` input handling.
- Bumped workspace and Tauri bundle version to `0.2.0`.
- **Verified**: UI `tsc` + `vite build` pass (1.36 s, 211.32 kB JS / 14.77 kB CSS); Linux Clippy 0 warnings; Linux unit tests **55/55** (`twinkle-config` 29/29, `twinkle-core` 26/26); Windows MSVC workspace Clippy (`--all-targets`) 0 warnings; final MSVC release artifacts in `dist-artifacts/` (`twinkle-rs.exe` **6.19 MiB** / 6,489,600 B, `probe.exe` **360.5 KiB** / 369,152 B, `Twinkle RS_0.2.0_x64-setup.exe` **1.85 MiB** / 1,943,803 B); `llvm-readobj --coff-imports` verified pure UCRT (`api-ms-win-crt-*`) with **zero** MinGW DLLs.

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
