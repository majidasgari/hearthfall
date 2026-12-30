//! Deterministic building placement with clearance and spawn-tile safety.

use hf_core::{DefId, PlayerId, Tile};
use hf_data::BuildingDef;
use hf_sim::path::MoveLayer;
use hf_sim::{World, building_footprint};

use crate::state;

const SEARCH_RADIUS: i32 = 24;

/// First free tile in a deterministic spiral around `center`, fog-aware.
pub(crate) fn find_build_tile_for(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    def: DefId,
    center: Tile,
) -> Option<Tile> {
    let building = world.data.building(def)?;
    let width = i32::from(world.map.width());
    let height = i32::from(world.map.height());
    let (cx, cy) = (i32::from(center.x), i32::from(center.y));
    let land = crate::fog_view::pass_grid(world, player, use_fog, MoveLayer::Land);
    let spawn_tiles = reserved_spawn_tiles(world, player, use_fog);
    for radius in 0..=SEARCH_RADIUS {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() != radius && dy.abs() != radius {
                    continue;
                }
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= width || y >= height {
                    continue;
                }
                let tile = Tile {
                    x: x as u16,
                    y: y as u16,
                };
                if crate::fog_view::can_place(world, player, use_fog, def, tile)
                    && !unit_on_footprint(world, player, use_fog, building, tile)
                    && !placement_near_tusker(world, player, use_fog, building, tile)
                    && has_clearance(world, player, use_fog, &land, &spawn_tiles, building, tile)
                {
                    return Some(tile);
                }
            }
        }
    }
    None
}

/// Spawn tiles of every training building, which new buildings must not cover.
fn reserved_spawn_tiles(world: &World, player: PlayerId, use_fog: bool) -> Vec<Tile> {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.building.is_some()
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| !def.trains.is_empty())
                && (entity.owner == player
                    || !use_fog
                    || world.is_visible(player, entity.pos.tile()))
        })
        .filter_map(|entity| world.spawn_point_for(entity.id).map(|pos| pos.tile()))
        .collect()
}

/// True when the footprint can be worked from, keeps training spawn tiles open
/// and covers no existing building's spawn tile.
fn has_clearance(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    land: &hf_sim::path::PassGrid,
    spawn_tiles: &[Tile],
    building: &BuildingDef,
    tile: Tile,
) -> bool {
    let (top_left, bottom_right) = building_footprint(building, tile);
    if spawn_tiles.iter().any(|t| {
        t.x >= top_left.x && t.x <= bottom_right.x && t.y >= top_left.y && t.y <= bottom_right.y
    }) {
        return false;
    }
    if !building.trains.is_empty() {
        let sx = top_left.x.saturating_add(u16::from(building.w) / 2);
        let sy = top_left.y.saturating_add(u16::from(building.h));
        let spawn = Tile { x: sx, y: sy };
        if !world.map.in_bounds(spawn)
            || !land.get(spawn)
            || building_blocks(world, player, use_fog, spawn)
        {
            return false;
        }
    }
    let mut open = 0;
    for y in i32::from(top_left.y) - 1..=i32::from(bottom_right.y) + 1 {
        for x in i32::from(top_left.x) - 1..=i32::from(bottom_right.x) + 1 {
            let inside = x >= i32::from(top_left.x)
                && x <= i32::from(bottom_right.x)
                && y >= i32::from(top_left.y)
                && y <= i32::from(bottom_right.y);
            if inside {
                continue;
            }
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            let at = Tile { x, y };
            if land.get(at) && !building_blocks(world, player, use_fog, at) {
                open += 1;
            }
        }
    }
    building.key == "field" || open >= 2
}

fn placement_near_tusker(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    building: &BuildingDef,
    tile: Tile,
) -> bool {
    let (top_left, bottom_right) = building_footprint(building, tile);
    for y in i32::from(top_left.y) - 1..=i32::from(bottom_right.y) + 1 {
        for x in i32::from(top_left.x) - 1..=i32::from(bottom_right.x) + 1 {
            if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y))
                && state::near_tusker(world, player, use_fog, Tile { x, y }, 4)
            {
                return true;
            }
        }
    }
    false
}

/// True when a known building on `tile` should block placement for `player`.
/// Hidden enemy buildings are ignored when fog is in use.
fn building_blocks(world: &World, player: PlayerId, use_fog: bool, tile: Tile) -> bool {
    crate::fog_view::building_at_known(world, player, use_fog, tile).is_some()
}

fn unit_on_footprint(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    building: &BuildingDef,
    tile: Tile,
) -> bool {
    let (top_left, bottom_right) = building_footprint(building, tile);
    world.entities.iter().any(|entity| {
        let Some(unit) = entity.unit.as_ref() else {
            return false;
        };
        if unit.garrisoned.is_some() || world.data.unit(entity.def).is_none() {
            return false;
        }
        let at = entity.pos.tile();
        if entity.owner != player && use_fog && !world.is_visible(player, at) {
            return false;
        }
        at.x >= top_left.x && at.x <= bottom_right.x && at.y >= top_left.y && at.y <= bottom_right.y
    })
}
