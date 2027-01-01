---
title: Twinkle RS Roadmap & Feature Parity Matrix
type: workflow
summary: Route C Tier 2 里程碑完成清单与 Twinkle Tray 功能对齐矩阵
code_paths:
  - crates/
  - src-tauri/
  - ui/
tags: [roadmap, parity, milestone]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[01-ARCHITECTURE]] | [[04-CHANGELOG]]

# Twinkle RS Roadmap & Feature Parity Matrix

Target: **Route C · Tier 2** (~98% functional & UX parity with MIT-licensed `xanderfrangos/twinkle-tray` v1.17.x on Rust + Tauri v2, Windows 11 x64 MSVC).

## Milestones

### M0 — Engineering Base, Docs Vault, Logging & Capabilities Probe (`v0.2.0-m0`)
- [x] Import baseline zip & create Git tag `v0.1.0-baseline`
- [x] Add `AGENTS.md` + Obsidian-compatible `docs/` vault
- [x] Fix Rust Clippy blockers (`is_none_or`, `ThemeMode` `#[derive(Default)]`, non-Windows `unused_imports`, `collapsible_match`)
- [x] Deduplicate `window-vibrancy` (use Tauri v2 native `set_effects`) and remove unused `tokio` direct dep
- [x] Add zero-bloat `tracing` file subscriber with 512 KB truncation in `twinkle-config/src/logging.rs`
- [x] Add pure-Rust MCCS capabilities parser (`capabilities.rs`) + Dxva2 capabilities query + `probe.exe --verbose`
- [x] Optimize `.github/workflows/build.yml` (`npm ci`, eliminate duplicate release `cargo build`)
- [x] Verify UI `tsc`/`build`, Linux tests (11/11), Windows MSVC `clippy`, `cargo-xwin` release `.exe` + NSIS bundle

### M1 — Hardware Core Hardening, Hotkeys & Focusless OSD (`v0.2.0-m1`)
- [x] `QueryDisplayConfig` EDID real model names + stable `monitorDevicePath` IDs (drop mutable `\\.\DISPLAYx`)
- [x] Per-monitor isolated worker threads + cached `PHYSICAL_MONITOR` handles (auto-recreate on error) + EEPROM write dedup
- [x] Use parsed MCCS capabilities for VCP availability & actual `0x60` ports; bidirectional `max` scaling for contrast/volume
- [x] HDR SDR white-level control (`GET_SDR_WHITE_LEVEL = 11` / `DisplayConfigSetDeviceInfo(-18)`) with independent SDR/HDR level cache & safe fallback
- [x] Optional per-monitor Gamma Ramp software dimming fallback (off by default)
- [x] Fix `events.rs` top-level hidden window for `WM_DISPLAYCHANGE` + `WM_POWERBROADCAST` + Modern Standby `GUID_CONSOLE_DISPLAY_STATE`
- [x] Fix idle-dimming restore condition (`idle_ms < threshold_ms` + fast 500 ms restore poll while dimmed)
- [x] Harden `WH_MOUSE_LL` taskbar wheel (`WindowFromPoint` + `GetAncestor(GA_ROOT)`, async channel, unregister when disabled)
- [x] Add `tauri-plugin-single-instance` (prevent duplicate instances, prepare CLI arg forwarding)
- [x] Enhanced hotkeys (per-monitor / linked / all / set / offset / VCP / toggle link / power off) + independent focusless OSD window (`WS_EX_NOACTIVATE` + `SHQueryUserNotificationState` fullscreen silence)

### M2 — Win11 Fluent Flyout, Tray UX & Bilingual i18n (`v0.2.0-m2`)
- [x] Align flyout visual language with Twinkle Tray Win11 Fluent (system Accent color, dark/light sync, Acrylic tint sync, smooth animations)
- [x] Fix tray click-to-close race (`last_hidden` grace), `work_area()` multi-monitor / negative-coord / auto-hide taskbar positioning, async tray refresh
- [x] Unify `min_remap / max_remap` & `hidden` filtering across UI, Link All, hotkeys, wheel, and scheduler (fix bounce/double-remap)
- [x] Flyout scroll/arrow-key slider adjustments, `Esc` to dismiss, confirm-on-second-click for VCP `0xD6` Power Off
- [x] Multiple tray icon styles + right-click quick preset/power actions + `--minimized` autostart flag
- [x] Full `zh-CN` / `en-US` localization (auto-detect system locale, manual override)

