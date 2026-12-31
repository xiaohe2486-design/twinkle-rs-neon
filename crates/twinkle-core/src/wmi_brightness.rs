//! Internal laptop display brightness control via Windows WMI (`root\wmi`).
//!
//! Uses `WmiMonitorBrightness` for reading current levels and
//! `WmiMonitorBrightnessMethods::WmiSetBrightness` for applying changes.

use crate::error::{CoreError, CoreResult};
use crate::monitor::MonitorInfo;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::monitor::MonitorBackend;
    use serde::{de::IgnoredAny, Deserialize, Serialize};
    use tracing::debug;
    use wmi::{COMLibrary, WMIConnection};

    #[derive(Deserialize, Debug)]
    #[serde(rename_all = "PascalCase")]
    struct WmiMonitorBrightness {
        instance_name: String,
        current_brightness: u8,
        active: bool,
    }

    #[derive(Deserialize)]
    struct WmiMonitorBrightnessMethods;

    #[derive(Serialize)]
    #[serde(rename_all = "PascalCase")]
    struct WmiSetBrightnessIn {
        timeout: u32,
        brightness: u8,
    }

    fn connect_wmi() -> CoreResult<WMIConnection> {
        let com_con = COMLibrary::new()
            .or_else(|_| {
                // SAFETY: Fallback when called from a thread whose COM apartment
                // is already initialized (e.g., Tauri/Win32 UI thread).
                Ok::<COMLibrary, wmi::WMIError>(unsafe { COMLibrary::assume_initialized() })
            })
            .map_err(|e| CoreError::WmiFailed {
                op: "COMLibrary::new",
                detail: e.to_string(),
            })?;

        WMIConnection::with_namespace_path("ROOT\\WMI", com_con).map_err(|e| CoreError::WmiFailed {
            op: "WMIConnection::with_namespace_path(ROOT\\WMI)",
            detail: e.to_string(),
        })
    }

    pub fn enumerate_wmi_monitors() -> CoreResult<Vec<MonitorInfo>> {
        let wmi_con = connect_wmi()?;
        let rows: Vec<WmiMonitorBrightness> = wmi_con
            .raw_query("SELECT InstanceName, CurrentBrightness, Active FROM WmiMonitorBrightness")
            .map_err(|e| CoreError::WmiFailed {
                op: "SELECT WmiMonitorBrightness",
                detail: e.to_string(),
            })?;

        let mut monitors = Vec::new();
        for row in rows {
            if !row.active {
                continue;
            }
            let id = format!("wmi::{}", row.instance_name);
            debug!(
                "Discovered WMI internal panel {} (brightness={})",
                id, row.current_brightness
            );
            monitors.push(MonitorInfo {
                id,
                name: "Built-in Display".to_string(),
                backend: MonitorBackend::Wmi,
                brightness: u32::from(row.current_brightness).min(100),
                min_brightness: 0,
                max_brightness: 100,
                contrast: None,
                volume: None,
                input_source: None,
                is_primary: true,
                controllable: true,
            });
        }

        Ok(monitors)
    }

    pub fn set_wmi_brightness(monitor_id: &str, brightness: u32) -> CoreResult<()> {
        let instance_name = monitor_id
            .strip_prefix("wmi::")
            .ok_or_else(|| CoreError::MonitorNotFound(monitor_id.to_string()))?;

        let level = brightness.min(100) as u8;
        let wmi_con = connect_wmi()?;

        // WMI object path requires backslashes inside string literals to be escaped.
        let escaped = instance_name.replace('\\', "\\\\");
        let object_path = format!("WmiMonitorBrightnessMethods.InstanceName=\"{escaped}\"");

        let params = WmiSetBrightnessIn {
            timeout: 1,
            brightness: level,
        };

        let _out: IgnoredAny = wmi_con
            .exec_instance_method::<WmiMonitorBrightnessMethods, _, _>(
                "WmiSetBrightness",
                &object_path,
                params,
            )
            .map_err(|e| CoreError::WmiFailed {
                op: "WmiSetBrightness",
                detail: e.to_string(),
            })?;

        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn enumerate_wmi_monitors() -> CoreResult<Vec<MonitorInfo>> {
        Err(CoreError::UnsupportedPlatform)
    }

    pub fn set_wmi_brightness(_monitor_id: &str, _brightness: u32) -> CoreResult<()> {
        Err(CoreError::UnsupportedPlatform)
    }
}

pub use imp::{enumerate_wmi_monitors, set_wmi_brightness};
