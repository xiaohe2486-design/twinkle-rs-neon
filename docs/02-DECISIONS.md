---
title: Architecture Decision Records (ADRs)
type: adr
summary: 记录 ADR-001~006 核心技术选型与已否决方案，避免重复权衡
code_paths:
  - Cargo.toml
  - src-tauri/Cargo.toml
  - crates/
tags: [adr, decisions, architecture]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[01-ARCHITECTURE]] | [[03-PITFALLS]]

# Architecture Decision Records (ADRs)

Concise records of accepted and rejected technical choices so future sessions do not re-litigate settled trade-offs.

## ADR-001: Direct `windows 0.58` Dxva2 + Pure-Rust MCCS Parser
- **Decision**: Keep direct `windows` crate `Dxva2` calls and implement a pure-Rust balanced-paren MCCS capabilities parser (`capabilities.rs`).
- **Rejected**: `ddc-winapi 0.2.2` and `ddc-hi 0.4.1`.
- **Rationale**: `ddc-winapi` is 2+ years stale on legacy `winapi` and cannot read EDID; `ddc-hi` is 5+ years stale. Adding them bloats the dependency graph with duplicate Win32 bindings and removes control over handle caching, retry delays, and write deduplication. Consistent with modern Rust+Tauri tools (`portshift`, `display-dj`).

## ADR-002: `QueryDisplayConfig` + `DisplayConfigSetDeviceInfo(-18)` for HDR SDR Brightness
- **Decision**: In M1, read monitor names/paths/HDR state via `QueryDisplayConfig` and `DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL (11)`, and write SDR white level via undocumented packet type `0xFFFFFFEE (-18)` isolated behind a probe/fallback module with separate SDR/HDR brightness persistence.
- **Rejected**: `dwmapi.dll` ordinal 171 (`DwmpSDRToHDRBoost`).
- **Rationale**: Recent Windows 11 builds desynchronize ordinal 171 from the System Settings slider and `SdrWhiteLevelInNits`. Packet `-18` is what modern tools (`hdr-sundial`, `brightless`, Twinkle Tray v1.17+) use and stays in sync with Windows Settings.

## ADR-003: `tauri-plugin-global-shortcut 2.4.1` + Focusless Fullscreen-Aware OSD
- **Decision**: Keep `tauri-plugin-global-shortcut 2.4.1` (`RegisterHotKey` backend) and build a dedicated focusless OSD window (`WS_EX_NOACTIVATE`, click-through, silenced on exclusive fullscreen via `SHQueryUserNotificationState`).
- **Rejected**: Global `WH_KEYBOARD_LL` keyboard hook.
- **Rationale**: `2.4.1` already includes handler-lock deadlock and Windows held-key CPU fixes. `RegisterHotKey` has zero idle CPU overhead, avoids AV heuristics, and supports key repeat natively. Note: laptop Fn brightness keys handled in EC/BIOS cannot be intercepted by user-mode apps.

## ADR-004: `tauri-plugin-single-instance` for Single-Instance & CLI Forwarding
- **Decision**: In M1/M4, register `tauri-plugin-single-instance` first in the plugin chain to enforce one tray instance and forward CLI args (`--List`, `--Set`, `--Offset`, `--VCP`, etc.) parsed with lightweight handcrafted code.
- **Rejected**: Local UDP/HTTP control server and `clap`.
- **Rationale**: Local UDP sockets can trigger Windows Firewall prompts and add background listeners; `clap` adds unnecessary binary size for ~9 simple flags.

## ADR-005: Tauri v2 Native `set_effects` & Destroy-on-Close Settings Window
- **Decision**: Remove direct `window-vibrancy = "0.5"` (duplicate alongside Tauri 2.13.1's transitive `0.8.1`) and unused `tokio` direct dep from `src-tauri/Cargo.toml`; use Tauri v2's built-in `EffectsBuilder` / `set_effects`. In M3, make `open_settings_window` `async` and destroy the WebView2 instance when closed.
- **Rationale**: Cuts duplicate crates, follows official Tauri v2 Windows guidance (sync window creation can deadlock on Windows), and keeps idle RAM minimal.

## ADR-006: Zero-Bloat Utilities & Custom `tracing` File Subscriber
- **Decision**: Implement `FileTracingSubscriber` directly on `tracing` + `chrono` (already in `Cargo.lock`) inside `crates/twinkle-config/src/logging.rs` with 512 KB startup truncation (keeps trailing 128 KB). For M3/M4, hand-roll ~40-line NOAA sunrise/sunset math and attach `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` only when per-app profiles exist.
- **Rejected**: `tracing-subscriber` + `tracing-appender` stack (heavy pull-in for a single rotating text log).
- **Rationale**: Keeps single-file release binary small and lets `cargo test -p twinkle-config` verify logging & truncation on Linux without WebKitGTK.
