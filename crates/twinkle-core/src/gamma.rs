//! Optional software dimming fallback using the Windows GDI Gamma Ramp.
//!
//! Off by default; enabled only when a display lacks DDC/CI and WMI brightness control
//! (e.g. USB docks or TVs). Keeps a safe non-blackout floor even at 0%.

use crate::error::{CoreError, CoreResult};

/// Win32 `RAMP` layout accepted by `SetDeviceGammaRamp`.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GammaRamp {
    pub red: [u16; 256],
    pub green: [u16; 256],
    pub blue: [u16; 256],
}

/// Builds a linear RGB gamma ramp scaled for `brightness_pct` (`0..=100`).
///
/// At `100%`, produces the exact identity ramp (`i * 257`).
/// Below `100%`, enforces a safe minimum floor of `15%` so users never black out a screen.
pub fn build_gamma_ramp(brightness_pct: u32) -> GammaRamp {
    let pct = brightness_pct.min(100);
    let mut ramp = GammaRamp {
        red: [0; 256],
        green: [0; 256],
        blue: [0; 256],
    };

    if pct == 100 {
        for i in 0..256 {
            let v = (i as u16) * 257;
            ramp.red[i] = v;
            ramp.green[i] = v;
            ramp.blue[i] = v;
        }
        return ramp;
    }

    let scale = 0.15 + 0.85 * (f64::from(pct) / 100.0);
    for i in 0..256 {
        let v = ((i as f64 / 255.0) * scale * 65535.0).round() as u16;
        ramp.red[i] = v;
        ramp.green[i] = v;
        ramp.blue[i] = v;
    }
    ramp
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, HDC};
    use windows::Win32::UI::ColorSystem::SetDeviceGammaRamp;

    struct OwnedDc(HDC);

    impl Drop for OwnedDc {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was created by `CreateDCW` and is released once here.
                unsafe {
                    let _ = DeleteDC(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn set_gamma_brightness(gdi_device_name: &str, brightness_pct: u32) -> CoreResult<()> {
        let device = to_wide(gdi_device_name);
        let driver = to_wide("DISPLAY");

        // SAFETY: Both strings are valid null-terminated UTF-16 buffers.
        let hdc = unsafe { CreateDCW(PCWSTR(driver.as_ptr()), PCWSTR(device.as_ptr()), None, None) };
        if hdc.is_invalid() {
            return Err(CoreError::Win32 {
                api: "CreateDCW",
                detail: format!("failed to open DC for {gdi_device_name}"),
            });
        }
        let _guard = OwnedDc(hdc);

        let ramp = build_gamma_ramp(brightness_pct);
        // SAFETY: `ramp` matches the exact Win32 `WORD[3][256]` layout.
        let ok = unsafe { SetDeviceGammaRamp(hdc, &ramp as *const GammaRamp as *const c_void) };
        if ok.as_bool() {
            Ok(())
        } else {
            Err(CoreError::Win32 {
                api: "SetDeviceGammaRamp",
                detail: format!("driver rejected gamma ramp for {gdi_device_name}"),
            })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn set_gamma_brightness(_gdi_device_name: &str, _brightness_pct: u32) -> CoreResult<()> {
        Err(CoreError::UnsupportedPlatform)
    }
}

pub use imp::set_gamma_brightness;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_ramp_at_100_percent() {
        let ramp = build_gamma_ramp(100);
        assert_eq!(ramp.red[0], 0);
        assert_eq!(ramp.red[128], 128 * 257);
        assert_eq!(ramp.red[255], 65535);
        assert_eq!(ramp.red, ramp.green);
        assert_eq!(ramp.green, ramp.blue);
    }

    #[test]
    fn safe_non_blackout_floor_at_0_percent() {
        let ramp = build_gamma_ramp(0);
        assert_eq!(ramp.red[0], 0);
        assert!(ramp.red[255] > 9000 && ramp.red[255] < 11000);
    }

    #[test]
    fn monotonic_curve_at_50_percent() {
        let ramp = build_gamma_ramp(50);
        assert!(ramp.red.windows(2).all(|w| w[0] <= w[1]));
        let mid_expected = (0.15 + 0.85 * 0.5) * 65535.0;
        assert!((f64::from(ramp.red[255]) - mid_expected).abs() <= 1.0);
    }
}
