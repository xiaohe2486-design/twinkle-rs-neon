//! Windows 11 system theme, transparency, Accent color reading, and Acrylic/Mica tint sync.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use twinkle_config::ThemeMode;

use crate::i18n;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemThemeInfo {
    pub effective_theme: String,
    pub system_is_light: bool,
    pub taskbar_is_light: bool,
    pub transparency_enabled: bool,
    pub accent: String,
    pub accent_hover: String,
    pub accent_rgb: String,
    pub accent_fg: String,
    pub system_locale: String,
}

#[derive(Debug, Clone, Copy)]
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

fn build_theme_info(
    mode: ThemeMode,
    system_is_light: bool,
    taskbar_is_light: bool,
    transparency_enabled: bool,
    accent: Rgb,
    accent_hover: Rgb,
) -> SystemThemeInfo {
    let effective_is_light = match mode {
        ThemeMode::System => system_is_light,
        ThemeMode::Light => true,
        ThemeMode::Dark => false,
    };
    SystemThemeInfo {
        effective_theme: if effective_is_light {
            "light".to_string()
        } else {
            "dark".to_string()
        },
        system_is_light,
        taskbar_is_light,
        transparency_enabled,
        accent: accent.to_hex(),
        accent_hover: accent_hover.to_hex(),
        accent_rgb: accent.to_csv(),
        accent_fg: accent.fg_for_contrast().to_string(),
        system_locale: i18n::as_tag(i18n::detect_system_locale()).to_string(),
    }
}

fn default_accent_pair(effective_is_light: bool) -> (Rgb, Rgb) {
    if effective_is_light {
        (
            Rgb {
                r: 0x00,
                g: 0x67,
                b: 0xc0,
            },
            Rgb {
                r: 0x00,
                g: 0x5a,
                b: 0x9e,
            },
        )
    } else {
        (
            Rgb {
                r: 0x60,
                g: 0xcd,
                b: 0xff,
            },
            Rgb {
                r: 0x7a,
                g: 0xd6,
                b: 0xff,
            },
        )
    }
}

fn derive_accent_pair(
    effective_is_light: bool,
    palette: Option<&[u8]>,
    base_color: Option<Rgb>,
) -> (Rgb, Rgb) {
    if let Some(bytes) = palette {
        if bytes.len() >= 32 {
            let entry = |idx: usize| -> Rgb {
                let off = idx * 4;
                Rgb {
                    r: bytes[off],
                    g: bytes[off + 1],
                    b: bytes[off + 2],
                }
            };
            // Explorer AccentPalette stores 8 RGBA slots: 0=Light3, 1=Light2, 4=Dark1, 5=Dark2.
            return if effective_is_light {
                (entry(4), entry(5))
            } else {
                (entry(1), entry(0))
            };
        }
    }

    if let Some(base) = base_color {
        let white = Rgb {
            r: 255,
            g: 255,
            b: 255,
        };
        let black = Rgb { r: 0, g: 0, b: 0 };
        return if effective_is_light {
            (base.mix(black, 0.12), base.mix(black, 0.24))
        } else {
            (base.mix(white, 0.36), base.mix(white, 0.48))
        };
    }

    default_accent_pair(effective_is_light)
}

#[cfg(windows)]
fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
        REG_VALUE_TYPE,
    };

    let key_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut hkey = HKEY::default();

    // SAFETY: Null-terminated UTF-16 strings and valid output pointers.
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

/// Resolves the effective app theme, taskbar light/dark flag, transparency preference, and Accent palette.
pub fn resolve_system_theme(mode: ThemeMode) -> SystemThemeInfo {
    #[cfg(windows)]
    {
        const PERSONALIZE: &str =
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        const DWM_KEY: &str = r"Software\Microsoft\Windows\DWM";
        const ACCENT_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

        let apps_use_light = read_hkcu_dword(PERSONALIZE, "AppsUseLightTheme").unwrap_or(0) != 0;
        let system_uses_light =
            read_hkcu_dword(PERSONALIZE, "SystemUsesLightTheme").unwrap_or(0) != 0;
        let transparency_enabled =
            read_hkcu_dword(PERSONALIZE, "EnableTransparency").unwrap_or(1) != 0;

        let effective_is_light = match mode {
            ThemeMode::System => apps_use_light,
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
        };

        let palette = read_hkcu_binary(ACCENT_KEY, "AccentPalette");
        let base_abgr = read_hkcu_dword(DWM_KEY, "AccentColor")
            .or_else(|| read_hkcu_dword(ACCENT_KEY, "AccentColorMenu"));
        let base_rgb = base_abgr.map(abgr_to_rgb).or(Some(Rgb {
            r: 0x00,
            g: 0x78,
            b: 0xd4,
        }));
        let (accent, accent_hover) =
            derive_accent_pair(effective_is_light, palette.as_deref(), base_rgb);

        build_theme_info(
            mode,
            apps_use_light,
            system_uses_light,
            transparency_enabled,
            accent,
            accent_hover,
        )
    }
    #[cfg(not(windows))]
    {
        let effective_is_light = matches!(mode, ThemeMode::Light);
        let (accent, accent_hover) = derive_accent_pair(effective_is_light, None, None);
        build_theme_info(mode, false, false, true, accent, accent_hover)
    }
}

/// Applies native window theme + Acrylic/Mica tint across existing windows and emits `system-theme-updated`.
pub fn apply_window_theme(app: &AppHandle, mode: ThemeMode) -> SystemThemeInfo {
    let info = resolve_system_theme(mode);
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
fn apply_windows_backdrop(win: &tauri::WebviewWindow, label: &str, info: &SystemThemeInfo) {
    use tauri::window::{Color, Effect, EffectsBuilder};

    let is_light = info.effective_theme == "light";
    match label {
        "main" => {
            let tint = if is_light {
                Color(
                    243,
                    243,
                    243,
                    if info.transparency_enabled { 216 } else { 250 },
                )
            } else {
                Color(
                    28,
                    28,
                    28,
                    if info.transparency_enabled { 202 } else { 250 },
                )
            };
            let acrylic = EffectsBuilder::new()
                .effect(Effect::Acrylic)
                .color(tint)
                .build();
            if win.set_effects(acrylic).is_err() {
                let mica = EffectsBuilder::new().effect(Effect::Mica).build();
                let _ = win.set_effects(mica);
            }
        }
        "settings" => {
            let mica = EffectsBuilder::new().effect(Effect::Mica).build();
            let _ = win.set_effects(mica);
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
    fn derive_accent_pair_uses_palette_indices_for_dark_and_light() {
        let mut palette = [0u8; 32];
        // slot 0 (Light3 / dark hover)
        palette[0..3].copy_from_slice(&[0xaa, 0xbb, 0xcc]);
        // slot 1 (Light2 / dark accent)
        palette[4..7].copy_from_slice(&[0x77, 0x88, 0x99]);
        // slot 4 (Dark1 / light accent)
        palette[16..19].copy_from_slice(&[0x11, 0x22, 0x33]);
        // slot 5 (Dark2 / light hover)
        palette[20..23].copy_from_slice(&[0x01, 0x02, 0x03]);

        let (da, dh) = derive_accent_pair(false, Some(&palette), None);
        assert_eq!(da.to_hex(), "#778899");
        assert_eq!(dh.to_hex(), "#aabbcc");

        let (la, lh) = derive_accent_pair(true, Some(&palette), None);
        assert_eq!(la.to_hex(), "#112233");
        assert_eq!(lh.to_hex(), "#010203");
    }
}
