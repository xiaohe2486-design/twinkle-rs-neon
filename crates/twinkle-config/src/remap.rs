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

use crate::CurvePoint;

/// Produces a sanitized, sorted, deduplicated, monotonic calibration curve spanning `0..=100`.
pub fn effective_curve(min_remap: u32, max_remap: u32, curve: &[CurvePoint]) -> Vec<CurvePoint> {
    let (lo, hi) = normalize_bounds(min_remap, max_remap);
    if curve.is_empty() {
        return vec![
            CurvePoint {
                logical: 0,
                hardware: lo,
            },
            CurvePoint {
                logical: 100,
                hardware: hi,
            },
        ];
    }

    let mut pts: Vec<CurvePoint> = curve
        .iter()
        .map(|p| CurvePoint {
            logical: p.logical.min(100),
            hardware: p.hardware.min(100),
        })
        .collect();
    // Stable sort keeps later entries last when logical X matches.
    pts.sort_by_key(|p| p.logical);

    let mut dedup: Vec<CurvePoint> = Vec::with_capacity(pts.len() + 2);
    for p in pts {
        if let Some(last) = dedup.last_mut() {
            if last.logical == p.logical {
                last.hardware = p.hardware;
                continue;
            }
        }
        dedup.push(p);
    }

    if dedup.first().is_none_or(|p| p.logical != 0) {
        dedup.insert(
            0,
            CurvePoint {
                logical: 0,
                hardware: lo,
            },
        );
    }
    if dedup.last().is_none_or(|p| p.logical != 100) {
        dedup.push(CurvePoint {
            logical: 100,
            hardware: hi,
        });
    }

    // Enforce non-decreasing hardware output for safe bidirectional inversion.
    let mut prev_hw = 0;
    for p in &mut dedup {
        p.hardware = p.hardware.max(prev_hw);
        prev_hw = p.hardware;
    }
    dedup
}

/// Returns `true` when the effective curve is a straight 1:1 identity (`0..=100` -> `0..=100`).
pub fn is_identity_curve(min_remap: u32, max_remap: u32, curve: &[CurvePoint]) -> bool {
    let (lo, hi) = normalize_bounds(min_remap, max_remap);
    if curve.is_empty() {
        return lo == 0 && hi == 100;
    }
    effective_curve(lo, hi, curve)
        .iter()
        .all(|p| p.logical == p.hardware)
}

/// Maps a logical percentage (`0..=100`) to hardware percentage (`0..=100`) via piecewise linear curve.
pub fn logical_to_hardware_curve(
    logical: u32,
    min_remap: u32,
    max_remap: u32,
    curve: &[CurvePoint],
) -> u32 {
    if curve.is_empty() {
        return logical_to_hardware(logical, min_remap, max_remap);
    }
    let pts = effective_curve(min_remap, max_remap, curve);
    let x = logical.min(100);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if x <= b.logical {
            if x == a.logical {
                return a.hardware;
            }
            if x == b.logical {
                return b.hardware;
            }
            let dx = b.logical - a.logical;
            let dy = b.hardware - a.hardware;
            if dx == 0 {
                return b.hardware;
            }
            return a.hardware + ((x - a.logical) * dy + dx / 2) / dx;
        }
    }
    pts.last().map(|p| p.hardware).unwrap_or(x)
}

