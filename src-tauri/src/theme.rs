//! Windows 10/11 system theme, UI style, Accent palette derivation, DWM corner preference,
//! and Acrylic/Mica backdrop sync matching official Twinkle Tray.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use twinkle_config::{ThemeMode, UiStyle};

use crate::i18n;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemThemeInfo {
    pub effective_theme: String,
    pub effective_ui_style: String,
    pub os_is_win11: bool,
    pub system_is_light: bool,
    pub taskbar_is_light: bool,
    pub transparency_enabled: bool,
    pub use_acrylic: bool,
    pub colored_taskbar: bool,
    pub accent: String,
    pub accent_hover: String,
    pub accent_rgb: String,
    pub accent_fg: String,
    pub accent_light: String,
    pub accent_medium: String,
    pub accent_dark: String,
    pub accent_light1: String,
    pub accent_light2: String,
    pub accent_light3: String,
    pub accent_dark1: String,
    pub accent_dark2: String,
    pub accent_dark3: String,
    pub system_locale: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    fn to_csv(self) -> String {
        format!("{}, {}, {}", self.r, self.g, self.b)
    }

    fn fg_for_contrast(self) -> &'static str {
        let luma = 0.299 * f64::from(self.r)
            + 0.587 * f64::from(self.g)
            + 0.114 * f64::from(self.b);
        if luma > 150.0 {
            "#111111"
        } else {
            "#ffffff"
        }
    }

    fn mix(self, target: Rgb, ratio: f64) -> Rgb {
        let t = ratio.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| -> u8 {
            (f64::from(a) + (f64::from(b) - f64::from(a)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgb {
            r: ch(self.r, target.r),
            g: ch(self.g, target.g),
            b: ch(self.b, target.b),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AccentPalette {
    base: Rgb,
    hover: Rgb,
    light: Rgb,
    medium: Rgb,
    dark: Rgb,
    light1: Rgb,
    light2: Rgb,
    light3: Rgb,
    dark1: Rgb,
    dark2: Rgb,
    dark3: Rgb,
}

/// Resolves the effective UI style (`"win10"` or `"win11"`).
pub fn resolve_ui_style(style: UiStyle, os_is_win11: bool) -> &'static str {
    match style {
        UiStyle::System => {
            if os_is_win11 {
                "win11"
            } else {
                "win10"
            }
        }
        UiStyle::Win10 => "win10",
        UiStyle::Win11 => "win11",
    }
}

#[allow(clippy::too_many_arguments)]
fn build_theme_info(
    mode: ThemeMode,
    ui_style: UiStyle,
    os_is_win11: bool,
    system_is_light: bool,
    taskbar_is_light: bool,
    transparency_enabled: bool,
    use_acrylic: bool,
    colored_taskbar: bool,
    palette: AccentPalette,
) -> SystemThemeInfo {
    let effective_is_light = match mode {
        ThemeMode::System => system_is_light,
        ThemeMode::Light => true,
        ThemeMode::Dark => false,
    };
    let effective_ui_style = resolve_ui_style(ui_style, os_is_win11);
    SystemThemeInfo {
        effective_theme: if effective_is_light {
            "light".to_string()
        } else {
            "dark".to_string()
        },
        effective_ui_style: effective_ui_style.to_string(),
        os_is_win11,
        system_is_light,
        taskbar_is_light,
        transparency_enabled,
        use_acrylic,
        colored_taskbar,
        accent: palette.base.to_hex(),
        accent_hover: palette.hover.to_hex(),
        accent_rgb: palette.base.to_csv(),
        accent_fg: palette.base.fg_for_contrast().to_string(),
        accent_light: palette.light.to_hex(),
        accent_medium: palette.medium.to_hex(),
        accent_dark: palette.dark.to_hex(),
        accent_light1: palette.light1.to_hex(),
        accent_light2: palette.light2.to_hex(),
        accent_light3: palette.light3.to_hex(),
        accent_dark1: palette.dark1.to_hex(),
        accent_dark2: palette.dark2.to_hex(),
        accent_dark3: palette.dark3.to_hex(),
        system_locale: i18n::as_tag(i18n::detect_system_locale()).to_string(),
    }
}

fn default_base_accent() -> Rgb {
    Rgb {
        r: 0x00,
        g: 0x78,
        b: 0xd4,
    }
}

fn derive_accent_palette(
    effective_is_light: bool,
    raw_palette: Option<&[u8]>,
    base_color: Option<Rgb>,
) -> AccentPalette {
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    let black = Rgb { r: 0, g: 0, b: 0 };

    if let Some(bytes) = raw_palette {
        if bytes.len() >= 28 {
            let entry = |idx: usize| -> Rgb {
                let off = idx * 4;
                Rgb {
                    r: bytes[off],
                    g: bytes[off + 1],
                    b: bytes[off + 2],
                }
            };
            // Explorer AccentPalette stores 8 RGBA slots:
            // 0=Light3, 1=Light2, 2=Light1, 3=Base, 4=Dark1, 5=Dark2, 6=Dark3.
            let light3 = entry(0);
            let light2 = entry(1);
            let light1 = entry(2);
            let base_slot = entry(3);
            let dark1 = entry(4);
            let dark2 = entry(5);
            let dark3 = entry(6);
            let base = base_color.unwrap_or(base_slot);
            let hover = if effective_is_light { dark2 } else { light3 };
            return AccentPalette {
                base: if effective_is_light { dark1 } else { base },
                hover,
                light: light2,
                medium: base_slot,
                dark: dark2,
                light1,
                light2,
                light3,
                dark1,
                dark2,
                dark3,
            };
        }
    }

    let seed = base_color.unwrap_or_else(default_base_accent);
    let light1 = seed.mix(white, 0.22);
    let light2 = seed.mix(white, 0.42);
    let light3 = seed.mix(white, 0.56);
    let dark1 = seed.mix(black, 0.14);
    let dark2 = seed.mix(black, 0.28);
    let dark3 = seed.mix(black, 0.44);
    let base = if effective_is_light { dark1 } else { seed };
    let hover = if effective_is_light { dark2 } else { light3 };

    AccentPalette {
        base,
        hover,
        light: light2,
        medium: seed,
        dark: dark2,
        light1,
        light2,
        light3,
        dark1,
        dark2,
        dark3,
    }
}

#[cfg(windows)]
fn read_reg_dword(
    root: windows::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<u32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_DWORD, REG_VALUE_TYPE,
    };

    let key_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut hkey = HKEY::default();

    // SAFETY: Null-terminated UTF-16 strings and valid output pointers.
    let opened =
        unsafe { RegOpenKeyExW(root, PCWSTR(key_w.as_ptr()), 0, KEY_READ, &mut hkey) };
    if opened.is_err() {
        return None;
    }

    let mut value_type = REG_VALUE_TYPE::default();
    let mut data = 0u32;
    let mut data_len = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut value_type),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if status.is_ok() && value_type == REG_DWORD && data_len as usize >= std::mem::size_of::<u32>()
    {
        Some(data)
    } else {
        None
    }
}

#[cfg(windows)]
fn read_reg_string(
    root: windows::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_SZ, REG_VALUE_TYPE,
    };

    let key_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut hkey = HKEY::default();

    // SAFETY: Null-terminated UTF-16 strings and valid output pointers.
    let opened =
        unsafe { RegOpenKeyExW(root, PCWSTR(key_w.as_ptr()), 0, KEY_READ, &mut hkey) };
    if opened.is_err() {
        return None;
    }

    let mut value_type = REG_VALUE_TYPE::default();
    let mut buf = vec![0u16; 64];
    let mut data_len = (buf.len() * std::mem::size_of::<u16>()) as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut value_type),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if status.is_ok() && value_type == REG_SZ {
        let u16_len = (data_len as usize) / std::mem::size_of::<u16>();
        let slice = &buf[..u16_len.min(buf.len())];
        let trimmed = slice.iter().copied().take_while(|&c| c != 0).collect::<Vec<_>>();
        Some(String::from_utf16_lossy(&trimmed))
    } else {
        None
    }
}

