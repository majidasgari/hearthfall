//! Match setup from lobby settings and game modes (phase 19, task 18.2).

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};

use crate::map::Terrain;
use crate::match_state::{
    GameMode, GameState, HILL_HOLD_TICKS, HILL_RADIUS, MONUMENT_HOLD_TICKS, MatchSettings,
    RELICS_HOLD_TICKS, TICKS_PER_MINUTE,
};
use crate::world::{World, building_footprint, building_origin};

const PLAYER_SLOTS: usize = 8;
/// Abundance stockpile: 100 000 whole units of each resource in thousandths.
const ABUNDANCE_RESOURCES: i64 = 100_000_000;
/// Head Start stockpile: 1 000 whole units of each resource in thousandths.
const HEAD_START_RESOURCES: i64 = 1_000_000;
const EXTRA_SETTLERS: usize = 6;
const NOMAD_SETTLERS: usize = 5;

/// Applies lobby settings to a freshly spawned world.
pub fn apply_settings(world: &mut World, settings: &MatchSettings, teams: &[u8]) {
    world.settings = settings.clone();
    let vision_len = usize::from(world.map.width()) * usize::from(world.map.height());
    for (index, player) in world.players.iter_mut().enumerate() {
        if !player.active || index >= PLAYER_SLOTS {
            continue;
        }
        player.pop_limit = settings.population;
        player.era = settings.start_era;
        player.team = teams
            .get(index)
            .copied()
            .or_else(|| settings.teams.get(index).copied())
            .unwrap_or(index as u8);
        if settings.reveal_map {
            player.vision = vec![2; vision_len];
        }
    }
    let center = Tile {
        x: world.map.width() / 2,
        y: world.map.height() / 2,
    };
    let victory = &mut world.victory;
    victory.condition = settings.victory;
    victory.time_limit_ticks = u32::from(settings.time_limit_minutes) * TICKS_PER_MINUTE;
    victory.score_target = settings.score_target;
    victory.monument_hold_ticks = MONUMENT_HOLD_TICKS;
    victory.relics_hold_ticks = RELICS_HOLD_TICKS;
    victory.hill_hold_ticks = HILL_HOLD_TICKS;
    victory.hill_center = center;
    victory.hill_radius = HILL_RADIUS;
    victory.hold = [0; PLAYER_SLOTS];
    victory.hill_holder = None;
    world.treaty_ticks_left = u32::from(settings.treaty_minutes) * TICKS_PER_MINUTE;
    world.state = GameState::Running;
    world.crown_unit = [None; PLAYER_SLOTS];
}

/// Applies a game mode on top of the applied settings.
pub fn apply_mode(world: &mut World, mode: GameMode) {
    world.settings.mode = mode;
    match mode {
        GameMode::Skirmish => {}
        GameMode::Abundance => abundance(world),
        GameMode::HeadStart => head_start(world),
        GameMode::Nomad => nomad(world),
        GameMode::Crown => crown(world),
    }
}

fn abundance(world: &mut World) {
    for player in &mut world.players {
        if player.active {
            player.resources = [ABUNDANCE_RESOURCES; 4];
        }
    }
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.resource.is_some())
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        if let Some(resource) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.resource.as_mut())
        {
            resource.remaining = resource.remaining.saturating_mul(3);
            resource.max = resource.max.saturating_mul(3);
        }
    }
}

fn head_start(world: &mut World) {
    let hall_def = world.data.building_key("hall");
    let granary_def = world.data.building_key("granary");
    let sawpit_def = world.data.building_key("sawpit");
    let settler_def = world.data.unit_key("settler");
    for index in 0..world.players.len().min(PLAYER_SLOTS) {
        if !world.players[index].active {
            continue;
        }
        let owner = PlayerId(index as u8);
        world.players[index].era = 2;
        world.players[index].resources = [HEAD_START_RESOURCES; 4];
        let hall = match find_building(world, owner, "hall") {
            Some(id) => {
                complete_building(world, id);
                Some(id)
            }
            None => hall_def.and_then(|def| {
                let anchor = fallback_anchor(world, index);
                let tile = find_placeable(world, def, anchor)?;
                world.spawn_building(def, owner, tile)
            }),
        };
        let center = hall
            .and_then(|id| building_center(world, id))
            .unwrap_or_else(|| fallback_anchor(world, index));
        for (key, def) in [("granary", granary_def), ("sawpit", sawpit_def)] {
            let Some(def) = def else {
                continue;
            };
            if let Some(existing) = find_building(world, owner, key) {
                complete_building(world, existing);
                continue;
            }
            if let Some(tile) = find_placeable(world, def, center) {
                world.spawn_building(def, owner, tile);
            }
        }
        if let Some(def) = settler_def {
            for _ in 0..EXTRA_SETTLERS {
                let Some(tile) = find_unit_spot(world, center) else {
                    break;
                };
                world.spawn_unit(def, owner, Pos::tile_center(tile));
            }
        }
    }
}

