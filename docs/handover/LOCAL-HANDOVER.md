---
title: Local Agent Handover Card (v0.2.0)
type: handover
summary: 本地 Win11 接手状态卡片：云端基线与首次真机验证结果
code_paths:
  - docs/
  - scripts/setup-local-dev.ps1
tags: [handover, local, windows]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[07-LOCAL-WINDOWS-SETUP]] | [[03-PITFALLS]]

# Local Agent Handover Card (`v0.2.0` Post-M4: 1:1 Official UI + Signing)

Date: 2027-01-01 | Branch: `main` | Previous cloud commits: `d75a8d9`, `e8b1401`

## 1. Token-Saving Reading Order (Read Strictly On-Demand)
1. **`AGENTS.md`** (already loaded — universal guardrails, workspace map, commands).
2. **This card** (`docs/handover/LOCAL-HANDOVER.md`) — current state + local verification targets.
3. **`docs/07-LOCAL-WINDOWS-SETUP.md`** — only when setting up/troubleshooting the local Windows toolchain.
4. **Other `docs/*.md`** — read **only** the single doc matching your active task:
   - `docs/01-ARCHITECTURE.md` (crate boundaries, thread/IPC contracts)
   - `docs/03-PITFALLS.md` (historical Windows 11 bugs & non-negotiable guardrails)
   - `docs/06-CODE-SIGNING.md` (Azure Artifact Signing / PFX / SignPath Foundation)
   - Do **not** bulk-read `docs/handover/M0.md`–`M4.md` or `docs/04-CHANGELOG.md` unless tracing historical context.

## 2. Current Project State (What Cloud Already Completed & Verified)
All M0–M4 features plus two post-M4 upgrades are complete on `main` and verified via Linux unit tests + Windows MSVC cross-compilation:

- **Commit `d75a8d9` — 1:1 Official `xanderfrangos/twinkle-tray` UI Replica**:
  - `crates/twinkle-config/src/lib.rs`: added `UiStyle` (`System`, `#[default] Win10`, `Win11`), `PanelVcpFeatures` (all `false` by default), `use_acrylic` (`true` by default) with legacy config compatibility.
  - `src-tauri/src/theme.rs`: detects Win11 build (`CurrentBuildNumber >= 22000`), `ColorPrevalence`, full Explorer `AccentPalette` slots, DWM corner preference (`DWMWCP_DONOTROUND` vs `DWMWCP_ROUND`), and clean Acrylic/Mica clearing.
  - `src-tauri/src/tray.rs`: flush taskbar edge docking (`margin = 0`) emitting `taskbar-position`; flyout widths `356px` (Win10) / `380px` (Win11).
  - `src-tauri/src/lib.rs`, `commands.rs`, `osd.rs`, `i18n.rs`, `tauri.conf.json`, `capabilities/default.json`: frameless `1024×720` (`min 600×450`) Settings window with window control permissions; OSD sharp corners.
  - `ui/src/`: rewritten 1:1 Win10/Win11 styles (`App.tsx`, `Titlebar.tsx`, `SettingsOption.tsx`, `FlyoutPanel.tsx`, `MonitorSlider.tsx`, `SettingsPanel.tsx`, `OsdOverlay.tsx`, `styles.css`, `i18n.ts`).
- **Commit `e8b1401` — Public Release Code Signing & SignPath OSS Compliance**:
  - `LICENSE` (MIT), `src-tauri/app.manifest` (`asInvoker`, Common-Controls v6, Win10/11 GUID), `src-tauri/build.rs`, NSIS `installMode: "currentUser"` in `tauri.conf.json`.
  - `scripts/sign-windows.ps1` (Azure Artifact Signing + PFX + NSIS `*.tmp` uninstaller handling), `.github/workflows/build.yml` (inline signing + optional SignPath job), `.github/workflows/publish-release.yml`, `README.md` (`## Code signing policy`), `docs/06-CODE-SIGNING.md`.
- **Cloud Verification Baseline (All Passing)**:
  - `ui`: `tsc --noEmit` + `vite build` PASS (`234.68 kB` JS / `30.14 kB` CSS).
  - Unit tests: **55/55 PASS** (`twinkle-config` 29/29, `twinkle-core` 26/26).
  - Windows MSVC Clippy (`--workspace --all-targets -- -D warnings`): **0 warnings**.
  - MSVC release binaries: `twinkle-rs.exe` **6.22 MiB** (`< 10 MiB`), `probe.exe` **360.5 KiB**, `Twinkle RS_0.2.0_x64-setup.exe` **1.87 MiB**; pure UCRT imports (zero MinGW DLLs); embedded `ICON`, `VERSIONINFO`, `MANIFEST` verified.

## 3. Local Windows 11 Hardware Smoke-Test Checklist (First Real-PC Run)
Cloud Linux could not execute Win32/GUI/hardware APIs. Verify these on the physical Windows 11 machine after local setup:

1. **Startup & Flyout Docking**:
   - Launch `target\debug\twinkle-rs.exe`; verify flyout opens without immediate blur-hide (800 ms grace) and docks flush against the taskbar edge in default **Win10** style (`356px`, sharp corners, Acrylic).
   - Switch **UI Style** (`Win10` ↔ `Win11` ↔ `System`) and toggle **Acrylic**; verify live width (`356px` ↔ `380px`), DWM corners, and light/dark theme + accent sync.
2. **Settings Window**:
   - Open Settings (`1024×720` frameless custom titlebar); test drag, minimize, maximize/restore, close (verify WebView2 child process drops on close), and all 7 tabs.
3. **Display Hardware (`probe.exe` & Sliders)**:
   - Run `target\debug\examples\probe.exe --verbose` (or `--release`) to confirm DDC/CI external monitors and/or WMI laptop panels, EDID names, capabilities, and HDR SDR white-level.
   - Drag sliders, test Link All, hotkeys, taskbar wheel scroll, and OSD overlay.
4. **CLI & Portable Mode**:
   - Test `twinkle-rs.exe --List` stdout via `AttachConsole` and `--Set` / `--Offset` forwarding when already running.
   - Check `%APPDATA%\twinkle-rs\twinkle-rs.log` for unexpected warnings/errors.

> [!NOTE] Local Windows 11 Update (2027-01-02)
> Local minimal MSVC setup (`setup-local-dev.ps1 -UseCnMirror -SkipNode` + user-level `rsproxy-sparse`) and the initial physical Windows 11 smoke test are **complete**. Discovered P0–P2 issues (B12–B18) were fixed in commit `72ea08e` and verified via Tier 1–4 builds (**56/56** unit tests, **0** Clippy warnings) plus live regression; see [[03-PITFALLS]] and [[04-CHANGELOG]].

## 4. Non-Negotiable Reminders for Local Edits
- **Never** switch to `x86_64-pc-windows-gnu` (MinGW crashes `webview2-com`).
- **Never** remove `default = ["custom-protocol"]` in `src-tauri/Cargo.toml` or relax `[profile.release]` in `Cargo.toml`; keep local speed settings exclusively in user-level `%USERPROFILE%\.cargo\config.toml`.
- **Keep `target\` single and persistent** — do not spawn multiple worktrees with duplicate `target\` directories.
- Run **tiered checks** (`ui` → `twinkle-config`/`twinkle-core` → `cargo clippy --workspace` → `cargo build -p twinkle-rs`) before reporting done.
