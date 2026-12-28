//! Integer math helpers shared across crates.

/// Floor square root; negative inputs return 0.
pub fn isqrt(n: i64) -> i64 {
    if n < 0 { 0 } else { n.isqrt() }
}

/// Clamps `v` into `[lo, hi]` without panicking.
///
/// When `lo > hi` the lower bound wins and `lo` is returned.
pub fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if lo > hi {
        return lo;
    }
    v.clamp(lo, hi)
}

/// 8-way facing from a delta: 0 E, 1 SE, 2 S, 3 SW, 4 W, 5 NW, 6 N, 7 NE (y grows south).
/// (0,0) returns 0. Uses ratio tests: |dx| >= 2*|dy| -> E/W, |dy| >= 2*|dx| -> S/N, else diagonal.
pub fn facing_from_delta(dx: i32, dy: i32) -> u8 {
    if dx == 0 && dy == 0 {
        return 0;
    }
    // Widen before taking the absolute value so `i32::MIN` cannot overflow.
    let ax = i64::from(dx).abs();
    let ay = i64::from(dy).abs();
    if ax >= 2 * ay {
        if dx > 0 { 0 } else { 4 }
    } else if ay >= 2 * ax {
        if dy > 0 { 2 } else { 6 }
    } else if dx > 0 {
        if dy > 0 { 1 } else { 7 }
    } else if dy > 0 {
        3
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    use super::{clamp_i32, facing_from_delta, isqrt};

    #[test]
    fn isqrt_floors_and_handles_negatives() {
        assert_eq!(isqrt(i64::MIN), 0);
        assert_eq!(isqrt(-1), 0);
        assert_eq!(isqrt(0), 0);
        assert_eq!(isqrt(1), 1);
        assert_eq!(isqrt(2), 1);
        assert_eq!(isqrt(3), 1);
        assert_eq!(isqrt(4), 2);
        assert_eq!(isqrt(8), 2);
        assert_eq!(isqrt(9), 3);
        assert_eq!(isqrt(15), 3);
        assert_eq!(isqrt(16), 4);
        assert_eq!(isqrt(24), 4);
        assert_eq!(isqrt(25), 5);
        assert_eq!(isqrt(99), 9);
        assert_eq!(isqrt(100), 10);
    }

    #[test]
    fn isqrt_handles_large_values() {
        assert_eq!(isqrt(20_000_000_000), 141_421);
        assert_eq!(isqrt(i64::MAX), 3_037_000_499);
        let root = 3_037_000_000i64;
        assert_eq!(isqrt(root * root), root);
        assert_eq!(isqrt(root * root + 2 * root), root);
        assert_eq!(isqrt(root * root + 2 * root + 1), root + 1);
    }

    #[test]
    fn clamp_handles_interior_and_outside_values() {
        assert_eq!(clamp_i32(5, 0, 10), 5);
        assert_eq!(clamp_i32(-5, 0, 10), 0);
        assert_eq!(clamp_i32(15, 0, 10), 10);
        assert_eq!(clamp_i32(0, 0, 0), 0);
        assert_eq!(clamp_i32(i32::MIN, i32::MIN, i32::MAX), i32::MIN);
        assert_eq!(clamp_i32(i32::MAX, i32::MIN, i32::MAX), i32::MAX);
        assert_eq!(clamp_i32(0, i32::MAX, i32::MAX), i32::MAX);
        assert_eq!(clamp_i32(0, i32::MIN, i32::MIN), i32::MIN);
    }

    #[test]
    fn clamp_with_inverted_bounds_does_not_panic() {
        assert_eq!(clamp_i32(5, 10, 0), 10);
        assert_eq!(clamp_i32(-100, i32::MAX, i32::MIN), i32::MAX);
    }

    #[test]
    fn facing_uses_ratio_tests_for_eight_directions() {
        // Cardinal directions, including zero deltas on the other axis.
        assert_eq!(facing_from_delta(10, 0), 0);
        assert_eq!(facing_from_delta(0, 10), 2);
        assert_eq!(facing_from_delta(-10, 0), 4);
        assert_eq!(facing_from_delta(0, -10), 6);
        // Diagonals.
        assert_eq!(facing_from_delta(10, 10), 1);
        assert_eq!(facing_from_delta(-10, 10), 3);
        assert_eq!(facing_from_delta(-10, -10), 5);
        assert_eq!(facing_from_delta(10, -10), 7);
        // The ratio boundaries decide between diagonal and cardinal.
        assert_eq!(facing_from_delta(2, 1), 0);
        assert_eq!(facing_from_delta(-2, 1), 4);
        assert_eq!(facing_from_delta(1, 2), 2);
        assert_eq!(facing_from_delta(1, -2), 6);
        assert_eq!(facing_from_delta(3, 2), 1);
        assert_eq!(facing_from_delta(4, 2), 0);
        assert_eq!(facing_from_delta(2, 4), 2);
        // Just inside the diagonal band on both sides.
        assert_eq!(facing_from_delta(2, 3), 1);
        assert_eq!(facing_from_delta(3, 4), 1);
        // Small non-zero deltas are still diagonal unless one axis dominates.
        assert_eq!(facing_from_delta(1, 1), 1);
        assert_eq!(facing_from_delta(-1, -1), 5);
        assert_eq!(facing_from_delta(1, 0), 0);
    }

    #[test]
    fn facing_of_zero_is_east_and_extremes_do_not_overflow() {
        assert_eq!(facing_from_delta(0, 0), 0);
        assert_eq!(facing_from_delta(i32::MIN, 0), 4);
        assert_eq!(facing_from_delta(0, i32::MIN), 6);
        assert_eq!(facing_from_delta(i32::MAX, 1), 0);
        assert_eq!(facing_from_delta(1, i32::MAX), 2);
        assert_eq!(facing_from_delta(i32::MIN, i32::MIN), 5);
        assert_eq!(facing_from_delta(i32::MAX, i32::MIN), 7);
    }
}
