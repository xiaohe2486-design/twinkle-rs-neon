//! Pure-Rust NOAA solar sunrise/sunset calculator (zero external dependencies).

use chrono::{Datelike, Local};

use crate::SolarLocationConfig;

/// Calculated local sunrise and sunset times expressed as minutes since midnight (`0..1440`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolarTimes {
    pub sunrise_minutes: u32,
    pub sunset_minutes: u32,
}

/// Formats minutes since midnight (`0..1440`, wrapped modulo 1440) as `"HH:MM"`.
pub fn format_minutes_hhmm(mins: u32) -> String {
    let wrapped = mins % 1440;
    format!("{:02}:{:02}", wrapped / 60, wrapped % 60)
}

/// Computes Julian Day at 00:00 UTC for the given Gregorian calendar date (Meeus formula).
fn julian_day_utc_noon(year: i32, month: u32, day: u32) -> f64 {
    let mut y = year;
    let mut m = month as i32;
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = y.div_euclid(100);
    let b = 2 - a + a.div_euclid(4);
    let jd_midnight = (365.25 * (y + 4716) as f64).floor()
        + (30.6001 * (m + 1) as f64).floor()
        + f64::from(day)
        + f64::from(b)
        - 1524.5;
    // Evaluate NOAA series at 12:00 UTC for minimal error across longitudes.
    jd_midnight + 0.5
}

/// Calculates sunrise and sunset in local minutes since midnight using the NOAA algorithm.
///
/// Returns `None` during polar day or polar night (`|cos(hour_angle)| > 1`).
pub fn calculate_solar_times(
    year: i32,
    month: u32,
    day: u32,
    latitude_deg: f64,
    longitude_deg: f64,
    utc_offset_seconds: i32,
) -> Option<SolarTimes> {
    if !latitude_deg.is_finite() || !longitude_deg.is_finite() {
        return None;
    }
    let lat_deg = latitude_deg.clamp(-89.9, 89.9);
    let lon_deg = longitude_deg.clamp(-180.0, 180.0);

    let jd = julian_day_utc_noon(year, month, day);
    let jc = (jd - 2_451_545.0) / 36_525.0;

    let geom_mean_long_sun = (280.46646 + jc * (36_000.769_83 + jc * 0.000_303_2)).rem_euclid(360.0);
    let geom_mean_anom_sun = 357.52911 + jc * (35_999.050_29 - 0.000_153_7 * jc);
    let eccent_earth_orbit = 0.016_708_634 - jc * (0.000_042_037 + 0.000_000_126_7 * jc);

    let m_rad = geom_mean_anom_sun.to_radians();
    let sun_eq_of_ctr = m_rad.sin() * (1.914_602 - jc * (0.004_817 + 0.000_014 * jc))
        + (2.0 * m_rad).sin() * (0.019_993 - 0.000_101 * jc)
        + (3.0 * m_rad).sin() * 0.000_289;

    let sun_true_long = geom_mean_long_sun + sun_eq_of_ctr;
    let sun_app_long =
        sun_true_long - 0.005_69 - 0.004_78 * (125.04 - 1934.136 * jc).to_radians().sin();

    let mean_obliq_ecliptic =
        23.0 + (26.0 + (21.448 - jc * (46.815 + jc * (0.000_59 - jc * 0.001_813))) / 60.0) / 60.0;
    let obliq_corr =
        mean_obliq_ecliptic + 0.002_56 * (125.04 - 1934.136 * jc).to_radians().cos();

    let sun_declin_rad = (obliq_corr.to_radians().sin() * sun_app_long.to_radians().sin()).asin();
    let var_y = (obliq_corr / 2.0).to_radians().tan().powi(2);

    let l0_rad = geom_mean_long_sun.to_radians();
    let eq_of_time_min = 4.0
        * (var_y * (2.0 * l0_rad).sin() - 2.0 * eccent_earth_orbit * m_rad.sin()
            + 4.0 * eccent_earth_orbit * var_y * m_rad.sin() * (2.0 * l0_rad).cos()
            - 0.5 * var_y * var_y * (4.0 * l0_rad).sin()
            - 1.25 * eccent_earth_orbit * eccent_earth_orbit * (2.0 * m_rad).sin())
        .to_degrees();

    let lat_rad = lat_deg.to_radians();
    let zenith_rad = 90.833_f64.to_radians();
    let cos_ha = (zenith_rad.cos() / (lat_rad.cos() * sun_declin_rad.cos()))
        - lat_rad.tan() * sun_declin_rad.tan();

    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }

    let ha_deg = cos_ha.acos().to_degrees();
    let tz_min = f64::from(utc_offset_seconds) / 60.0;
    let solar_noon_min = 720.0 - 4.0 * lon_deg - eq_of_time_min + tz_min;

    let sunrise_min = (solar_noon_min - 4.0 * ha_deg).round().rem_euclid(1440.0) as u32 % 1440;
    let sunset_min = (solar_noon_min + 4.0 * ha_deg).round().rem_euclid(1440.0) as u32 % 1440;

    Some(SolarTimes {
        sunrise_minutes: sunrise_min,
        sunset_minutes: sunset_min,
    })
}