### M3 — Full Settings Window, Calibration Curve & Schedules (`v0.2.0-m3`)
- [x] Convert `open_settings_window` to `async`, apply Win11 Mica, destroy WebView2 on close for minimal idle RAM
- [x] Full tabs: General & Appearance, Monitors (rename w/ spaces, reorder, hide, HDR-SDR replace slider, Gamma fallback), Calibration Curve editor, DDC/CI & Custom VCP codes, Time Adjustments & NOAA Sunrise/Sunset (with smooth fade), Hotkey Recorder & OSD settings, Diagnostics/Logs & Safe Mode
- [x] Fix Settings form UX bugs (name `.trim()` on blur, hotkey commit on save/record instead of per-keystroke)

### M4 — App Profiles, CLI Parity, Portable Mode & Polish (`v0.2.0-rc1`)
- [x] Per-app brightness profiles via on-demand `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` (zero hook overhead when empty)
- [x] CLI parity via `tauri-plugin-single-instance`: `--List`, `--MonitorNum`, `--MonitorID`, `--All`, `--Set`, `--Offset`, `--VCP`, `--Overlay`, `--Panel`
- [x] Portable mode (detect sibling `portable/` folder or `.portable` marker)
- [x] Final binary size & idle memory audit + release prep

## Feature Parity Matrix (Twinkle Tray v1.17.x vs Twinkle RS)

| Feature | Twinkle Tray | M4 / RC1 Status | Target |
| :--- | :---: | :---: | :---: |
| DDC/CI Brightness (`0x10`) | Yes | **Hardened** | M1 |
| WMI Internal Laptop Panel | Yes | **Dedup + Primary Fix** | M1 |
| EDID Model Name & Stable ID | Yes | **Done (`DisplayConfig`)** | M1 |
| MCCS Capabilities Auto-Discovery | Yes | **Done (VCP Drawer + Diag)** | M2/M3 |
| Contrast / Volume / Input / Power VCP | Yes | **Done (2-click Off)** | M2 |
| HDR SDR White-Level Slider | Yes | **Done (per-mon override)** | M1/M3 |
| Optional Gamma Software Dimming | Yes | **Done (per-mon override)** | M1/M3 |
| Per-Monitor Isolated Queue & Write Dedup | Yes | **Done (unit tested)** | M1 |
| Hot-Plug / Modern Standby Resume | Yes | **Done (top-level + S0ix)** | M1 |
| Idle Dimming & Restore | Yes | **Done (500ms wake poll)** | M1 |
| Taskbar Scroll Wheel (occlusion-safe) | Yes | **Done (on-demand hook)** | M1 |
| Global Hotkeys & Focusless OSD | Yes | **Done (Recorder + Test OSD)** | M1/M3 |
| Win11 Fluent Flyout + Accent + i18n | Yes | **Done (EN / `zh-CN` + Mica)** | M2/M3 |
| Multi-Point Calibration Curve | Yes | **Done (SVG + zero-bounce)** | M3 |
| Time Adjustments & Sunrise/Sunset | Yes | **Done (NOAA + smooth fade)** | M3 |
| Custom VCP Codes & Safe Mode | Yes | **Done (CRUD + Tester + `--safe-mode`)** | M3 |
| Per-App Profiles & Tray Presets | Yes | **Done (on-demand Hook + Presets)** | M4 |
| Single-Instance + CLI Control | Yes | **Done (standalone + forwarded)** | M4 |
| Portable Mode | Yes | **Done (`portable/` & `.portable`)** | M4 |

### M5 — 1:1 Official Twinkle Tray UI Replica & Code Signing (`v0.2.0`)
- [x] Config schema: `UiStyle` (`win10` default, `win11`, `system`), `use_acrylic`, `PanelVcpFeatures` (clean default panel)
- [x] Native theme/palette sync: Windows 11 build detection, Explorer `AccentPalette` slots, `ColorPrevalence`, DWM corner preference (`DWMWCP_DONOTROUND` / `DWMWCP_ROUND`), flush taskbar docking + `taskbar-position` event
- [x] 1:1 pure-CSS & JSX port of official `xanderfrangos/twinkle-tray` flyout (`BrightnessPanel`/`Slider`/`DDCCISliders`) & frameless Settings (`Titlebar`/`Sidebar`/`SettingsOption`/`SettingsChild`/`OfficialToggle`) supporting both Win10 and Win11 styles
- [x] Public-release code signing infra: MIT `LICENSE`, `src-tauri/app.manifest` (`asInvoker`), PE VersionInfo & NSIS `currentUser`, `scripts/sign-windows.ps1` (Azure Artifact Signing + PFX + `.tmp` uninstaller workaround), SignPath Foundation OSS job in `build.yml`, `README.md#code-signing-policy`, and `docs/06-CODE-SIGNING.md`

