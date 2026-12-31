# Twinkle RS

A lightweight, high-performance **Rust + Tauri v2** reimplementation of [`xanderfrangos/twinkle-tray`](https://github.com/xanderfrangos/twinkle-tray) for Windows 10/11 x64.

## Features
- **1:1 Official Twinkle Tray UI**: Defaults to the classic **Windows 10** flat acrylic tray panel and frameless sidebar Settings window; includes a live **Windows UI Style** switcher (`Windows 10` / `Windows 11` / `System default`) with Acrylic/Mica blur sync and Explorer AccentPalette integration.
- **External DDC/CI & Internal WMI Displays**: Safe RAII `Dxva2` wrapper with `QueryDisplayConfig` EDID names, stable device-path IDs, MCCS capabilities parsing, HDR SDR white-level slider, and optional Gamma fallback.
- **Zero-Lag Per-Monitor Queue**: Isolated per-monitor worker threads with latest-value coalescing and EEPROM write deduplication.
- **Full VCP Controls & Curves**: Brightness (`0x10`), Contrast (`0x12`), Input Source (`0x60`), Volume (`0x62`), Power Mode (`0xD6`), custom VCP codes, and multi-point calibration curves.
- **Automation & Ergonomics**: Global hotkeys with focusless fullscreen-aware OSD, taskbar scroll-wheel dimming (`WH_MOUSE_LL`), NOAA sunrise/sunset schedules with smooth fade, per-app profiles, idle dimming, single-instance CLI parity, portable mode, and bilingual `en-US` / `zh-CN` UI.

## Cloud Build (GitHub Actions)
Push to `main` (or tag `v*`) to trigger `.github/workflows/build.yml` on `windows-2022`.
Download **`twinkle-rs-windows-x64`** (or **`twinkle-rs-windows-x64-signed`** when signing is enabled) from the Actions run artifacts:
- `twinkle-rs.exe`: Portable single-file Windows 64-bit executable (< 10 MB)
- `Twinkle RS_0.2.0_x64-setup.exe`: Per-user NSIS installer (`currentUser`, no UAC prompt)
- `probe.exe`: Standalone CLI hardware diagnostic tool

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) (when SignPath OSS signing is enabled for public releases).

- **Committers and reviewers**: [xiaohe2486-design](https://github.com/xiaohe2486-design)
- **Approvers**: [xiaohe2486-design](https://github.com/xiaohe2486-design)
- **Privacy policy**: This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

For signing setup steps (SignPath Foundation free OSS, Azure Artifact Signing, or PFX certificate), see [docs/06-CODE-SIGNING.md](docs/06-CODE-SIGNING.md).

## License

Licensed under the [MIT License](LICENSE).
