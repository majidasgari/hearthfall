//! Integer-only deterministic noise: splitmix64 hashing, value noise and fbm.
//!
//! No floating point arithmetic is used anywhere in this module.

/// Splitmix64 finalizer.
fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Deterministic integer hash of a seed and a 2D lattice coordinate.
pub fn hash2(seed: u64, x: i32, y: i32) -> u32 {
    let x = u64::from(x as i64 as u32) | (u64::from((x as i64 >> 32) as u32) << 32);
    let y = u64::from(y as i64 as u32) | (u64::from((y as i64 >> 32) as u32) << 32);
    let mut h = seed
        .wrapping_add(x.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(y.wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    h = mix64(h.wrapping_add(0x1656_67B1_9E37_79F9));
    (h >> 32) as u32
}

/// Lattice hash mapped to the inclusive range 0..=1000.
fn lattice(seed: u64, x: i32, y: i32) -> i64 {
    i64::from(hash2(seed, x, y) % 1001)
}

/// Integer bilinear value noise in 0..=1000.
pub fn value_noise(seed: u64, x: i32, y: i32, scale: i32) -> u32 {
    let scale = i64::from(scale.max(1));
    let xi = i64::from(x);
    let yi = i64::from(y);
    let x0 = xi.div_euclid(scale);
    let y0 = yi.div_euclid(scale);
    let fx = xi.rem_euclid(scale) * 256 / scale;
    let fy = yi.rem_euclid(scale) * 256 / scale;
    let x0 = x0 as i32;
    let y0 = y0 as i32;
    let a = lattice(seed, x0, y0);
    let b = lattice(seed, x0 + 1, y0);
    let c = lattice(seed, x0, y0 + 1);
    let d = lattice(seed, x0 + 1, y0 + 1);
    let top = a + (b - a) * fx / 256;
    let bottom = c + (d - c) * fx / 256;
    let value = top + (bottom - top) * fy / 256;
    value.clamp(0, 1000) as u32
}

/// Fractal value noise in 0..=1000 summing `octaves` halving scales.
pub fn fbm(seed: u64, x: i32, y: i32, base_scale: i32, octaves: u8) -> u32 {
    let octaves = octaves.max(1) as u32;
    let mut total: i64 = 0;
    let mut weights: i64 = 0;
    let mut scale = i64::from(base_scale.max(1));
    let mut oct_seed = seed;
    for i in 0..octaves {
        let weight = i64::from(octaves - i);
        let s = scale.clamp(1, i64::from(i32::MAX)) as i32;
        total += i64::from(value_noise(oct_seed, x, y, s)) * weight;
        weights += weight;
        scale = (scale / 2).max(1);
        oct_seed = mix64(oct_seed ^ (0x9E37_79B9_7F4A_7C15u64.wrapping_mul(u64::from(i + 1))));
    }
    (total / weights.max(1)).clamp(0, 1000) as u32
}

#[cfg(test)]
mod tests {
    use super::{fbm, hash2, value_noise};

    #[test]
    fn hash_is_deterministic_and_spread() {
        let a = hash2(7, 3, -9);
        let b = hash2(7, 3, -9);
        assert_eq!(a, b);
        assert_ne!(hash2(7, 3, -9), hash2(8, 3, -9));
        let mut buckets = [0u32; 8];
        for y in 0..64 {
            for x in 0..64 {
                buckets[(hash2(5, x, y) % 8) as usize] += 1;
            }
        }
        for count in buckets {
            assert!(count > 350 && count < 650, "bucket count {count}");
        }
    }

    #[test]
    fn value_noise_and_fbm_stay_in_range_and_spread() {
        let mut sum = 0u64;
        let mut min = u32::MAX;
        let mut max = 0;
        for y in -160..160 {
            for x in -160..160 {
                let v = value_noise(11, x, y, 16);
                assert_eq!(v, value_noise(11, x, y, 16));
                assert!(v <= 1000);
                sum += u64::from(v);
                min = min.min(v);
                max = max.max(v);
            }
        }
        let avg = sum / (320 * 320);
        assert!(avg > 420 && avg < 580, "avg {avg}");
        assert!(max - min > 400, "range {min}..{max}");

        let mut fsum = 0u64;
        for y in 0..50 {
            for x in 0..50 {
                let v = fbm(3, x, y, 32, 4);
                assert_eq!(v, fbm(3, x, y, 32, 4));
                assert!(v <= 1000);
                fsum += u64::from(v);
            }
        }
        let favg = fsum / (50 * 50);
        assert!(favg > 350 && favg < 650, "fbm avg {favg}");
    }

    #[test]
    fn negative_coordinates_are_consistent() {
        assert_eq!(value_noise(1, -1, -1, 8), value_noise(1, -1, -1, 8));
        assert!(fbm(2, -100, 55, 17, 3) <= 1000);
    }
}