#[cfg(windows)]
fn read_hkcu_binary(subkey: &str, value_name: &str) -> Option<Vec<u8>> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_BINARY, REG_VALUE_TYPE,
    };

    let key_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut hkey = HKEY::default();

    // SAFETY: Null-terminated UTF-16 strings and valid output buffer.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if opened.is_err() {
        return None;
    }

    let mut value_type = REG_VALUE_TYPE::default();
    let mut buf = vec![0u8; 64];
    let mut data_len = buf.len() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut value_type),
            Some(buf.as_mut_ptr()),
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if status.is_ok() && value_type == REG_BINARY {
        buf.truncate(data_len as usize);
        Some(buf)
    } else {
        None
    }
}

#[cfg(windows)]
fn abgr_to_rgb(abgr: u32) -> Rgb {
    Rgb {
        r: (abgr & 0xFF) as u8,
        g: ((abgr >> 8) & 0xFF) as u8,
        b: ((abgr >> 16) & 0xFF) as u8,
    }
}

#[cfg(windows)]
pub fn detect_os_is_win11() -> bool {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    const NT_CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    read_reg_string(HKEY_LOCAL_MACHINE, NT_CV, "CurrentBuildNumber")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .is_some_and(|build| build >= 22000)
}

#[cfg(not(windows))]
pub fn detect_os_is_win11() -> bool {
    false
}

