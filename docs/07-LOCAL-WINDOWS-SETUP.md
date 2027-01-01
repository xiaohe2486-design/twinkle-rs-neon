---
title: Local Windows 11 Minimal-Disk & Fast-Build Setup (Option A)
type: workflow
summary: 本地 Win11 最小化 MSVC 环境、rust-lld 提速与分层验证流程
code_paths:
  - scripts/setup-local-dev.ps1
  - scripts/minimum.vsconfig
tags: [setup, windows, msvc, cargo]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[LOCAL-HANDOVER]] | [[03-PITFALLS]]

# Local Windows 11 Minimal-Disk & Fast-Build Setup (Option A)

This guide sets up a **minimal-disk, fast-rebuild, AI-agent-friendly** native Windows 11 build environment for `twinkle-rs-neon` using **official MSVC Build Tools** (never MinGW — see `docs/03-PITFALLS.md`).

## Quick Start (One Command)

Run a read-only pre-flight check first, then run the setup script from an **Administrator PowerShell** in the repo root:

```powershell
# 1. Inspect what is already installed (no changes)
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/setup-local-dev.ps1 -CheckOnly

# 2. Install/configure missing pieces (optional: -VsInstallPath D:\DevTools\VSBuildTools, -UseCnMirror)
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/setup-local-dev.ps1
```

If you only have Windows PowerShell 5.1 (`powershell.exe` instead of `pwsh`), replace `pwsh` with `powershell`.

---

## What Option A Installs & Why (Evidence-Backed)

| Layer | Official Configuration | Why It Saves Disk & Time |
| --- | --- | --- |
| **MSVC Build Tools** | `scripts/minimum.vsconfig` (`VC.CoreBuildTools`, `VC.Tools.x86.x64`, `Windows11SDK.26100`), **no** `--includeRecommended` | Avoids 7–20 GB full VS/C++ workload bloat; download payload is ~1.4 GB. Note: `C:\Program Files (x86)\Windows Kits\10` shared SDK still uses ~1–2 GB on `C:`. |
| **Rust Toolchain** | `rustup-init.exe -y --default-host x86_64-pc-windows-msvc --default-toolchain stable --profile minimal --component clippy` | Skips `rust-docs` (~700 MB / 65,000 uncompressed files on Windows). |
| **User Cargo Config** | `%USERPROFILE%\.cargo\config.toml` (below) | Measured on a Windows 11 12-crate Rust + Tauri workspace: **-33%** cold test build, **-46%** core crate rebuild, **-45%** `target/` size (`6.4 GB → 3.5 GB`). Never modifies repo `Cargo.toml` or CI release size. |
| **Frontend (`ui/`)** | Node.js LTS + `npm` | `ui/node_modules` is only **~69 MB** and CI runs `npm ci` against `ui/package-lock.json`. |

### User-Level `%USERPROFILE%\.cargo\config.toml`

Do **not** edit `Cargo.toml`'s `[profile.release]` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true` keeps `twinkle-rs.exe` under 10 MB for releases). Put local speed settings in your user config:

```toml
[target.x86_64-pc-windows-msvc]
linker = "rust-lld.exe"

[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
debug = false
```

- Panic backtraces retain file & line numbers. Only re-enable full debug info temporarily when stepping through local variables in a debugger.

---

## Optional OS-Level Speed & Disk Hygiene

1. **Windows 11 Dev Drive (Recommended over Defender exclusions)**:
   - Create a dynamically expanding VHDX Dev Drive (ReFS, minimum 50 GB logical size; physical disk grows only as files are written) on Windows 11 `22621.2338+`.
   - Keep MSVC/Rust binaries on `C:`; move the repo, `CARGO_HOME`, and `CARGO_TARGET_DIR` onto the Dev Drive to get Microsoft Defender **Performance Mode** (async scan) and ReFS Block Cloning without disabling security.
2. **Power Plan**: On hybrid Intel/modern laptops, `powercfg /setactive SCHEME_MIN` prevents background terminal/AI builds from being scheduled onto efficiency cores.
3. **AI Agent Disk-Explosion Prevention**:
   - **Single persistent `target\` beats `sccache`** when iterating in one repo (`sccache` requires `CARGO_INCREMENTAL=0` and does not cache incremental Rust builds).
   - **Never leave stale Git worktrees with separate `target\` folders**. On Windows, unlink any junctions with `cmd /c rmdir <junction>` before `git worktree remove`.
   - Periodically prune stale build artifacts without wiping active incremental cache:
     ```powershell
     cargo install cargo-sweep
     cargo sweep --time 14
     cargo sweep --installed
     ```

---

## Tiered AI Verification Loop (Fastest Feedback)

Run checks from cheapest to most expensive — avoid running full `--release` (`lto = true`) during iterative edits:

```powershell
# Tier 1: Frontend only (~2s)
npx --prefix ui tsc -p ui/tsconfig.json --noEmit && npm --prefix ui run build

# Tier 2: Pure Rust core/config crates (skips Tauri/WebView2 link)
cargo clippy -p twinkle-config -p twinkle-core --all-targets -- -D warnings
cargo test -p twinkle-config -p twinkle-core

# Tier 3: Full workspace type/lint check (no final link)
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Tier 4: Fast local GUI test binary (uses user dev profile + rust-lld)
cargo build -p twinkle-rs
# Run: .\target\debug\twinkle-rs.exe

# Tier 5: Final release + NSIS bundle (milestone / release gate only)
cargo build --release -p twinkle-core --example probe
npx --yes @tauri-apps/cli@2 build --bundles nsis
```

> Note: `src-tauri/Cargo.toml` sets `default = ["custom-protocol"]`, so `target\debug\twinkle-rs.exe` embeds the latest `ui\dist` built in Tier 1. Whenever you modify `ui/src/`, re-run `npm --prefix ui run build` before `cargo build -p twinkle-rs` (or run `npx --prefix ui vite` + `cargo tauri dev` for HMR).
