//! Pure bidirectional brightness remapping between logical slider space (`0..=100`)
//! and a monitor's configured hardware sub-range (`min_remap..=max_remap`).

/// Clamps and orders `(min_remap, max_remap)` into valid `0..=100` bounds with `lo <= hi`.
pub fn normalize_bounds(min_remap: u32, max_remap: u32) -> (u32, u32) {
    let lo = min_remap.min(100);
    let hi = max_remap.clamp(lo, 100);
    (lo, hi)
}

/// Maps a logical UI percentage (`0..=100`) into the configured hardware range (`min_remap..=max_remap`).
pub fn logical_to_hardware(logical: u32, min_remap: u32, max_remap: u32) -> u32 {
    let (lo, hi) = normalize_bounds(min_remap, max_remap);
    let clamped = logical.min(100);
    if lo == 0 && hi == 100 {
        return clamped;
    }
    if lo == hi {
        return lo;
    }
    lo + ((clamped * (hi - lo)) + 50) / 100
}

/// Maps a hardware percentage (`0..=100`) back into logical UI space (`0..=100`).
pub fn hardware_to_logical(hw: u32, min_remap: u32, max_remap: u32) -> u32 {
    let (lo, hi) = normalize_bounds(min_remap, max_remap);
    if lo == 0 && hi == 100 {
        return hw.min(100);
    }
    if lo == hi {
        return if hw >= hi { 100 } else { 0 };
    }
    let c = hw.clamp(lo, hi);
    let span = hi - lo;
    (((c - lo) * 100) + span / 2) / span
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_bounds_are_passthrough_and_clamped() {
        for v in 0..=100 {
            assert_eq!(logical_to_hardware(v, 0, 100), v);
            assert_eq!(hardware_to_logical(v, 0, 100), v);
        }
        assert_eq!(logical_to_hardware(150, 0, 100), 100);
        assert_eq!(hardware_to_logical(150, 0, 100), 100);
    }

    #[test]
    fn subrange_remapping_round_trips_and_is_monotonic() {
        let mut prev_hw = 0;
        for logical in 0..=100 {
            let hw = logical_to_hardware(logical, 20, 80);
            assert!((20..=80).contains(&hw));
            assert!(hw >= prev_hw);
            prev_hw = hw;
        }
        assert_eq!(logical_to_hardware(0, 20, 80), 20);
        assert_eq!(logical_to_hardware(50, 20, 80), 50);
        assert_eq!(logical_to_hardware(100, 20, 80), 80);

        assert_eq!(hardware_to_logical(0, 20, 80), 0);
        assert_eq!(hardware_to_logical(20, 20, 80), 0);
        assert_eq!(hardware_to_logical(50, 20, 80), 50);
        assert_eq!(hardware_to_logical(80, 20, 80), 100);
        assert_eq!(hardware_to_logical(100, 20, 80), 100);

        let mut prev_logical = 0;
        for hw in 0..=100 {
            let logical = hardware_to_logical(hw, 20, 80);
            assert!(logical <= 100);
            assert!(logical >= prev_logical);
            prev_logical = logical;
        }
    }

    #[test]
    fn degenerate_and_inverted_bounds_are_safe() {
        assert_eq!(normalize_bounds(80, 20), (80, 80));
        assert_eq!(normalize_bounds(120, 150), (100, 100));

        assert_eq!(logical_to_hardware(0, 50, 50), 50);
        assert_eq!(logical_to_hardware(75, 50, 50), 50);
        assert_eq!(logical_to_hardware(100, 50, 50), 50);

        assert_eq!(hardware_to_logical(49, 50, 50), 0);
        assert_eq!(hardware_to_logical(50, 50, 50), 100);
        assert_eq!(hardware_to_logical(90, 50, 50), 100);

        assert_eq!(logical_to_hardware(50, 80, 20), 80);
        assert_eq!(hardware_to_logical(79, 80, 20), 0);
        assert_eq!(hardware_to_logical(80, 80, 20), 100);
    }
}