/// Resolves the effective app theme, UI style, taskbar flags, transparency, and Accent palette.
pub fn resolve_system_theme(
    mode: ThemeMode,
    ui_style: UiStyle,
    use_acrylic: bool,
) -> SystemThemeInfo {
    let os_is_win11 = detect_os_is_win11();
    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::HKEY_CURRENT_USER;

        const PERSONALIZE: &str =
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        const DWM_KEY: &str = r"Software\Microsoft\Windows\DWM";
        const ACCENT_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

        let apps_use_light =
            read_reg_dword(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme").unwrap_or(0) != 0;
        let system_uses_light =
            read_reg_dword(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme").unwrap_or(0)
                != 0;
        let transparency_enabled =
            read_reg_dword(HKEY_CURRENT_USER, PERSONALIZE, "EnableTransparency").unwrap_or(1) != 0;
        let colored_taskbar =
            read_reg_dword(HKEY_CURRENT_USER, PERSONALIZE, "ColorPrevalence").unwrap_or(0) != 0;

        let effective_is_light = match mode {
            ThemeMode::System => apps_use_light,
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
        };

        let raw_palette = read_hkcu_binary(ACCENT_KEY, "AccentPalette");
        let base_abgr = read_reg_dword(HKEY_CURRENT_USER, DWM_KEY, "AccentColor")
            .or_else(|| read_reg_dword(HKEY_CURRENT_USER, ACCENT_KEY, "AccentColorMenu"));
        let base_rgb = base_abgr.map(abgr_to_rgb);
        let palette = derive_accent_palette(effective_is_light, raw_palette.as_deref(), base_rgb);

        build_theme_info(
            mode,
            ui_style,
            os_is_win11,
            apps_use_light,
            system_uses_light,
            transparency_enabled,
            use_acrylic,
            colored_taskbar,
            palette,
        )
    }
    #[cfg(not(windows))]
    {
        let effective_is_light = matches!(mode, ThemeMode::Light);
        let palette = derive_accent_palette(effective_is_light, None, None);
        build_theme_info(
            mode,
            ui_style,
            os_is_win11,
            false,
            false,
            true,
            use_acrylic,
            false,
            palette,
        )
    }
}

/// Applies native window theme, DWM corner preference, and Acrylic/Mica backdrop across windows.
pub fn apply_window_theme(
    app: &AppHandle,
    mode: ThemeMode,
    ui_style: UiStyle,
    use_acrylic: bool,
) -> SystemThemeInfo {
    let info = resolve_system_theme(mode, ui_style, use_acrylic);
    let info_main = info.clone();
    let app_main = app.clone();

    let _ = app.run_on_main_thread(move || {
        let tauri_theme = if info_main.effective_theme == "light" {
            tauri::Theme::Light
        } else {
            tauri::Theme::Dark
        };

        for label in ["main", "settings", "osd"] {
            if let Some(win) = app_main.get_webview_window(label) {
                let _ = win.set_theme(Some(tauri_theme));
                #[cfg(windows)]
                apply_windows_backdrop(&win, label, &info_main);
            }
        }
    });

    let _ = app.emit("system-theme-updated", &info);
    info
}

#[cfg(windows)]
pub fn apply_dwm_corner_preference(win: &tauri::WebviewWindow, round: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWM_WINDOW_CORNER_PREFERENCE,
    };

    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let pref: DWM_WINDOW_CORNER_PREFERENCE = if round {
        DWMWCP_ROUND
    } else {
        DWMWCP_DONOTROUND
    };
    // SAFETY: `win.hwnd()` returns a valid HWND owned by this window; `pref` is a valid enum value.
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(raw_hwnd.0),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

#[cfg(windows)]
fn apply_windows_backdrop(win: &tauri::WebviewWindow, label: &str, info: &SystemThemeInfo) {
    use tauri::window::{Color, Effect, EffectsBuilder};

    let is_light = info.effective_theme == "light";
    let is_win11_style = info.effective_ui_style == "win11";

    match label {
        "main" => {
            // Keep main HWND unrounded so Win10 has crisp 90° edges and Win11 draws its
            // exact 8px CSS border-radius + drop-shadow inside the transparent 12px frame.
            apply_dwm_corner_preference(win, false);
            if !is_win11_style && info.transparency_enabled && info.use_acrylic {
                let tint = if is_light {
                    Color(228, 228, 228, 214)
                } else {
                    Color(31, 31, 31, 204)
                };
                let acrylic = EffectsBuilder::new()
                    .effect(Effect::Acrylic)
                    .color(tint)
                    .build();
                let _ = win.set_effects(acrylic);
            } else {
                let _ = win.set_effects(None);
            }
        }
        "settings" => {
            apply_dwm_corner_preference(win, is_win11_style);
            if is_win11_style && info.transparency_enabled && info.use_acrylic && info.os_is_win11 {
                let mica = EffectsBuilder::new().effect(Effect::Mica).build();
                let _ = win.set_effects(mica);
            } else {
                let _ = win.set_effects(None);
            }
        }
        "osd" => {
            apply_dwm_corner_preference(win, false);
            let _ = win.set_effects(None);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_foreground_picks_readable_ink() {
        assert_eq!(
            Rgb {
                r: 0x60,
                g: 0xcd,
                b: 0xff
            }
            .fg_for_contrast(),
            "#111111"
        );
        assert_eq!(
            Rgb {
                r: 0x00,
                g: 0x67,
                b: 0xc0
            }
            .fg_for_contrast(),
            "#ffffff"
        );
    }

    #[test]
    fn resolve_ui_style_matches_override_and_os() {
        assert_eq!(resolve_ui_style(UiStyle::Win10, true), "win10");
        assert_eq!(resolve_ui_style(UiStyle::Win11, false), "win11");
        assert_eq!(resolve_ui_style(UiStyle::System, true), "win11");
        assert_eq!(resolve_ui_style(UiStyle::System, false), "win10");
    }

    #[test]
    fn derive_accent_palette_extracts_explorer_slots() {
        let mut raw = [0u8; 32];
        raw[0..3].copy_from_slice(&[0xaa, 0xbb, 0xcc]); // slot 0: Light3
        raw[4..7].copy_from_slice(&[0x77, 0x88, 0x99]); // slot 1: Light2
        raw[8..11].copy_from_slice(&[0x55, 0x66, 0x77]); // slot 2: Light1
        raw[12..15].copy_from_slice(&[0x00, 0x78, 0xd4]); // slot 3: Base
        raw[16..19].copy_from_slice(&[0x11, 0x22, 0x33]); // slot 4: Dark1
        raw[20..23].copy_from_slice(&[0x01, 0x02, 0x03]); // slot 5: Dark2
        raw[24..27].copy_from_slice(&[0x04, 0x05, 0x06]); // slot 6: Dark3

        let dark = derive_accent_palette(false, Some(&raw), None);
        assert_eq!(dark.base.to_hex(), "#0078d4");
        assert_eq!(dark.hover.to_hex(), "#aabbcc");
        assert_eq!(dark.light2.to_hex(), "#778899");
        assert_eq!(dark.light1.to_hex(), "#556677");
        assert_eq!(dark.dark1.to_hex(), "#112233");
        assert_eq!(dark.dark2.to_hex(), "#010203");
        assert_eq!(dark.dark3.to_hex(), "#040506");

        let light = derive_accent_palette(true, Some(&raw), None);
        assert_eq!(light.base.to_hex(), "#112233");
        assert_eq!(light.hover.to_hex(), "#010203");
    }
}
