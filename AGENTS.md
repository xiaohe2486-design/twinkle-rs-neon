# Twinkle RS (`twinkle-rs-neon`) — Agent Entry Guide

> **Goal (Route C · Tier 2)**: Achieve ~98% feature & UX parity with MIT-licensed [`xanderfrangos/twinkle-tray`](https://github.com/xanderfrangos/twinkle-tray) using **Rust + Tauri v2 + React/TS** for Windows 11 x64 (lightweight single-file < 10 MB, low idle RAM).

## Non-Negotiable Guardrails
1. **MSVC toolchain only (`x86_64-pc-windows-msvc`)** — never switch back to MinGW (`x86_64-pc-windows-gnu`), which crashes in `webview2-com` COM ABI on Windows.
2. **Keep `default = ["custom-protocol"]`** in `src-tauri/Cargo.toml` so `cargo build --release` always embeds `ui/dist`.
3. **Keep startup flyout show + 800 ms blur grace + log file** in `src-tauri/src/lib.rs` (prevents WebView2 focus jitter from hiding on launch; logs go to `%APPDATA%\twinkle-rs\twinkle-rs.log`).
4. **Keep `runs-on: windows-2022`**, `concurrency` (`cancel-in-progress: true`), and `Swatinem/rust-cache@v2` in `.github/workflows/build.yml`.
5. **Minimal dependencies** — do NOT add `ddc-winapi`, `ddc-hi`, `clap`, or heavy logging crates. Prefer `windows` crate + small pure-Rust modules.

## Exact Commands
```powershell
# Icons & UI (Windows or Linux)
node scripts/generate-icons.mjs
npm --prefix ui ci && npx --prefix ui tsc -p ui/tsconfig.json --noEmit && npm --prefix ui run build

# Native Windows 11 local workflow (fast tiered loop; setup via scripts/setup-local-dev.ps1)
cargo clippy -p twinkle-config -p twinkle-core --all-targets -- -D warnings
cargo test -p twinkle-config -p twinkle-core
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p twinkle-rs                         # Fast dev binary (uses user ~/.cargo/config.toml)
npx --yes @tauri-apps/cli@2 build --bundles nsis  # Release + NSIS (milestone/release gate only)
```
```bash
# Cloud Linux cross-build to Windows MSVC (one-time prereqs: lld llvm nsis libayatana-appindicator3-dev)
export XWIN_CROSS_COMPILER=clang
export XWIN_CACHE_DIR=/home/antigravity/.cache/xwin-sysroot
cargo xwin clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo xwin build --release --target x86_64-pc-windows-msvc -p twinkle-core --example probe
npx --yes @tauri-apps/cli@2 build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
```

## Workspace Map
- `crates/twinkle-core/` — Hardware layer: `ddc.rs` (Dxva2 RAII), `capabilities.rs` (MCCS), `display_config.rs` (CCD/EDID/HDR SDR), `wmi_brightness.rs`, `gamma.rs`, `queue.rs`, `events.rs`, `examples/probe.rs`.
- `crates/twinkle-config/` — Persistence & automation: `lib.rs` (`AppConfig`, `UiStyle`), `store.rs` (atomic JSON + Portable Mode), `remap.rs`, `solar.rs`, `scheduler.rs`, `app_profiles.rs`, `cli.rs`, `autostart.rs`, `logging.rs`.
- `src-tauri/` — Tauri v2 desktop shell: `lib.rs`, `tray.rs`, `tray_icons.rs`, `theme.rs`, `brightness.rs`, `commands.rs`, `hotkeys.rs`, `osd.rs`, `cli.rs`, `i18n.rs`, `app.manifest`, `tauri.conf.json`, `capabilities/default.json`.
- `ui/` — React 18 + TS + Vite 6 frontend (`App.tsx`, `FlyoutPanel.tsx`, `MonitorSlider.tsx`, `SettingsPanel.tsx`, `Titlebar.tsx`, `OsdOverlay.tsx`, `styles.css`).
- `scripts/` — `generate-icons.mjs`, `minimum.vsconfig`, `setup-local-dev.ps1`, `sign-windows.ps1`.
- `.github/workflows/` — `build.yml` (native `windows-2022` CI + inline/SignPath signing), `publish-release.yml`.

## Progressive-Disclosure Docs (Read ONLY What Your Task Needs)
**Entry points**: [docs/00_INDEX.md](docs/00_INDEX.md) (Obsidian vault routing index) and [`docs/handover/LOCAL-HANDOVER.md`](docs/handover/LOCAL-HANDOVER.md) (current local status).
- **Progressive reading**: Check `docs/00_INDEX.md` first, inspect candidate docs' YAML Frontmatter (`summary` / `code_paths`) before reading bodies, and skip `status: archived` cards (`M0`–`M4`) unless tracing history.
- **Keep in sync**: Update the matching doc body, Frontmatter (`summary`, `updated`), `00_INDEX.md`, or `03-PITFALLS.md` only when architecture, contracts, CLI/config schema, or pitfalls change.
- [docs/07-LOCAL-WINDOWS-SETUP.md](docs/07-LOCAL-WINDOWS-SETUP.md) — Minimal MSVC + Rust + `rust-lld` + Dev Drive + AI disk hygiene (Option A).
- [docs/06-CODE-SIGNING.md](docs/06-CODE-SIGNING.md) — Azure Artifact Signing, PFX & SignPath Foundation OSS setup.
- [docs/03-PITFALLS.md](docs/03-PITFALLS.md) — Historical Windows 11 bugs & audited edge cases.
- [docs/01-ARCHITECTURE.md](docs/01-ARCHITECTURE.md) — Crate boundaries, thread model, IPC & event contracts.
- [docs/00-ROADMAP.md](docs/00-ROADMAP.md) / [docs/02-DECISIONS.md](docs/02-DECISIONS.md) / [docs/04-CHANGELOG.md](docs/04-CHANGELOG.md) — Roadmap, ADRs, and full changelog (do not bulk-read).

## Working Rules (Token & Disk Efficiency)
- **Token hygiene**: Do not read all `docs/` or `M0`–`M4` handover cards upfront; use `rg`/targeted file reads and follow the progressive-disclosure links above.
- **Tiered verification**: Iterate on `ui` (`tsc`/`build`) and `-p twinkle-config -p twinkle-core` before linking `src-tauri`; reserve `--release` (`lto = true`) for final verification.
- **Disk hygiene**: Keep one persistent `target/` directory; keep local speed overrides in user-level `%USERPROFILE%\.cargo\config.toml` (never weaken `[profile.release]` in `Cargo.toml`).
- Commit logical changes cleanly; keep `AGENTS.md` under 120 lines and push deep details into `docs/`.
