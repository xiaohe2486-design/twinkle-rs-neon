# Changelog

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
