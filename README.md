# twinkle-rs

A lightweight, high-performance **Rust + Tauri v2** 1:1 reimplementation of Twinkle Tray for Windows 10/11.

## Features
- **External DDC/CI & Internal WMI Displays**: Safe RAII `Dxva2` wrapper with unique hardware IDs (`EnumDisplayDevicesW`) + `WmiMonitorBrightness` for laptop panels.
- **Zero-Lag Debounced Queue**: Per-monitor latest-value coalescing (60ms default) prevents UI lag and DDC/CI command replay.
- **Full VCP Controls**: Brightness (`0x10`), Contrast (`0x12`), Input Source (`0x60`), Volume (`0x62`), Power Mode (`0xD6`).
- **Windows 11 Fluent Flyout**: Translucent Acrylic/Mica popup positioned above the system tray, dark/light theme sync, blur-to-hide, Link All displays.
- **Automation & Ergonomics**: Global hotkeys, taskbar scroll-wheel dimming (`WH_MOUSE_LL`), time-of-day brightness schedules, idle dimming (`GetLastInputInfo`), display hot-plug/wake auto-reconnect, and HKCU autostart.

## Cloud Build (GitHub Actions)
Push this repository to GitHub (`main` branch) to automatically trigger `.github/workflows/build.yml` on `windows-latest`.
Once green, download **`twinkle-rs-windows-x64`** from the Actions run Artifacts:
- `twinkle-rs.exe`: Portable single-file Windows 64-bit executable (< 10 MB)
- `Twinkle RS_0.1.0_x64-setup.exe`: NSIS installer
- `probe.exe`: Standalone CLI hardware diagnostic tool