/// Computes today's sunrise/sunset using the host's local date and UTC offset.
pub fn today_solar_times(loc: &SolarLocationConfig) -> Option<SolarTimes> {
    let now = Local::now();
    let offset_secs = now.offset().local_minus_utc();
    calculate_solar_times(
        now.year(),
        now.month(),
        now.day(),
        loc.latitude,
        loc.longitude,
        offset_secs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_near_minute(actual: u32, expected: u32, tolerance: u32, label: &str) {
        let diff = actual.abs_diff(expected);
        assert!(
            diff <= tolerance,
            "{label}: expected {} ({expected}m), got {} ({actual}m), diff={diff}m",
            format_minutes_hhmm(expected),
            format_minutes_hhmm(actual)
        );
    }

    #[test]
    fn tokyo_summer_solstice() {
        // 2026-06-21, Tokyo (35.6762N, 139.6503E), JST = UTC+9
        let times = calculate_solar_times(2026, 6, 21, 35.6762, 139.6503, 9 * 3600).unwrap();
        assert_near_minute(times.sunrise_minutes, 4 * 60 + 25, 4, "Tokyo sunrise");
        assert_near_minute(times.sunset_minutes, 19 * 60, 4, "Tokyo sunset");
    }

    #[test]
    fn new_york_winter_solstice() {
        // 2026-12-21, New York (40.7128N, -74.0060W), EST = UTC-5
        let times = calculate_solar_times(2026, 12, 21, 40.7128, -74.0060, -5 * 3600).unwrap();
        assert_near_minute(times.sunrise_minutes, 7 * 60 + 16, 4, "NYC sunrise");
        assert_near_minute(times.sunset_minutes, 16 * 60 + 32, 4, "NYC sunset");
    }

    #[test]
    fn equator_equinox() {
        // 2026-03-20, (0, 0), UTC+0 -> ~06:00 / ~18:00 (EoT ~+7m)
        let times = calculate_solar_times(2026, 3, 20, 0.0, 0.0, 0).unwrap();
        assert_near_minute(times.sunrise_minutes, 6 * 60 + 4, 6, "Equator sunrise");
        assert_near_minute(times.sunset_minutes, 18 * 60 + 11, 6, "Equator sunset");
    }

    #[test]
    fn arctic_polar_day_returns_none() {
        // Tromso / North Pole in June
        assert_eq!(calculate_solar_times(2026, 6, 21, 78.0, 15.0, 2 * 3600), None);
    }

    #[test]
    fn formats_hhmm_with_wrapping() {
        assert_eq!(format_minutes_hhmm(0), "00:00");
        assert_eq!(format_minutes_hhmm(265), "04:25");
        assert_eq!(format_minutes_hhmm(1445), "00:05");
    }
}
