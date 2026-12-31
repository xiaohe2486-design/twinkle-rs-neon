use thiserror::Error;

/// Unified error type for hardware monitor discovery and VCP/WMI control.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("platform not supported (Windows required)")]
    UnsupportedPlatform,

    #[error("monitor not found: {0}")]
    MonitorNotFound(String),

    #[error("DDC/CI operation `{op}` failed for monitor `{monitor_id}`: {detail}")]
    DdcFailed {
        op: &'static str,
        monitor_id: String,
        detail: String,
    },

    #[error("WMI operation `{op}` failed: {detail}")]
    WmiFailed { op: &'static str, detail: String },

    #[error("Win32 API `{api}` failed: {detail}")]
    Win32 { api: &'static str, detail: String },

    #[error("invalid value {value} for VCP 0x{code:02X} (max {max})")]
    InvalidValue { code: u8, value: u32, max: u32 },
}

pub type CoreResult<T> = Result<T, CoreError>;
