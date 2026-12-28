//! Terrain map: per-tile terrain kind and elevation, stored row-major.

use serde::{Deserialize, Serialize};

use hf_core::Tile;

/// Terrain type of a single tile. Discriminants are part of the save format.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Grass = 0,
    Dirt,
    Sand,
    Snow,
    Shallows,
    DeepWater,
    Road,
    Cliff,
}

impl Terrain {
    /// Every terrain, in discriminant order.
    pub const ALL: [Terrain; 8] = [
        Terrain::Grass,
        Terrain::Dirt,
        Terrain::Sand,
        Terrain::Snow,
        Terrain::Shallows,
        Terrain::DeepWater,
        Terrain::Road,
        Terrain::Cliff,
    ];

    /// Returns the stable one-byte discriminant.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts a one-byte discriminant back to terrain.
    pub fn from_u8(v: u8) -> Option<Terrain> {
        match v {
            0 => Some(Terrain::Grass),
            1 => Some(Terrain::Dirt),
            2 => Some(Terrain::Sand),
            3 => Some(Terrain::Snow),
            4 => Some(Terrain::Shallows),
            5 => Some(Terrain::DeepWater),
            6 => Some(Terrain::Road),
            7 => Some(Terrain::Cliff),
            _ => None,
        }
    }

    /// True for shallow and deep water.
    pub fn is_water(self) -> bool {
        matches!(self, Terrain::Shallows | Terrain::DeepWater)
    }
}

/// Row-major tile grid; `terrain` and `elevation` are indexed by `y * w + x`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map {
    w: u16,
    h: u16,
    terrain: Vec<Terrain>,
    elevation: Vec<u8>,
}

impl Map {
    /// Creates a map filled with `fill`, with all elevations at zero.
    pub fn new(w: u16, h: u16, fill: Terrain) -> Self {
        let len = usize::from(w) * usize::from(h);
        Self {
            w,
            h,
            terrain: vec![fill; len],
            elevation: vec![0; len],
        }
    }

    /// Width in tiles.
    pub fn width(&self) -> u16 {
        self.w
    }

    /// Height in tiles.
    pub fn height(&self) -> u16 {
        self.h
    }

    /// True when `t` lies inside the map.
    pub fn in_bounds(&self, t: Tile) -> bool {
        t.x < self.w && t.y < self.h
    }

    /// Terrain at `t`, or `None` when out of bounds.
    pub fn terrain(&self, t: Tile) -> Option<Terrain> {
        self.index(t).and_then(|i| self.terrain.get(i).copied())
    }

    /// Elevation at `t`, or `None` when out of bounds.
    pub fn elevation(&self, t: Tile) -> Option<u8> {
        self.index(t).and_then(|i| self.elevation.get(i).copied())
    }

    /// Sets terrain at `t`; returns `false` when out of bounds.
    pub fn set_terrain(&mut self, t: Tile, v: Terrain) -> bool {
        match self.index(t).and_then(|i| self.terrain.get_mut(i)) {
            Some(slot) => {
                *slot = v;
                true
            }
            None => false,
        }
    }

    /// Sets elevation at `t`, clamped to 0..=7; returns `false` when out of bounds.
    pub fn set_elevation(&mut self, t: Tile, v: u8) -> bool {
        match self.index(t).and_then(|i| self.elevation.get_mut(i)) {
            Some(slot) => {
                *slot = v.min(7);
                true
            }
            None => false,
        }
    }

    /// Row-major index of `t`, or `None` when out of bounds.
    fn index(&self, t: Tile) -> Option<usize> {
        if !self.in_bounds(t) {
            return None;
        }
        Some(usize::from(t.y) * usize::from(self.w) + usize::from(t.x))
    }
}

#[cfg(test)]
mod tests {
    use super::{Map, Terrain};
    use hf_core::Tile;

    fn tile(x: u16, y: u16) -> Tile {
        Tile { x, y }
    }

