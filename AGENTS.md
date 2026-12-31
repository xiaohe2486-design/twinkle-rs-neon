# Twinkle RS (`twinkle-rs-neon`) — Agent Entry Guide

> **Goal (Route C · Tier 2)**: Achieve ~98% feature & UX parity with MIT-licensed [`xanderfrangos/twinkle-tray`](https://github.com/xanderfrangos/twinkle-tray) using **Rust + Tauri v2 + React/TS** for Windows 11 x64 (lightweight single-file < 10 MB, low idle RAM).

## Non-Negotiable Guardrails
1. **MSVC toolchain only (`x86_64-pc-windows-msvc`)** — never switch back to MinGW (`x86_64-pc-windows-gnu`), which crashes in `webview2-com` COM ABI on Windows.
2. **Keep `default = ["custom-protocol"]`** in `src-tauri/Cargo.toml` so `cargo build --release` always embeds `ui/dist`.
3. **Keep startup flyout show + 800 ms blur grace + log file** in `src-tauri/src/lib.rs` (prevents WebView2 focus jitter from hiding on launch; logs go to `%APPDATA%\twinkle-rs\twinkle-rs.log`).
4. **Keep `runs-on: windows-2022`**, `concurrency` (`cancel-in-progress: true`), and `Swatinem/rust-cache@v2` in `.github/workflows/build.yml`.
5. **Minimal dependencies** — do NOT add `ddc-winapi`, `ddc-hi`, `clap`, or heavy logging crates. Prefer `windows` crate + small pure-Rust modules.

## Exact Commands
```bash
# Icons & UI
node scripts/generate-icons.mjs
npm --prefix ui ci && npx --prefix ui tsc -p ui/tsconfig.json --noEmit && npm --prefix ui run build

# Linux host checks & unit tests (twinkle-config, twinkle-core)
cargo clippy -p twinkle-config -p twinkle-core --all-targets -- -D warnings
cargo test -p twinkle-config -p twinkle-core

# Cloud Windows MSVC checks & cross-build
# One-time host prereqs: lld llvm nsis libayatana-appindicator3-dev; cargo xwin cache windows-msvc-sysroot
export XWIN_CROSS_COMPILER=clang
export XWIN_CACHE_DIR=/home/antigravity/.cache/xwin-sysroot
cargo xwin clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo xwin build --release --target x86_64-pc-windows-msvc -p twinkle-core --example probe
npx --yes @tauri-apps/cli@2 build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
```

## Workspace Map
- `crates/twinkle-core/` — Hardware layer: `ddc.rs` (Dxva2 RAII), `capabilities.rs` (MCCS parser), `wmi_brightness.rs` (WMI laptop panels), `queue.rs` (debounced writer), `events.rs` (Win32 events/wheel), `examples/probe.rs` (CLI probe).
- `crates/twinkle-config/` — Persistence & automation: `store.rs` (atomic JSON), `scheduler.rs` (minute rules), `autostart.rs` (HKCU Run), `logging.rs` (`tracing` file subscriber + rotation).
- `src-tauri/` — Tauri v2 desktop shell: `lib.rs`, `tray.rs`, `commands.rs`, `hotkeys.rs`, `tauri.conf.json`, `capabilities/default.json`.
- `ui/` — React 18 + TS + Vite 6 frontend (`FlyoutPanel.tsx`, `MonitorSlider.tsx`, `SettingsPanel.tsx`, `styles.css`).
- `scripts/generate-icons.mjs` — Zero-dep PNG/ICO generator.
- `.github/workflows/build.yml` — Native `windows-2022` CI + NSIS packaging.

## Progressive-Disclosure Docs (Obsidian Vault)
**Read only the doc relevant to your current task** to conserve context tokens:
- [docs/00-ROADMAP.md](docs/00-ROADMAP.md) — Milestones M0–M4 & Twinkle Tray feature parity matrix.
- [docs/01-ARCHITECTURE.md](docs/01-ARCHITECTURE.md) — Crate boundaries, thread model, IPC & event contracts.
- [docs/02-DECISIONS.md](docs/02-DECISIONS.md) — ADRs (accepted & rejected crates/APIs).
- [docs/03-PITFALLS.md](docs/03-PITFALLS.md) — Historical bugs & audited Windows 11 edge cases.
- [docs/04-CHANGELOG.md](docs/04-CHANGELOG.md) — Version/milestone verification ledger.
- [docs/05-TOKEN-LEDGER.md](docs/05-TOKEN-LEDGER.md) — Per-milestone token usage ledger (estimated vs actual).
- `docs/handover/M*.md` — Per-milestone handover cards (latest first).

## Working Rules
- Verify before claiming done: run UI `tsc`/`build`, Linux tests, and Windows MSVC `clippy` + release build.
- Update `docs/00-ROADMAP.md`, `docs/04-CHANGELOG.md`, `docs/05-TOKEN-LEDGER.md`, and add `docs/handover/M{n}.md` at milestone completion.
- Commit logical changes cleanly and tag milestone completions (`v0.2.0-m{n}`).
- Keep `AGENTS.md` under 120 lines; push deep details into `docs/`.
