# Architecture & Contracts

> Contract-first overview of crates, threads, IPC commands, and events. See [02-DECISIONS.md](02-DECISIONS.md) for rationale and [03-PITFALLS.md](03-PITFALLS.md) for known Win32 traps.

## Crate Boundaries

```text
ui/ (React 18 + TS + Vite 6)
   │  Tauri invoke / listen
   ▼
src-tauri/ (twinkle-rs)          ── tray, windows, vibrancy, hotkeys, automation loop
   ├── crates/twinkle-config/    ── AppConfig, atomic JSON store, scheduler, HKCU autostart, tracing file logger
   └── crates/twinkle-core/      ── MonitorManager, Dxva2 DDC/CI, MCCS caps parser, WMI, debounced queue, Win32 events
```

## Thread Model (M0 Current State)
1. **Main / Tao UI thread**: Tauri event loop, tray icon/menu, `main` flyout window, `settings` window.
2. **`twinkle-vcp-writer` thread** (`queue.rs`): Debounced latest-value coalescing queue (planned upgrade to per-monitor workers in M1).
3. **`twinkle-win32-events` thread** (`events.rs`): Hidden Win32 window + `WH_MOUSE_LL` taskbar wheel hook (planned upgrade to top-level window + async channel in M1).
4. **`twinkle-automation` thread** (`lib.rs`): 5s loop polling `TimeScheduler` and `get_idle_time_ms()` (restore condition fix planned in M1).
5. **Ad-hoc scan threads**: Startup hardware scan and `DisplayChanged`/`PowerResume` delayed (1200ms) rescans.

## Tauri IPC Command Contract (`src-tauri/src/commands.rs`)

| Command | Params | Return | Notes |
| :--- | :--- | :--- | :--- |
| `list_monitors` | — | `Vec<MonitorInfo>` | Non-blocking cached snapshot |
| `refresh_monitors` | — | `Vec<MonitorInfo>` | Forces WMI+DDC scan & emits `monitors-updated` (async in M2) |
| `set_brightness` | `monitorId: string, brightness: number` | `Result<u32, String>` | Respects `min_remap`/`max_remap` (bounce fix in M2) |
| `set_all_brightness` | `brightness: number` | `Vec<(String, u32)>` | Sets all cached displays |
| `set_vcp` | `monitorId: string, feature: VcpCode, value: number` | `Result<(), String>` | `brightness \| contrast \| input_source \| volume \| power_mode` |
| `list_input_sources` | — | `Vec<(u32, String)>` | Static MCCS presets (per-monitor caps in M1/M2) |
| `get_config` | — | `AppConfig` | Returns current in-memory config |
| `save_config` | `config: AppConfig` | `Result<AppConfig, String>` | Syncs autostart, wheel flag, atomic write, reloads hotkeys, emits `config-updated` |
| `set_flyout_height` | `height: number` | `Result<(), String>` | Clamped `140..=680` logical px, repositions flyout |
| `open_settings_window` | — | `Result<(), String>` | Focuses or creates `settings` window (`async` in M3) |

## Tauri Event Contract
- `monitors-updated` -> payload: `MonitorInfo[]` (emitted on scan, set, hotkey, wheel, schedule, idle).
- `config-updated` -> payload: `AppConfig` (emitted on `save_config`).

## Logging & Diagnostic Files
- Config: `%APPDATA%\twinkle-rs\config.json` (Unix fallback: `$XDG_CONFIG_HOME` / `$HOME/.config`).
- Log: `%APPDATA%\twinkle-rs\twinkle-rs.log` (initialized by `twinkle_config::logging::init_logging`, max 512 KB, keeps trailing 128 KB on truncation at startup, records `INFO+` globally and `DEBUG+` for `twinkle_*` targets plus `[PANIC]`).
- Probe CLI: `probe.exe [--verbose | -v] [set <idx> <0-100>]`.
