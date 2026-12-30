//! Fog-aware passability and placement queries for the AI.
//!
//! The simulation's `World::pass_grid` / `World::can_place` see every entity.
//! With `use_fog` set the AI may only treat own or currently visible entities
//! as obstacles; terrain and footprint bounds are always honoured.

use hf_core::{DefId, EntityId, PlayerId, Tile};
use hf_sim::path::{MoveLayer, PassGrid};
use hf_sim::{Entity, World, building_footprint};

use crate::state;

/// True when `entity` is own, fog is ignored, or its tile is visible.
pub(crate) fn entity_known(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    entity: &Entity,
) -> bool {
    entity.owner == player || !use_fog || world.is_visible(player, entity.pos.tile())
}

/// Neutral placement-style passability grid filtered to known entities.
///
/// Terrain always comes from the map. Hidden non-own buildings and blocking
/// resources are skipped so they cannot leak their footprint into AI choices.
pub(crate) fn pass_grid(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    layer: MoveLayer,
) -> PassGrid {
    let mut grid = PassGrid::from_map(&world.map, layer);
    for entity in world.entities.iter() {
        if !entity_known(world, player, use_fog, entity) {
            continue;
        }
        if let Some(resource) = entity.resource.as_ref()
            && world
                .data
                .node(resource.node)
                .is_some_and(|node| node.blocks)
        {
            grid.set(entity.pos.tile(), false);
        }
        if entity.building.is_none() {
            continue;
        }
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        let water_building = def.special.iter().any(|special| special == "water");
        let blocks = if layer == MoveLayer::Water {
            water_building
        } else {
            def.key != "field"
        };
        if !blocks {
            continue;
        }
        let origin = state::building_origin(def, entity.pos);
        let (top_left, bottom_right) = building_footprint(def, origin);
        for y in top_left.y..=bottom_right.y {
            for x in top_left.x..=bottom_right.x {
                grid.set(Tile { x, y }, false);
            }
        }
    }
    grid
}

/// The known building whose footprint covers `tile`, if any.
pub(crate) fn building_at_known(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    tile: Tile,
) -> Option<EntityId> {
    for entity in world.entities.iter() {
        if entity.building.is_none() || !entity_known(world, player, use_fog, entity) {
            continue;
        }
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        let origin = state::building_origin(def, entity.pos);
        let (top_left, bottom_right) = building_footprint(def, origin);
        if tile.x >= top_left.x
            && tile.x <= bottom_right.x
            && tile.y >= top_left.y
            && tile.y <= bottom_right.y
        {
            return Some(entity.id);
        }
    }
    None
}

/// True when `def` could be placed at `tile` using only the AI's knowledge.
pub(crate) fn can_place(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    def: DefId,
    tile: Tile,
) -> bool {
    let Some(building) = world.data.building(def) else {
        return false;
    };
    let (top_left, bottom_right) = building_footprint(building, tile);
    if !world.map.in_bounds(top_left) || !world.map.in_bounds(bottom_right) {
        return false;
    }
    let shore_only = building
        .special
        .iter()
        .any(|special| special == "shore_only");
    if shore_only {
        return can_place_shore(world, player, use_fog, top_left, bottom_right);
    }
    let water_building = building.special.iter().any(|special| special == "water");
    let layer = if water_building {
        MoveLayer::Water
    } else {
        MoveLayer::Land
    };
    let grid = pass_grid(world, player, use_fog, layer);
    footprint_free(world, player, use_fog, &grid, top_left, bottom_right)
}

fn footprint_free(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    grid: &PassGrid,
    top_left: Tile,
    bottom_right: Tile,
) -> bool {
    for y in top_left.y..=bottom_right.y {
        for x in top_left.x..=bottom_right.x {
            let current = Tile { x, y };
            if !grid.get(current) || building_at_known(world, player, use_fog, current).is_some() {
                return false;
            }
        }
    }
    true
}

fn can_place_shore(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    top_left: Tile,
    bottom_right: Tile,
) -> bool {
    let water = pass_grid(world, player, use_fog, MoveLayer::Water);
    for y in top_left.y..=bottom_right.y {
        for x in top_left.x..=bottom_right.x {
            let current = Tile { x, y };
            if !world
                .map
                .terrain(current)
                .is_some_and(hf_sim::Terrain::is_water)
                || !water.get(current)
                || building_at_known(world, player, use_fog, current).is_some()
            {
                return false;
            }
        }
    }
    let land = pass_grid(world, player, use_fog, MoveLayer::Land);
    let min_x = i32::from(top_left.x) - 1;
    let min_y = i32::from(top_left.y) - 1;
    let max_x = i32::from(bottom_right.x) + 1;
    let max_y = i32::from(bottom_right.y) + 1;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if x >= i32::from(top_left.x)
                && x <= i32::from(bottom_right.x)
                && y >= i32::from(top_left.y)
                && y <= i32::from(bottom_right.y)
            {
                continue;
            }
            if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y))
                && land.get(Tile { x, y })
            {
                return true;
            }
        }
    }
    false
}