fn nomad(world: &mut World) {
    let hall_def = world.data.building_key("hall");
    let settler_def = world.data.unit_key("settler");
    let mut remove = Vec::new();
    for entity in world.entities.iter() {
        let active = world
            .players
            .get(entity.owner.index())
            .is_some_and(|player| player.active);
        if !active {
            continue;
        }
        let is_hall = hall_def.is_some_and(|def| entity.def == def) && entity.building.is_some();
        let is_settler = settler_def.is_some_and(|def| entity.def == def) && entity.unit.is_some();
        if is_hall || is_settler {
            remove.push(entity.id);
        }
    }
    for id in remove {
        world.entities.remove(id);
    }
    let Some(def) = settler_def else {
        return;
    };
    let mut free = free_land_tiles(world);
    for index in 0..world.players.len().min(PLAYER_SLOTS) {
        if !world.players[index].active {
            continue;
        }
        let owner = PlayerId(index as u8);
        for _ in 0..NOMAD_SETTLERS {
            if free.is_empty() {
                break;
            }
            let pick = world.rng.below(free.len() as u32) as usize;
            let tile = free.swap_remove(pick);
            world.spawn_unit(def, owner, Pos::tile_center(tile));
        }
    }
}

fn crown(world: &mut World) {
    let Some(monarch) = world.data.unit_key("monarch") else {
        return;
    };
    world.crown_unit = [None; PLAYER_SLOTS];
    for index in 0..world.players.len().min(PLAYER_SLOTS) {
        if !world.players[index].active {
            continue;
        }
        let owner = PlayerId(index as u8);
        let hall = find_building(world, owner, "hall");
        let spot = hall
            .and_then(|id| {
                let spawn = world.spawn_point_for(id)?.tile();
                if unit_spot_free(world, spawn) {
                    Some(spawn)
                } else {
                    building_center(world, id).and_then(|center| find_unit_spot(world, center))
                }
            })
            .or_else(|| {
                let anchor = fallback_anchor(world, index);
                find_unit_spot(world, anchor)
            });
        if let Some(tile) = spot
            && let Some(id) = world.spawn_unit(monarch, owner, Pos::tile_center(tile))
            && let Some(slot) = world.crown_unit.get_mut(index)
        {
            *slot = Some(id);
        }
    }
}

/// Owned building with the given definition key, in entity slot order.
fn find_building(world: &World, owner: PlayerId, key: &str) -> Option<EntityId> {
    world.entities.iter().find_map(|entity| {
        if entity.owner != owner || entity.building.is_none() {
            return None;
        }
        world
            .data
            .building(entity.def)
            .filter(|def| def.key == key)
            .map(|_| entity.id)
    })
}

fn complete_building(world: &mut World, id: EntityId) {
    if let Some(state) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.building.as_mut())
    {
        state.build_ticks_left = 0;
    }
}

fn building_center(world: &World, id: EntityId) -> Option<Tile> {
    let entity = world.entities.get(id)?;
    let def = world.data.building(entity.def)?;
    let origin = building_origin(def, entity.pos)?;
    Some(Tile {
        x: origin.x.saturating_add(u16::from(def.w / 2)),
        y: origin.y.saturating_add(u16::from(def.h / 2)),
    })
}

