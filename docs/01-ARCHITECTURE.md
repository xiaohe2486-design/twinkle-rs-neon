---
title: Architecture & Contracts
type: architecture
summary: Crate 边界、线程模型、Tauri IPC 命令与事件契约总览
code_paths:
  - crates/twinkle-core/src/
  - crates/twinkle-config/src/
  - src-tauri/src/
  - ui/src/
tags: [architecture, ipc, threads, contracts]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[02-DECISIONS]] | [[03-PITFALLS]]

# Architecture & Contracts

> Contract-first overview of crates, threads, IPC commands, and events. See [02-DECISIONS.md](02-DECISIONS.md) / [[02-DECISIONS]] for rationale and [03-PITFALLS.md](03-PITFALLS.md) / [[03-PITFALLS]] for known Win32 traps.

## Crate Boundaries

```text
ui/ (React 18 + TS + Vite 6)   ── FlyoutPanel, SettingsPanel, OsdOverlay (#/osd)
   │  Tauri invoke / listen
   ▼
src-tauri/ (twinkle-rs)        ── single-instance, tray, windows, vibrancy, hotkeys, osd, automation loop
   ├── crates/twinkle-config/  ── AppConfig (incl. OsdConfig), atomic JSON store, scheduler, autostart, file logger
   └── crates/twinkle-core/    ── MonitorManager (dual SDR/HDR cache), display_config (EDID/HDR-SDR), ddc (handle cache),
                                  capabilities (MCCS), gamma (fallback), wmi_brightness, queue (per-monitor), events
```

## Thread Model (M1 Current State)
1. **Main / Tao UI thread**: Tauri event loop, tray icon/menu, `main` flyout window, `settings` window, lazy focusless `osd` window (`WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`).
2. **`twinkle-mon-worker` threads (1 per active monitor)** (`queue.rs`): Debounced latest-value coalescing + per-slot EEPROM write deduplication; slow displays never block WMI or healthy monitors.
3. **`twinkle-win32-events` thread** (`events.rs`): Top-level hidden window receiving `WM_DISPLAYCHANGE`, `WM_POWERBROADCAST` + Modern Standby `GUID_CONSOLE_DISPLAY_STATE`, and on-demand `WH_MOUSE_LL` (attached only when enabled via `WM_APP + 1`).
4. **`twinkle-event-dispatch` thread** (`events.rs`): Consumes `mpsc` events asynchronously so Win32 callbacks & mouse hooks return immediately.
5. **`twinkle-automation` thread** (`lib.rs`): Polls `TimeScheduler` and `get_idle_time_ms()` (2s normal, 500ms while idle-dimmed for fast restore).
6. **Ad-hoc scan & timer threads**: Startup scan, debounced (1200ms) display/power rescans (`rescan_seq`), and OSD auto-hide timers (`osd.seq`).

## Tauri IPC Command Contract (`src-tauri/src/commands.rs`)

| Command | Params | Return | Notes |
| :--- | :--- | :--- | :--- |
| `list_monitors` | — | `Vec<MonitorInfo>` | Non-blocking cached snapshot |
| `refresh_monitors` | — | `Vec<MonitorInfo>` | Forces CCD+WMI+DDC/SDR/Gamma scan & emits `monitors-updated` (async in M2) |
| `set_brightness` | `monitorId: string, brightness: number` | `Result<u32, String>` | Routes to WMI / DDC / SDR white level / Gamma; remap bounce fix in M2 |
| `set_sdr_brightness` | `monitorId: string, brightness: number` | `Result<u32, String>` | Explicit HDR SDR content brightness write (`-18` packet) |
| `set_all_brightness` | `brightness: number` | `Vec<(String, u32)>` | Skips `hidden` displays |
| `set_vcp` | `monitorId: string, feature: VcpCode, value: number` | `Result<(), String>` | Scales contrast/volume by hardware `max`; masks `input_source & 0xFF` |
| `list_input_sources` | — | `Vec<(u32, String)>` | Static MCCS presets (UI per-monitor caps list in M2) |
| `get_config` | — | `AppConfig` | Returns current in-memory config |
| `save_config` | `config: AppConfig` | `Result<AppConfig, String>` | Syncs autostart, debounce, SDR/Gamma flags, dynamic wheel hook, hotkeys; emits `config-updated` |
| `set_flyout_height` | `height: number` | `Result<(), String>` | Clamped `140..=680` logical px, repositions flyout |
| `open_settings_window` | — | `Result<(), String>` | Focuses or creates `settings` window (`async` in M3) |
| `get_osd_payload` | — | `Option<OsdPayload>` | Returns latest active OSD payload to avoid first-show mount race |
| `get_hotkey_warnings` | — | `Vec<String>` | Returns global hotkey registration warnings from startup or latest hotkey save |

## Tauri Event Contract
- `monitors-updated` -> payload: `MonitorInfo[]` (emitted on scan, set, hotkey, wheel, schedule, idle).
- `config-updated` -> payload: `AppConfig` (emitted on `save_config` and `ToggleLinkAll` hotkey).
- `osd-update` -> payload: `OsdPayload` (emitted exclusively to `"osd"` window).
- `hotkey-warnings-updated` -> payload: `string[]` (emitted by `save_config` when `safe_mode` or `hotkeys` change and trigger reload).

## Logging & Diagnostic Files
- Config: `%APPDATA%\twinkle-rs\config.json` (Unix fallback: `$XDG_CONFIG_HOME` / `$HOME/.config`).
- Log: `%APPDATA%\twinkle-rs\twinkle-rs.log` (max 512 KB, keeps trailing 128 KB on truncation at startup, `INFO+` globally + `DEBUG+` for `twinkle_*` + `[PANIC]`).
- Probe CLI: `probe.exe [--verbose | -v] [set <idx> <0-100>]` (prints CCD EDID/HDR/SDR targets, raw VCPs, and parsed MCCS capabilities).