/// Maps a hardware percentage (`0..=100`) back to logical percentage (`0..=100`) via curve inversion.
pub fn hardware_to_logical_curve(
    hw: u32,
    min_remap: u32,
    max_remap: u32,
    curve: &[CurvePoint],
) -> u32 {
    if curve.is_empty() {
        return hardware_to_logical(hw, min_remap, max_remap);
    }
    let pts = effective_curve(min_remap, max_remap, curve);
    let y = hw.min(100);
    let first = pts[0];
    let last = pts[pts.len() - 1];
    if first.hardware == last.hardware {
        return if y >= last.hardware { 100 } else { 0 };
    }
    if y <= first.hardware {
        // Return the highest logical point at the floor hardware plateau if flat, else 0.
        return 0;
    }
    if y >= last.hardware {
        // Prefer earliest logical hitting the ceiling? Consistent with hardware_to_logical:
        return pts
            .iter()
            .find(|p| p.hardware >= last.hardware)
            .map(|p| p.logical)
            .unwrap_or(100);
    }
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if y <= b.hardware {
            if b.hardware == a.hardware {
                return a.logical;
            }
            let dy = b.hardware - a.hardware;
            let dx = b.logical - a.logical;
            return a.logical + ((y - a.hardware) * dx + dy / 2) / dy;
        }
    }
    100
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

    #[test]
    fn two_point_curve_matches_linear_remap() {
        let two_pt = vec![
            CurvePoint {
                logical: 0,
                hardware: 15,
            },
            CurvePoint {
                logical: 100,
                hardware: 85,
            },
        ];
        for v in 0..=100 {
            assert_eq!(
                logical_to_hardware_curve(v, 15, 85, &two_pt),
                logical_to_hardware(v, 15, 85)
            );
            assert_eq!(
                hardware_to_logical_curve(v, 15, 85, &two_pt),
                hardware_to_logical(v, 15, 85)
            );
        }
        assert!(is_identity_curve(0, 100, &[]));
        assert!(is_identity_curve(
            0,
            100,
            &[
                CurvePoint {
                    logical: 0,
                    hardware: 0
                },
                CurvePoint {
                    logical: 50,
                    hardware: 50
                },
                CurvePoint {
                    logical: 100,
                    hardware: 100
                }
            ]
        ));
        assert!(!is_identity_curve(10, 100, &[]));
    }

    #[test]
    fn multipoint_gamma_curve_is_monotonic_and_round_trips() {
        let gamma_curve = vec![
            CurvePoint {
                logical: 0,
                hardware: 5,
            },
            CurvePoint {
                logical: 25,
                hardware: 12,
            },
            CurvePoint {
                logical: 50,
                hardware: 28,
            },
            CurvePoint {
                logical: 75,
                hardware: 58,
            },
            CurvePoint {
                logical: 100,
                hardware: 95,
            },
        ];
        assert!(!is_identity_curve(0, 100, &gamma_curve));
        assert_eq!(logical_to_hardware_curve(0, 0, 100, &gamma_curve), 5);
        assert_eq!(logical_to_hardware_curve(25, 0, 100, &gamma_curve), 12);
        assert_eq!(logical_to_hardware_curve(50, 0, 100, &gamma_curve), 28);
        assert_eq!(logical_to_hardware_curve(75, 0, 100, &gamma_curve), 58);
        assert_eq!(logical_to_hardware_curve(100, 0, 100, &gamma_curve), 95);

        let mut prev_hw = 0;
        for l in 0..=100 {
            let hw = logical_to_hardware_curve(l, 0, 100, &gamma_curve);
            assert!(hw >= prev_hw);
            prev_hw = hw;
        }

        // Control points invert cleanly.
        for pt in &gamma_curve {
            assert_eq!(
                hardware_to_logical_curve(pt.hardware, 0, 100, &gamma_curve),
                pt.logical
            );
        }
    }

    #[test]
    fn unsanitized_curve_is_sorted_deduped_and_clamped() {
        let messy = vec![
            CurvePoint {
                logical: 60,
                hardware: 40,
            },
            CurvePoint {
                logical: 20,
                hardware: 50,
            },
            CurvePoint {
                logical: 20,
                hardware: 30,
            },
            CurvePoint {
                logical: 150,
                hardware: 120,
            },
        ];
        let eff = effective_curve(10, 90, &messy);
        assert_eq!(eff[0], CurvePoint { logical: 0, hardware: 10 });
        assert_eq!(eff[1], CurvePoint { logical: 20, hardware: 30 });
        assert_eq!(eff[2], CurvePoint { logical: 60, hardware: 40 });
        assert_eq!(eff[3], CurvePoint { logical: 100, hardware: 100 });

        // Non-monotonic dip is raised to stay monotonic.
        let dipping = vec![
            CurvePoint { logical: 0, hardware: 10 },
            CurvePoint { logical: 40, hardware: 60 },
            CurvePoint { logical: 70, hardware: 35 },
            CurvePoint { logical: 100, hardware: 90 },
        ];
        let clean = effective_curve(0, 100, &dipping);
        assert_eq!(clean[2], CurvePoint { logical: 70, hardware: 60 });
        // Flat segment + constant curve handling
        let flat = vec![
            CurvePoint { logical: 0, hardware: 40 },
            CurvePoint { logical: 100, hardware: 40 },
        ];
        assert_eq!(hardware_to_logical_curve(39, 0, 100, &flat), 0);
        assert_eq!(hardware_to_logical_curve(40, 0, 100, &flat), 100);
    }
}