/// Deterministic anchor near existing owned buildings, else a grid slot.
fn fallback_anchor(world: &World, index: usize) -> Tile {
    let owner = PlayerId(index as u8);
    for entity in world.entities.iter() {
        if entity.owner == owner
            && entity.building.is_some()
            && let Some(center) = building_center(world, entity.id)
        {
            return center;
        }
    }
    let width = world.map.width();
    let height = world.map.height();
    if width == 0 || height == 0 {
        return Tile::default();
    }
    let col = (index % 4) as u32;
    let row = (index / 4) as u32;
    let x = (u32::from(width) * (2 * col + 1) / 8).min(u32::from(width - 1)) as u16;
    let y = (u32::from(height) * (2 * row + 1) / 4).min(u32::from(height - 1)) as u16;
    Tile { x, y }
}

fn tile_at(world: &World, x: i32, y: i32) -> Option<Tile> {
    if x < 0 || y < 0 || x >= i32::from(world.map.width()) || y >= i32::from(world.map.height()) {
        return None;
    }
    Some(Tile {
        x: x as u16,
        y: y as u16,
    })
}

/// Scans rings around `near` (used as the desired building centre) for a
/// placeable top-left tile.
fn find_placeable(world: &World, def: DefId, near: Tile) -> Option<Tile> {
    let building = world.data.building(def)?;
    let start_x = i32::from(near.x) - i32::from(building.w) / 2;
    let start_y = i32::from(near.y) - i32::from(building.h) / 2;
    let max_r = i32::from(world.map.width().max(world.map.height()));
    for radius in 0..=max_r {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let Some(tile) = tile_at(world, start_x + dx, start_y + dy) else {
                    continue;
                };
                if world.can_place(def, tile) {
                    return Some(tile);
                }
            }
        }
    }
    None
}

fn terrain_passable(terrain: Terrain) -> bool {
    matches!(
        terrain,
        Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
    )
}

fn unit_spot_free(world: &World, tile: Tile) -> bool {
    if !world.map.in_bounds(tile)
        || !world.map.terrain(tile).is_some_and(terrain_passable)
        || world.building_at(tile).is_some()
    {
        return false;
    }
    !world.entities.iter().any(|entity| {
        (entity.resource.is_some() || entity.unit.is_some()) && entity.pos.tile() == tile
    })
}

fn find_unit_spot(world: &World, center: Tile) -> Option<Tile> {
    if unit_spot_free(world, center) {
        return Some(center);
    }
    let max_r = i32::from(world.map.width().max(world.map.height()));
    for radius in 1..=max_r {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let Some(tile) = tile_at(world, i32::from(center.x) + dx, i32::from(center.y) + dy)
                else {
                    continue;
                };
                if unit_spot_free(world, tile) {
                    return Some(tile);
                }
            }
        }
    }
    None
}

/// Marks every tile covered by a building footprint or a resource entity.
fn occupied_tiles(world: &World) -> Vec<bool> {
    let width = usize::from(world.map.width());
    let height = usize::from(world.map.height());
    let mut blocked = vec![false; width * height];
    let mut mark = |tile: Tile| {
        if world.map.in_bounds(tile) {
            blocked[usize::from(tile.y) * width + usize::from(tile.x)] = true;
        }
    };
    for entity in world.entities.iter() {
        if entity.resource.is_some() {
            mark(entity.pos.tile());
        }
        if entity.building.is_some()
            && let Some(def) = world.data.building(entity.def)
            && let Some(origin) = building_origin(def, entity.pos)
        {
            let (top_left, bottom_right) = building_footprint(def, origin);
            let max_x = bottom_right.x.min(world.map.width().saturating_sub(1));
            let max_y = bottom_right.y.min(world.map.height().saturating_sub(1));
            for y in top_left.y..=max_y {
                for x in top_left.x..=max_x {
                    mark(Tile { x, y });
                }
            }
        }
    }
    blocked
}

fn free_land_tiles(world: &World) -> Vec<Tile> {
    let blocked = occupied_tiles(world);
    let width = usize::from(world.map.width());
    let mut tiles = Vec::new();
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            let tile = Tile { x, y };
            let index = usize::from(y) * width + usize::from(x);
            if !blocked[index] && world.map.terrain(tile).is_some_and(terrain_passable) {
                tiles.push(tile);
            }
        }
    }
    tiles
}
