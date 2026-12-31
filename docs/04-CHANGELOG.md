# Changelog

## `v0.2.0-m0` — Pending Verification
- Added `AGENTS.md` and Obsidian-compatible `docs/` vault (`00-ROADMAP.md`–`04-CHANGELOG.md`, `handover/M0.md`).
- Fixed Clippy blockers: `is_none_or` in `crates/twinkle-core/src/lib.rs`, gated `MonitorBackend` imports for non-Windows builds.
- Removed duplicate `window-vibrancy = "0.5"` and unused direct `tokio` from `src-tauri/Cargo.toml`; migrated Acrylic/Mica setup to Tauri v2 native `EffectsBuilder` / `set_effects`.
- Added `crates/twinkle-config/src/logging.rs`: lightweight `tracing` file subscriber writing to `twinkle-rs.log` with 512 KB startup truncation (keeps trailing 128 KB) and panic hook support.
- Added `crates/twinkle-core/src/capabilities.rs`: pure-Rust MCCS capabilities parser + unit tests; wired Dxva2 `GetCapabilitiesStringLength` / `CapabilitiesRequestAndCapabilitiesReply` and upgraded `probe.exe --verbose`.
- Optimized `.github/workflows/build.yml` (`npm ci`, removed duplicate `cargo build --release` before `tauri build`).

## `v0.1.0-baseline` — 2026-12-30
- Initial import from `twinkle-rs-neon-v3-source.zip` (47 tracked files; removed pre-generated `src-tauri/gen`).
