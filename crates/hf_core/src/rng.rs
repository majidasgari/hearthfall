//! Deterministic PCG32 (XSH-RR) random number generator.

use serde::{Deserialize, Serialize};

/// PCG32 XSH-RR generator; the only source of randomness in the simulation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

/// PCG32 LCG multiplier.
const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

impl Pcg32 {
    /// Creates a generator seeded with `seed` and stream selector `stream`.
    ///
    /// Mirrors `pcg32_srandom_r`: zero the state, install an odd increment,
    /// step once, add the seed, then step again.
    pub fn new(seed: u64, stream: u64) -> Self {
        let inc = (stream << 1) | 1;
        let mut rng = Self { state: 0, inc };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    /// Advances the generator and returns the next 32-bit output.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Returns the next 64-bit output (`next_u32` high half first, then low).
    pub fn next_u64(&mut self) -> u64 {
        let hi = u64::from(self.next_u32());
        let lo = u64::from(self.next_u32());
        (hi << 32) | lo
    }

    /// Returns a uniform value in `[0, n)`.
    ///
    /// Uses Lemire's nearly-divisionless method with rejection, so the result
    /// is unbiased. `n == 0` returns 0 without consuming randomness.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let n64 = u64::from(n);
        let mut product = u64::from(self.next_u32()) * n64;
        let mut low = product as u32;
        if low < n {
            let threshold = n.wrapping_neg() % n;
            while low < threshold {
                product = u64::from(self.next_u32()) * n64;
                low = product as u32;
            }
        }
        (product >> 32) as u32
    }

    /// Returns a uniform value in the inclusive range `[lo, hi]`.
    ///
    /// Returns `lo` unchanged when `lo >= hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if lo >= hi {
            return lo;
        }
        let span = i64::from(hi) - i64::from(lo) + 1;
        let offset = if span <= i64::from(u32::MAX) {
            i64::from(self.below(span as u32))
        } else {
            i64::from(self.next_u32())
        };
        (i64::from(lo) + offset) as i32
    }

    /// Returns true with probability `permille / 1000`.
    pub fn chance(&mut self, permille: u32) -> bool {
        self.below(1000) < permille
    }
}

#[cfg(test)]
mod tests {
    use super::Pcg32;

    #[test]
    fn pcg32_reference_vector() {
        let mut rng = Pcg32::new(42, 54);
        let expected: [u32; 6] = [
            0xa15c02b7, 0x7b47f409, 0xba1d3330, 0x83d2f293, 0xbfa4784b, 0xcbed606e,
        ];
        for want in expected {
            assert_eq!(rng.next_u32(), want);
        }
    }

    #[test]
    fn next_u64_is_high_then_low() {
        let mut split = Pcg32::new(7, 11);
        let hi = u64::from(split.next_u32());
        let lo = u64::from(split.next_u32());
        let mut whole = Pcg32::new(7, 11);
        assert_eq!(whole.next_u64(), (hi << 32) | lo);
    }

    #[test]
    fn seeding_is_deterministic_and_depends_on_both_inputs() {
        let mut a = Pcg32::new(123, 456);
        let mut b = Pcg32::new(123, 456);
        for _ in 0..64 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        assert_ne!(
            Pcg32::new(123, 456).next_u32(),
            Pcg32::new(124, 456).next_u32()
        );
        assert_ne!(
            Pcg32::new(123, 456).next_u32(),
            Pcg32::new(123, 457).next_u32()
        );
    }

    #[test]
    fn below_stays_in_range() {
        for n in [1u32, 2, 3, 7, 1000, 65_536, u32::MAX] {
            let mut rng = Pcg32::new(0xfeed, 0xbeef);
            for _ in 0..2000 {
                assert!(rng.below(n) < n);
            }
        }
        let mut rng = Pcg32::new(1, 2);
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn below_is_deterministic() {
        for n in [2u32, 3, 100, 1000, 1_000_000, u32::MAX] {
            let mut a = Pcg32::new(5, 6);
            let mut b = Pcg32::new(5, 6);
            for _ in 0..500 {
                assert_eq!(a.below(n), b.below(n));
            }
        }
    }

    #[test]
    fn below_covers_small_ranges() {
        let mut rng = Pcg32::new(17, 19);
        let mut seen = [false; 4];
        for _ in 0..200 {
            seen[rng.below(4) as usize] = true;
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn range_stays_in_bounds() {
        let mut rng = Pcg32::new(3, 4);
        for _ in 0..2000 {
            let small = rng.range(-5, 5);
            assert!((-5..=5).contains(&small));
            let low = rng.range(i32::MIN, 0);
            assert!(low <= 0);
            let high = rng.range(0, i32::MAX);
            assert!(high >= 0);
        }
        let mut saw_negative = false;
        let mut saw_non_negative = false;
        for _ in 0..1000 {
            let full = rng.range(i32::MIN, i32::MAX);
            saw_negative |= full < 0;
            saw_non_negative |= full >= 0;
        }
        assert!(saw_negative && saw_non_negative);
    }

    #[test]
    fn range_inverted_or_equal_returns_lo() {
        let mut rng = Pcg32::new(3, 4);
        assert_eq!(rng.range(10, 0), 10);
        assert_eq!(rng.range(7, 7), 7);
        assert_eq!(rng.range(i32::MAX, i32::MIN), i32::MAX);
        assert_eq!(rng.range(i32::MIN, i32::MIN), i32::MIN);
    }

    #[test]
    fn range_is_deterministic() {
        let mut a = Pcg32::new(99, 101);
        let mut b = Pcg32::new(99, 101);
        for _ in 0..1000 {
            assert_eq!(a.range(-100, 100), b.range(-100, 100));
            assert_eq!(a.range(i32::MIN, i32::MAX), b.range(i32::MIN, i32::MAX));
        }
    }

    #[test]
    fn chance_is_deterministic_and_respects_extremes() {
        let mut a = Pcg32::new(8, 9);
        let mut b = Pcg32::new(8, 9);
        for _ in 0..1000 {
            assert_eq!(a.chance(250), b.chance(250));
        }
        let mut bounds = Pcg32::new(10, 11);
        for _ in 0..1000 {
            assert!(!bounds.chance(0));
            assert!(bounds.chance(1000));
            assert!(bounds.chance(1001));
        }
    }

    #[test]
    fn chance_is_near_permille() {
        let mut rng = Pcg32::new(42, 54);
        let mut hits = 0;
        for _ in 0..10_000 {
            if rng.chance(250) {
                hits += 1;
            }
        }
        assert!((2000..=3000).contains(&hits), "hits = {hits}");
    }
}
