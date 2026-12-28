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

#[cfg(test)]
mod tests {
    use super::{clamp_i32, isqrt};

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
}
