//! Native-side localization (`en-US` / `zh-CN`) for tray menus, window titles, and OSD notices.

use twinkle_config::LanguageMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    EnUs,
    ZhCn,
}

/// Detects the current OS user locale, mapping Chinese locales to `zh-CN` and others to `en-US`.
pub fn detect_system_locale() -> Locale {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;

        let mut buf = [0u16; 85];
        // SAFETY: `buf` is a writable UTF-16 slice passed with its exact element count.
        let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            if tag.to_ascii_lowercase().starts_with("zh") {
                return Locale::ZhCn;
            }
        }
        Locale::EnUs
    }
    #[cfg(not(windows))]
    {
        for key in ["LC_ALL", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                if val.to_ascii_lowercase().starts_with("zh") {
                    return Locale::ZhCn;
                }
            }
        }
        Locale::EnUs
    }
}

pub fn resolve_locale(mode: LanguageMode) -> Locale {
    match mode {
        LanguageMode::System => detect_system_locale(),
        LanguageMode::EnUs => Locale::EnUs,
        LanguageMode::ZhCn => Locale::ZhCn,
    }
}

pub fn as_tag(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "en-US",
        Locale::ZhCn => "zh-CN",
    }
}

pub fn tray_tooltip(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Twinkle RS — Display Brightness",
        Locale::ZhCn => "Twinkle RS — 显示器亮度调节",
    }
}

pub fn menu_refresh(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Refresh Displays",
        Locale::ZhCn => "刷新显示器",
    }
}

pub fn menu_settings(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Settings",
        Locale::ZhCn => "设置",
    }
}

pub fn menu_quit(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Quit Twinkle RS",
        Locale::ZhCn => "退出 Twinkle RS",
    }
}

pub fn settings_window_title(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Twinkle RS — Settings",
        Locale::ZhCn => "Twinkle RS — 设置",
    }
}

pub fn osd_displays_linked(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Displays Linked",
        Locale::ZhCn => "已同步所有显示器",
    }
}

pub fn osd_displays_unlinked(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Displays Unlinked",
        Locale::ZhCn => "已取消显示器同步",
    }
}

pub fn osd_standby_sent(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Display Standby Sent",
        Locale::ZhCn => "已发送显示器待机指令",
    }
}

pub fn osd_input_switched(locale: Locale, code: u32) -> String {
    match locale {
        Locale::EnUs => format!("Input → 0x{:02X}", code & 0xFF),
        Locale::ZhCn => format!("输入源 → 0x{:02X}", code & 0xFF),
    }
}

pub fn osd_test_preview(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Twinkle RS OSD Preview",
        Locale::ZhCn => "Twinkle RS OSD 预览",
    }
}

pub fn menu_presets(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Quick Presets",
        Locale::ZhCn => "快速预设",
    }
}

pub fn menu_standby(locale: Locale) -> &'static str {
    match locale {
        Locale::EnUs => "Display Standby",
        Locale::ZhCn => "显示器待机",
    }
}
