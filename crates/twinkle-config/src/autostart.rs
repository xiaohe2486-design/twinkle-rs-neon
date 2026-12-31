//! Windows autostart management via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use crate::ConfigResult;

#[cfg(windows)]
const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const APP_VALUE_NAME: &str = "TwinkleRS";

/// Formats the HKCU Run command string with `--minimized` so login launches stay in the tray.
pub fn format_autostart_command(exe_path: &std::path::Path) -> String {
    format!("\"{}\" --minimized", exe_path.display())
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> ConfigResult<()> {
    use crate::ConfigError;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    let subkey = to_wide(RUN_KEY_PATH);
    let value_name = to_wide(APP_VALUE_NAME);
    let mut hkey = HKEY::default();

    // SAFETY: Standard Win32 Registry API call with null-terminated UTF-16 strings.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status.is_err() {
        return Err(ConfigError::Registry(format!(
            "RegOpenKeyExW failed: {:?}",
            status
        )));
    }

    let result = if enabled {
        let exe_path = std::env::current_exe().map_err(ConfigError::Io)?;
        let quoted = format_autostart_command(&exe_path);
        let wide_val = to_wide(&quoted);
        let bytes = unsafe {
            std::slice::from_raw_parts(wide_val.as_ptr() as *const u8, wide_val.len() * 2)
        };
        let set_status = unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                0,
                REG_SZ,
                Some(bytes),
            )
        };
        if set_status.is_err() {
            Err(ConfigError::Registry(format!(
                "RegSetValueExW failed: {:?}",
                set_status
            )))
        } else {
            Ok(())
        }
    } else {
        let del_status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        // Ignore ERROR_FILE_NOT_FOUND when disabling an already-absent entry.
        if del_status.is_err() && del_status.0 != 2 {
            Err(ConfigError::Registry(format!(
                "RegDeleteValueW failed: {:?}",
                del_status
            )))
        } else {
            Ok(())
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> ConfigResult<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn formats_autostart_command_with_quotes_and_minimized_flag() {
        let plain = Path::new("/opt/twinkle/twinkle-rs.exe");
        assert_eq!(
            format_autostart_command(plain),
            "\"/opt/twinkle/twinkle-rs.exe\" --minimized"
        );

        let spaced = Path::new(r"C:\Program Files\Twinkle RS\twinkle-rs.exe");
        assert_eq!(
            format_autostart_command(spaced),
            "\"C:\\Program Files\\Twinkle RS\\twinkle-rs.exe\" --minimized"
        );
    }
}
