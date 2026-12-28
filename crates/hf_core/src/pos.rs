//! Integer positions and tiles.

use serde::{Deserialize, Serialize};

use crate::consts::TILE_POS;

/// A position in thousandths of a tile.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

/// A map tile coordinate.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tile {
    pub x: u16,
    pub y: u16,
}

impl Pos {
    /// Creates a position from raw coordinates.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Top-left corner of a tile.
    pub const fn from_tile(t: Tile) -> Self {
        Self {
            x: t.x as i32 * TILE_POS,
            y: t.y as i32 * TILE_POS,
        }
    }

    /// Center of a tile.
    pub const fn tile_center(t: Tile) -> Self {
        Self {
            x: t.x as i32 * TILE_POS + TILE_POS / 2,
            y: t.y as i32 * TILE_POS + TILE_POS / 2,
        }
    }

    /// Tile containing this position, clamped to the coordinate range.
    pub const fn tile(self) -> Tile {
        Tile {
            x: clamp_tile(self.x.div_euclid(TILE_POS)),
            y: clamp_tile(self.y.div_euclid(TILE_POS)),
        }
    }

    /// Squared distance in position units, saturating at `i64::MAX`.
    pub fn dist_sq(self, other: Pos) -> i64 {
        let dx = i64::from(self.x) - i64::from(other.x);
        let dy = i64::from(self.y) - i64::from(other.y);
        dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
    }

    /// Distance in position units, rounded down.
    pub fn dist(self, other: Pos) -> i64 {
        crate::math::isqrt(self.dist_sq(other))
    }

    /// Chebyshev distance in whole tiles.
    pub fn chebyshev_tiles(self, other: Pos) -> i32 {
        let dx = (i64::from(self.x) - i64::from(other.x)).abs();
        let dy = (i64::from(self.y) - i64::from(other.y)).abs();
        let tiles = dx.max(dy).div_euclid(i64::from(TILE_POS));
        tiles.clamp(0, i64::from(i32::MAX)) as i32
    }
}

const fn clamp_tile(v: i32) -> u16 {
    if v < 0 {
        0
    } else if v > u16::MAX as i32 {
        u16::MAX
    } else {
        v as u16
    }
}

#[cfg(test)]
mod tests {
    use super::{Pos, Tile};

    #[test]
    fn tile_conversions_round_trip() {
        let tile = Tile { x: 3, y: 4 };
        assert_eq!(Pos::from_tile(tile), Pos::new(3000, 4000));
        assert_eq!(Pos::tile_center(tile), Pos::new(3500, 4500));
        assert_eq!(Pos::new(3000, 4000).tile(), tile);
        assert_eq!(Pos::tile_center(tile).tile(), tile);
        assert_eq!(Pos::new(3999, 4999).tile(), tile);
    }

    #[test]
    fn tile_rounds_down() {
        assert_eq!(Pos::new(0, 0).tile(), Tile { x: 0, y: 0 });
        assert_eq!(Pos::new(999, 999).tile(), Tile { x: 0, y: 0 });
        assert_eq!(Pos::new(1000, 1000).tile(), Tile { x: 1, y: 1 });
        assert_eq!(Pos::new(1999, 1999).tile(), Tile { x: 1, y: 1 });
    }

    #[test]
    fn tile_clamps_negative_and_large_coordinates() {
        assert_eq!(Pos::new(-1, -999).tile(), Tile { x: 0, y: 0 });
        assert_eq!(Pos::new(-999, -1000).tile(), Tile { x: 0, y: 0 });
        let last = Pos::new(65_535 * 1000 + 999, 65_535 * 1000 + 999);
        assert_eq!(
            last.tile(),
            Tile {
                x: u16::MAX,
                y: u16::MAX
            }
        );
        assert_eq!(
            Pos::new(65_536 * 1000, 0).tile(),
            Tile { x: u16::MAX, y: 0 }
        );
        assert_eq!(
            Pos::new(i32::MAX, i32::MAX).tile(),
            Tile {
                x: u16::MAX,
                y: u16::MAX
            }
        );
    }

    #[test]
    fn distances_use_i64_and_floor_sqrt() {
        assert_eq!(Pos::new(0, 0).dist_sq(Pos::new(3, 4)), 25);
        assert_eq!(Pos::new(0, 0).dist(Pos::new(3, 4)), 5);
        assert_eq!(Pos::new(-3, -4).dist(Pos::new(0, 0)), 5);
        assert_eq!(Pos::new(7, 9).dist(Pos::new(7, 9)), 0);
        assert_eq!(Pos::new(0, 0).dist(Pos::new(1, 1)), 1);
        assert_eq!(Pos::new(0, 0).dist(Pos::new(2, 2)), 2);
        assert_eq!(
            Pos::new(0, 0).dist_sq(Pos::new(100_000, 100_000)),
            20_000_000_000
        );
        assert_eq!(Pos::new(0, 0).dist(Pos::new(100_000, 100_000)), 141_421);
    }

    #[test]
    fn extreme_distances_saturate_instead_of_panicking() {
        let min = Pos::new(i32::MIN, i32::MIN);
        let max = Pos::new(i32::MAX, i32::MAX);
        assert_eq!(min.dist_sq(max), i64::MAX);
        assert_eq!(min.dist(max), i64::MAX.isqrt());
    }

    #[test]
    fn chebyshev_uses_whole_tiles() {
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(999, 999)), 0);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(1000, 0)), 1);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(1000, 1000)), 1);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(-500, 999)), 0);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(-1000, 999)), 1);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(2500, -3500)), 3);
        assert_eq!(Pos::new(500, 500).chebyshev_tiles(Pos::new(1500, 500)), 1);
        assert_eq!(Pos::new(0, 0).chebyshev_tiles(Pos::new(0, 0)), 0);
        assert_eq!(
            Pos::new(i32::MIN, i32::MIN).chebyshev_tiles(Pos::new(i32::MAX, i32::MAX)),
            4_294_967
        );
    }
}