    #[test]
    fn bounds_match_dimensions() {
        let map = Map::new(4, 3, Terrain::Grass);
        assert_eq!(map.width(), 4);
        assert_eq!(map.height(), 3);
        assert!(map.in_bounds(tile(0, 0)));
        assert!(map.in_bounds(tile(3, 0)));
        assert!(map.in_bounds(tile(0, 2)));
        assert!(map.in_bounds(tile(3, 2)));
        assert!(!map.in_bounds(tile(4, 0)));
        assert!(!map.in_bounds(tile(0, 3)));
        assert!(!map.in_bounds(tile(4, 3)));
        assert!(!map.in_bounds(tile(u16::MAX, u16::MAX)));
    }

    #[test]
    fn zero_sized_maps_have_no_tiles() {
        for (w, h) in [(0, 0), (0, 5), (5, 0)] {
            let mut map = Map::new(w, h, Terrain::Grass);
            assert_eq!(map.width(), w);
            assert_eq!(map.height(), h);
            assert!(!map.in_bounds(tile(0, 0)));
            assert_eq!(map.terrain(tile(0, 0)), None);
            assert_eq!(map.elevation(tile(0, 0)), None);
            assert!(!map.set_terrain(tile(0, 0), Terrain::Dirt));
            assert!(!map.set_elevation(tile(0, 0), 2));
            assert!(!map.in_bounds(tile(u16::MAX, u16::MAX)));
        }
    }

    #[test]
    fn terrain_and_elevation_round_trip() {
        let mut map = Map::new(4, 2, Terrain::Grass);
        assert_eq!(map.terrain(tile(0, 0)), Some(Terrain::Grass));
        assert_eq!(map.elevation(tile(0, 0)), Some(0));

        for (i, terrain) in Terrain::ALL.into_iter().enumerate() {
            let at = tile(i as u16 % 4, i as u16 / 4);
            assert!(map.set_terrain(at, terrain));
            assert!(map.set_elevation(at, i as u8 % 8));
        }
        for (i, terrain) in Terrain::ALL.into_iter().enumerate() {
            let at = tile(i as u16 % 4, i as u16 / 4);
            assert_eq!(map.terrain(at), Some(terrain));
            assert_eq!(map.elevation(at), Some(i as u8 % 8));
        }
    }

    #[test]
    fn out_of_bounds_access_is_safe() {
        let mut map = Map::new(2, 2, Terrain::Grass);
        let outside = [
            tile(2, 0),
            tile(0, 2),
            tile(2, 2),
            tile(u16::MAX, 0),
            tile(0, u16::MAX),
            tile(u16::MAX, u16::MAX),
        ];
        for at in outside {
            assert!(!map.in_bounds(at));
            assert_eq!(map.terrain(at), None);
            assert_eq!(map.elevation(at), None);
            assert!(!map.set_terrain(at, Terrain::Sand));
            assert!(!map.set_elevation(at, 4));
        }
        assert_eq!(map.terrain(tile(0, 0)), Some(Terrain::Grass));
        assert_eq!(map.elevation(tile(0, 0)), Some(0));
    }

    #[test]
    fn tile_arithmetic_uses_saturating_steps() {
        let mut map = Map::new(4, 3, Terrain::Grass);
        let origin = tile(0, 0);
        let clamped = tile(origin.x.saturating_sub(1), origin.y.saturating_sub(1));
        assert_eq!(clamped, origin);
        assert!(map.in_bounds(clamped));

        let edge = tile(map.width() - 1, map.height() - 1);
        assert!(map.in_bounds(edge));
        let past_x = tile(edge.x.saturating_add(1), edge.y);
        let past_y = tile(edge.x, edge.y.saturating_add(1));
        assert!(!map.in_bounds(past_x));
        assert!(!map.in_bounds(past_y));
        assert_eq!(map.terrain(past_x), None);
        assert_eq!(map.elevation(past_y), None);
        assert!(!map.set_terrain(past_x, Terrain::Sand));
        assert!(!map.set_elevation(past_y, 2));

        let extreme = tile(u16::MAX, u16::MAX);
        assert_eq!(extreme.x.saturating_add(1), u16::MAX);
        assert!(!map.in_bounds(extreme));
        assert_eq!(map.terrain(extreme), None);
    }

