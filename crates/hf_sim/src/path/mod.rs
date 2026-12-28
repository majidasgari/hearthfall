//! Path finding core: passability grid, A*, request queue and flow fields.

pub mod astar;
pub mod flowfield;
pub mod queue;

use hf_core::Tile;
use serde::{Deserialize, Serialize};

use crate::map::{Map, Terrain};

/// Neighbour order used by A*, flow fields and movement: E, SE, S, SW, W, NW, N, NE.
pub const DIRS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// Movement domain of a unit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MoveLayer {
    Land = 0,
    Water = 1,
    Amphibious = 2,
}

impl MoveLayer {
    /// Stable one-byte code (same order as the discriminants).
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts a one-byte code back to a layer.
    pub fn from_u8(v: u8) -> Option<MoveLayer> {
        match v {
            0 => Some(MoveLayer::Land),
            1 => Some(MoveLayer::Water),
            2 => Some(MoveLayer::Amphibious),
            _ => None,
        }
    }
}

/// Whether a terrain can be entered by a unit of `layer`.
///
/// Land: Grass, Dirt, Sand, Snow, Road. Water: Shallows, DeepWater. Amphibious: everything
/// except Cliff.
pub fn terrain_passable(t: Terrain, layer: MoveLayer) -> bool {
    match layer {
        MoveLayer::Land => matches!(
            t,
            Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
        ),
        MoveLayer::Water => matches!(t, Terrain::Shallows | Terrain::DeepWater),
        MoveLayer::Amphibious => t != Terrain::Cliff,
    }
}

/// Layer of a unit definition: tag `ship` wins over special `amphibious`.
pub fn layer_for(def: &hf_data::UnitDef) -> MoveLayer {
    if def.tags.iter().any(|tag| tag == "ship") {
        MoveLayer::Water
    } else if def.special.iter().any(|s| s == "amphibious") {
        MoveLayer::Amphibious
    } else {
        MoveLayer::Land
    }
}

/// A passability grid for one layer: 1 = passable, 0 = blocked.
///
/// Out of bounds and missing cells are always blocked. The extra `layer` field records which
/// movement domain the grid was built for; it is part of the serialized state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassGrid {
    pub w: u16,
    pub h: u16,
    /// The layer this grid was built for. The closed contract only lists w/h/cell;
    /// the parent's DECISIONS entry records this extra field. from_map sets it.
    pub layer: MoveLayer,
    pub cell: Vec<u8>,
}

impl PassGrid {
    /// Builds the terrain-only passability grid for `layer`.
    pub fn from_map(map: &Map, layer: MoveLayer) -> Self {
        let w = map.width();
        let h = map.height();
        let mut cell = Vec::with_capacity(usize::from(w) * usize::from(h));
        for y in 0..h {
            for x in 0..w {
                let passable = map
                    .terrain(Tile { x, y })
                    .is_some_and(|t| terrain_passable(t, layer));
                cell.push(u8::from(passable));
            }
        }
        Self { w, h, layer, cell }
    }

    /// True only when `t` is inside the grid and its cell is set.
    pub fn get(&self, t: Tile) -> bool {
        self.index(t)
            .and_then(|i| self.cell.get(i))
            .is_some_and(|&c| c != 0)
    }

    /// Sets one cell; out of bounds and missing cells are ignored.
    pub fn set(&mut self, t: Tile, passable: bool) {
        if let Some(slot) = self.index(t).and_then(|i| self.cell.get_mut(i)) {
            *slot = u8::from(passable);
        }
    }

    /// Row-major index `y * w + x`, or `None` when `t` is out of bounds.
    pub fn index(&self, t: Tile) -> Option<usize> {
        if t.x >= self.w || t.y >= self.h {
            return None;
        }
        Some(usize::from(t.y) * usize::from(self.w) + usize::from(t.x))
    }

