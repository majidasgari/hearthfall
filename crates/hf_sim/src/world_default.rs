//! Embedded default data and diplomacy for new worlds.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use hf_core::{Pos, Tile};
use hf_data::{BuildingDef, GameData, load_default};

use crate::command::Relation;

/// Default diplomacy: every player hostile to every other, allied with itself.
pub(crate) fn default_diplomacy() -> [[Relation; 8]; 8] {
    let mut matrix = [[Relation::Enemy; 8]; 8];
    for (index, row) in matrix.iter_mut().enumerate() {
        row[index] = Relation::Ally;
    }
    matrix
}

/// The embedded default definitions, loaded once and cloned per world.
pub(crate) fn default_data() -> GameData {
    static EMBEDDED: OnceLock<GameData> = OnceLock::new();
    EMBEDDED
        .get_or_init(|| {
            load_default().unwrap_or_else(|_| GameData {
                defs: Vec::new(),
                unit_ids: BTreeMap::new(),
                building_ids: BTreeMap::new(),
                node_ids: BTreeMap::new(),
                tech_ids: BTreeMap::new(),
                faction_ids: BTreeMap::new(),
            })
        })
        .clone()
}

/// Inclusive `(top_left, bottom_right)` tile footprint of `def` placed with its
/// top-left tile at `tile`.
pub fn building_footprint(def: &BuildingDef, tile: Tile) -> (Tile, Tile) {
    let last_x = tile.x.saturating_add(u16::from(def.w).saturating_sub(1));
    let last_y = tile.y.saturating_add(u16::from(def.h).saturating_sub(1));
    (
        tile,
        Tile {
            x: last_x,
            y: last_y,
        },
    )
}

/// Top-left tile of a building whose centre position is `pos`, or `None` when
/// the position does not decode to a tile coordinate.
pub(crate) fn building_origin(def: &BuildingDef, pos: Pos) -> Option<Tile> {
    let x = (i64::from(pos.x) - i64::from(def.w) * 500).div_euclid(1000);
    let y = (i64::from(pos.y) - i64::from(def.h) * 500).div_euclid(1000);
    Some(Tile {
        x: u16::try_from(x).ok()?,
        y: u16::try_from(y).ok()?,
    })
}
