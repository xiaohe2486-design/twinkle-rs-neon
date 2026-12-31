//! Windows autostart management via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use crate::ConfigResult;

#[cfg(windows)]
const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const APP_VALUE_NAME: &str = "TwinkleRS";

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
        let quoted = format!("\"{}\"", exe_path.display());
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
