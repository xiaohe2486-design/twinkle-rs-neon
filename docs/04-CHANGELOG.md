# Changelog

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