    /// Neighbour tile in [`DIRS`] direction `dir` (0..=7); `None` if out of bounds or bad dir.
    pub fn neighbour(&self, t: Tile, dir: u8) -> Option<Tile> {
        let (dx, dy) = *DIRS.get(usize::from(dir))?;
        let nx = i32::from(t.x) + dx;
        let ny = i32::from(t.y) + dy;
        if nx < 0 || ny < 0 || nx >= i32::from(self.w) || ny >= i32::from(self.h) {
            return None;
        }
        Some(Tile {
            x: nx as u16,
            y: ny as u16,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(x: u16, y: u16) -> Tile {
        Tile { x, y }
    }

    #[test]
    fn terrain_rules_per_layer() {
        for t in Terrain::ALL {
            let land = matches!(
                t,
                Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
            );
            let water = matches!(t, Terrain::Shallows | Terrain::DeepWater);
            assert_eq!(terrain_passable(t, MoveLayer::Land), land, "{t:?}");
            assert_eq!(terrain_passable(t, MoveLayer::Water), water, "{t:?}");
            assert_eq!(
                terrain_passable(t, MoveLayer::Amphibious),
                t != Terrain::Cliff,
                "{t:?}"
            );
        }
        assert!(terrain_passable(Terrain::Road, MoveLayer::Land));
        assert!(!terrain_passable(Terrain::DeepWater, MoveLayer::Land));
        assert!(!terrain_passable(Terrain::Cliff, MoveLayer::Amphibious));
    }

    #[test]
    fn layer_codes_round_trip_and_sort() {
        assert_eq!(MoveLayer::Land.as_u8(), 0);
        assert_eq!(MoveLayer::Water.as_u8(), 1);
        assert_eq!(MoveLayer::Amphibious.as_u8(), 2);
        assert_eq!(MoveLayer::from_u8(0), Some(MoveLayer::Land));
        assert_eq!(MoveLayer::from_u8(1), Some(MoveLayer::Water));
        assert_eq!(MoveLayer::from_u8(2), Some(MoveLayer::Amphibious));
        assert_eq!(MoveLayer::from_u8(3), None);
        assert_eq!(MoveLayer::from_u8(u8::MAX), None);
        assert!(MoveLayer::Land < MoveLayer::Water);
        assert!(MoveLayer::Water < MoveLayer::Amphibious);
    }

    #[test]
    fn layer_for_reads_tags_and_specials() {
        let data = hf_data::load_default().expect("embedded data loads");
        let settler = data
            .unit_key("settler")
            .and_then(|id| data.unit(id))
            .expect("settler exists");
        assert_eq!(layer_for(settler), MoveLayer::Land);

        let ship = data
            .units()
            .find(|u| u.tags.iter().any(|t| t == "ship"))
            .expect("a ship unit exists");
        assert_eq!(layer_for(ship), MoveLayer::Water);

        let mut amphibious = settler.clone();
        amphibious.special.push("amphibious".to_string());
        assert_eq!(layer_for(&amphibious), MoveLayer::Amphibious);

        let mut both = amphibious.clone();
        both.tags.push("ship".to_string());
        assert_eq!(
            layer_for(&both),
            MoveLayer::Water,
            "ship tag takes priority"
        );
    }

    #[test]
    fn from_map_marks_cells_per_layer() {
        let mut map = Map::new(4, 2, Terrain::Grass);
        assert!(map.set_terrain(tile(1, 0), Terrain::Cliff));
        assert!(map.set_terrain(tile(2, 1), Terrain::Shallows));
        assert!(map.set_terrain(tile(3, 0), Terrain::DeepWater));

        let land = PassGrid::from_map(&map, MoveLayer::Land);
        assert_eq!((land.w, land.h), (4, 2));
        assert_eq!(land.layer, MoveLayer::Land);
        assert_eq!(land.cell.len(), 8);
        assert!(land.get(tile(0, 0)));
        assert!(!land.get(tile(1, 0)));
        assert!(!land.get(tile(2, 1)));
        assert!(!land.get(tile(3, 0)));
        assert!(!land.get(tile(4, 0)), "out of bounds is blocked");

        let water = PassGrid::from_map(&map, MoveLayer::Water);
        assert_eq!(water.layer, MoveLayer::Water);
        assert!(!water.get(tile(0, 0)));
        assert!(water.get(tile(2, 1)));
        assert!(water.get(tile(3, 0)));
        assert!(!water.get(tile(1, 0)));

        let amphibious = PassGrid::from_map(&map, MoveLayer::Amphibious);
        assert_eq!(amphibious.layer, MoveLayer::Amphibious);
        assert!(amphibious.get(tile(0, 0)));
        assert!(!amphibious.get(tile(1, 0)));
        assert!(amphibious.get(tile(2, 1)));
    }

    #[test]
    fn grid_accessors_and_bounds() {
        let mut grid = PassGrid::from_map(&Map::new(4, 3, Terrain::Grass), MoveLayer::Land);
        assert_eq!(grid.index(tile(0, 0)), Some(0));
        assert_eq!(grid.index(tile(3, 2)), Some(11));
        assert_eq!(grid.index(tile(4, 0)), None);
        assert_eq!(grid.index(tile(0, 3)), None);
        assert_eq!(grid.index(tile(u16::MAX, u16::MAX)), None);

        grid.set(tile(1, 1), false);
        assert!(!grid.get(tile(1, 1)));
        grid.set(tile(1, 1), true);
        assert!(grid.get(tile(1, 1)));
        grid.set(tile(9, 9), false);
        assert!(!grid.get(tile(9, 9)));

        let mut short = PassGrid {
            w: 2,
            h: 2,
            layer: MoveLayer::Land,
            cell: vec![1],
        };
        assert!(short.get(tile(0, 0)));
        assert!(!short.get(tile(1, 1)), "missing cell counts as blocked");
        short.set(tile(1, 1), true);
        assert!(!short.get(tile(1, 1)), "missing cell cannot be set");
    }

    #[test]
    fn neighbour_follows_dirs_order() {
        let grid = PassGrid::from_map(&Map::new(5, 4, Terrain::Grass), MoveLayer::Land);
        let origin = tile(2, 2);
        let expected = [
            tile(3, 2),
            tile(3, 3),
            tile(2, 3),
            tile(1, 3),
            tile(1, 2),
            tile(1, 1),
            tile(2, 1),
            tile(3, 1),
        ];
        for (dir, want) in expected.into_iter().enumerate() {
            assert_eq!(grid.neighbour(origin, dir as u8), Some(want), "dir {dir}");
        }
        assert_eq!(grid.neighbour(tile(0, 0), 0), Some(tile(1, 0)));
        assert_eq!(grid.neighbour(tile(0, 0), 4), None);
        assert_eq!(grid.neighbour(tile(0, 0), 5), None);
        assert_eq!(grid.neighbour(tile(0, 0), 1), Some(tile(1, 1)));
        assert_eq!(grid.neighbour(tile(4, 3), 0), None);
        assert_eq!(grid.neighbour(tile(4, 3), 1), None);
        assert_eq!(grid.neighbour(tile(4, 3), 4), Some(tile(3, 3)));
        assert_eq!(grid.neighbour(origin, 8), None);
        assert_eq!(grid.neighbour(origin, u8::MAX), None);
    }

    #[test]
    fn pass_grid_postcard_round_trip() {
        let mut grid = PassGrid::from_map(&Map::new(3, 2, Terrain::Grass), MoveLayer::Amphibious);
        grid.set(tile(1, 1), false);
        let bytes = postcard::to_allocvec(&grid).expect("encode grid");
        let decoded: PassGrid = postcard::from_bytes(&bytes).expect("decode grid");
        assert_eq!(decoded, grid);
        assert_eq!(decoded.layer, MoveLayer::Amphibious);
    }
}
