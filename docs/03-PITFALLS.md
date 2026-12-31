# Windows 11 Pitfalls & Audited Bugs Ledger

Track hard-won traps and audited edge cases so they are never reintroduced.

## Historical Guardrails (Must NEVER Regress)
1. **MinGW (`x86_64-pc-windows-gnu`) COM ABI crash**: `webview2-com` crashes silently on real Windows when cross-compiled with MinGW. Always target `x86_64-pc-windows-msvc`.
2. **Missing `custom-protocol` default feature**: Without `default = ["custom-protocol"]` in `src-tauri/Cargo.toml`, bare `cargo build --release` tries to load `http://localhost:5173` and exits/blanks.
3. **WebView2 launch focus jitter**: Showing the flyout triggers a transient `WindowEvent::Focused(false)` right after show. Keep startup show + 800 ms blur grace period (`last_shown`) and persistent `twinkle-rs.log`.
4. **`windows-latest` CI queue stalls**: Previously queued > 1 hour. Keep `runs-on: windows-2022`, `concurrency` (`cancel-in-progress: true`), and `Swatinem/rust-cache@v2`.

## Audited Windows 11 Edge Cases (Backlog -> Fix Target)

| # | Area | Problem Found in Baseline | Fix Target |
| :--- | :--- | :--- | :--- |
| B1 | `events.rs:168-181` | `HWND_MESSAGE` message-only window never receives broadcast `WM_DISPLAYCHANGE` / `WM_POWERBROADCAST`. Also lacks Modern Standby `GUID_CONSOLE_DISPLAY_STATE`. | **M1 (fixed)** |
| B2 | `lib.rs:157,185` | Idle loop sleeps 5s while restore checks `idle_ms < 2_000`, leaving screens stuck dimmed after user moves mouse briefly. | **M1 (fixed)** |
| B3 | `lib.rs` / `ddc.rs` / `queue.rs` | `tracing::debug!` / `tracing::warn!` had no subscriber initialized, silently dropping all DDC/WMI errors. Log file also grew unbounded. | **M0 (fixed)** |
| B4 | `events.rs:82-145` | `WH_MOUSE_LL` checks only `FindWindowW`+`PtInRect` (ignores fullscreen occlusion, finds only one secondary taskbar), stays installed when disabled, and calls `app.emit` under hook risk. | **M1 (fixed)** |
| B5 | `queue.rs` & `ddc.rs` | Single global writer thread lets one slow monitor block WMI/other displays; every write re-enumerates all `PHYSICAL_MONITOR` handles; contrast/volume not scaled by hardware `max`; `input_source` lacks `& 0xFF` mask; IDs depend on mutable `\\.\DISPLAYx`. | **M1 (fixed)** |
| B6 | `commands.rs:32-48` | `min_remap`/`max_remap` writes remapped value back into `mon.brightness`, causing slider bounce & double-remapping; Link All/hotkeys/wheel/scheduler bypass remap & `hidden`. | **M2 / M3 (fixed)** |
| B7 | `tray.rs` & `lib.rs` | Blur-then-click race prevents clicking tray icon to close open flyout; `position_flyout_near_taskbar` hardcodes `primary_monitor()`, `56*scale`, and `.max(0)`; tray `Refresh` blocks UI thread; Acrylic tint `#181818` & thumb border `#2b2b2b` ignore light theme. | **M2 (fixed)** |
| B8 | `commands.rs:152` | Synchronous `open_settings_window` creates WebView2 window inside sync Tauri command (deadlock risk on Windows). | **M3 (fixed)** |
| B9 | `SettingsPanel.tsx` | Custom name calls `.trim()` on every keystroke (blocks spaces); hotkey input calls `saveConfig` + re-registers global hotkeys per keystroke; hotkey row lacks `monitor_id` picker; VCP `Off` button lacks confirmation. | **M2 / M3 (fixed)** |
| B10 | `src-tauri/Cargo.toml` & `build.yml` | Duplicate `window-vibrancy` (`0.5` + `0.8.1`), unused `tokio` direct dep, CI runs `cargo build --release` before `tauri build` (double build) and `npm install` instead of `npm ci`. | **M0 (fixed)** |
| B11 | `twinkle-core` clippy | `lib.rs:104` triggers `clippy::unnecessary_map_or` on Rust 1.100 stable; `MonitorBackend` triggers `unused_imports` on non-Windows targets. | **M0 (fixed)** |

## Linux Cross-Build Notes (Cloud VM)
- `cargo-xwin` + `lld` + `llvm-rc` + `makensis` allow full `x86_64-pc-windows-msvc` compilation & NSIS bundling in Linux VM when Windows hardware is unavailable.
- Use `XWIN_CACHE_DIR=/home/antigravity/.cache/xwin-sysroot cargo xwin cache windows-msvc-sysroot` with `XWIN_CROSS_COMPILER=clang`: default `cargo xwin cache xwin` unpacks UWP `store_headers.msi` (thousands of WinRT headers), which exceeds 10 min on overlayfs.
- Install `libayatana-appindicator3-dev` on the Linux host: `tauri-cli` v2 checks host `pkg-config` for `ayatana-appindicator3-0.1` whenever `tray-icon` is enabled, even when cross-bundling Windows NSIS (`--target x86_64-pc-windows-msvc`).
- Real runtime validation (DDC/CI I2C, WMI, DWM Acrylic/Mica, tray icon rendering, HDR `-18` packet) still requires a physical Windows 11 PC smoke test.