    #[test]
    fn malformed_maps_never_panic() {
        let short = tile(0, 0);
        let missing = tile(1, 1);
        let mut map = Map {
            w: 2,
            h: 2,
            terrain: vec![Terrain::Grass],
            elevation: Vec::new(),
        };
        assert!(map.in_bounds(short));
        assert_eq!(map.terrain(short), Some(Terrain::Grass));
        assert_eq!(map.elevation(short), None);
        assert!(map.in_bounds(missing));
        assert_eq!(map.terrain(missing), None);
        assert_eq!(map.elevation(missing), None);
        assert!(!map.set_terrain(missing, Terrain::Dirt));
        assert!(!map.set_elevation(missing, 3));
        assert!(map.set_terrain(short, Terrain::Road));
        assert_eq!(map.terrain(tile(0, 0)), Some(Terrain::Road));
        assert!(!map.in_bounds(tile(2, 0)));
        assert_eq!(map.terrain(tile(2, 0)), None);

        let mut long = Map {
            w: 1,
            h: 1,
            terrain: vec![Terrain::Snow; 5],
            elevation: vec![7; 5],
        };
        assert_eq!(long.terrain(short), Some(Terrain::Snow));
        assert_eq!(long.elevation(short), Some(7));
        assert_eq!(long.terrain(tile(1, 0)), None);
        assert_eq!(long.elevation(tile(1, 0)), None);
        assert!(!long.set_elevation(tile(1, 0), 1));
    }

    #[test]
    fn postcard_round_trip_preserves_map() {
        let mut map = Map::new(3, 2, Terrain::Grass);
        assert!(map.set_terrain(tile(1, 0), Terrain::DeepWater));
        assert!(map.set_terrain(tile(2, 1), Terrain::Cliff));
        assert!(map.set_elevation(tile(0, 1), 5));
        assert!(map.set_elevation(tile(1, 0), 2));

        let bytes = postcard::to_allocvec(&map).expect("encode map");
        let decoded: Map = postcard::from_bytes(&bytes).expect("decode map");
        assert_eq!(decoded, map);
        assert_eq!(decoded.width(), 3);
        assert_eq!(decoded.height(), 2);
        assert_eq!(decoded.terrain(tile(1, 0)), Some(Terrain::DeepWater));
        assert_eq!(decoded.terrain(tile(2, 1)), Some(Terrain::Cliff));
        assert_eq!(decoded.elevation(tile(0, 1)), Some(5));
        assert_eq!(decoded.elevation(tile(1, 0)), Some(2));
        assert_eq!(decoded.terrain(tile(3, 0)), None);
    }

    #[test]
    fn terrain_codes_round_trip() {
        let ordered = [
            Terrain::Grass,
            Terrain::Dirt,
            Terrain::Sand,
            Terrain::Snow,
            Terrain::Shallows,
            Terrain::DeepWater,
            Terrain::Road,
            Terrain::Cliff,
        ];
        assert_eq!(Terrain::ALL, ordered);
        for (i, terrain) in Terrain::ALL.into_iter().enumerate() {
            assert_eq!(terrain.as_u8(), i as u8);
            assert_eq!(Terrain::from_u8(terrain.as_u8()), Some(terrain));
        }
        assert_eq!(Terrain::from_u8(8), None);
        assert_eq!(Terrain::from_u8(u8::MAX), None);
    }

    #[test]
    fn only_shallows_and_deep_water_are_water() {
        let water: Vec<Terrain> = Terrain::ALL
            .into_iter()
            .filter(|terrain| terrain.is_water())
            .collect();
        assert_eq!(water.as_slice(), &[Terrain::Shallows, Terrain::DeepWater]);
        assert!(!Terrain::Grass.is_water());
    }

    #[test]
    fn set_elevation_clamps_to_seven() {
        let mut map = Map::new(1, 1, Terrain::Grass);
        for raw in [0, 1, 6, 7, 8, 42, u8::MAX] {
            assert!(map.set_elevation(tile(0, 0), raw));
            assert_eq!(map.elevation(tile(0, 0)), Some(raw.min(7)));
        }
    }
}
