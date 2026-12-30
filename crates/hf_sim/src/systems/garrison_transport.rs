//! Transport-ship garrison support: ferries board land units within one tile and
//! unload them onto the nearest land-passable tile.

use hf_core::{EntityId, PlayerId, Pos, Tile};

use crate::entity::{Entity, Order, Route};
use crate::path::MoveLayer;
use crate::world::World;

/// Capacity of a transport ship.
const TRANSPORT_CAPACITY: usize = 10;
/// Chebyshev tiles within which a land unit may board a transport.
const TRANSPORT_REACH: i32 = 1;
/// Special tag that keeps a unit (the Ram) out of garrisons.
const CARRY_INFANTRY: &str = "carry_infantry";

/// True when `id` is a transport ship unit, alive or dead.
pub(super) fn is_transport_unit(world: &World, id: EntityId) -> bool {
    let Some(entity) = world.entities.get(id) else {
        return false;
    };
    if entity.building.is_some() || entity.unit.is_none() {
        return false;
    }
    world
        .data
        .unit(entity.def)
        .is_some_and(|def| def.special.iter().any(|special| special == "transport"))
}

/// True when `id` is a live own-style transport ship rather than a building.
pub(super) fn is_transport_target(world: &World, id: EntityId) -> bool {
    world.entities.get(id).is_some_and(|entity| entity.hp > 0) && is_transport_unit(world, id)
}

/// Number of units currently carried by a transport.
fn transport_len(world: &World, target: EntityId) -> usize {
    world
        .entities
        .get(target)
        .and_then(|entity| entity.unit.as_ref())
        .map_or(0, |unit| unit.garrison.len())
}

/// Position of a land unit eligible to board a transport.
fn passenger_position(
    world: &World,
    issuer: PlayerId,
    unit: EntityId,
    target: EntityId,
) -> Option<Pos> {
    if unit == target {
        return None;
    }
    let entity = world.entities.get(unit)?;
    let state = entity.unit.as_ref()?;
    let def = world.data.unit(entity.def)?;
    if entity.owner != issuer || entity.hp <= 0 || state.garrisoned.is_some() {
        return None;
    }
    if def.tags.iter().any(|tag| tag == "ship")
        || def.special.iter().any(|special| special == CARRY_INFANTRY)
    {
        return None;
    }
    Some(entity.pos)
}

/// Takes one land unit aboard `target`, saving its order.
fn enter_transport(world: &mut World, target: EntityId, target_pos: Pos, unit_id: EntityId) {
    let Some(entity) = world.entities.get_mut(unit_id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    let saved = unit.order;
    if !matches!(saved, Order::Gather { .. }) {
        unit.gather = None;
    }
    unit.saved_order = Some(saved);
    unit.order = Order::Idle;
    unit.clear_queued_orders();
    unit.speed_cap = 0;
    unit.garrisoned = Some(target);
    unit.moving = false;
    unit.dest = target_pos;
    unit.route = Route::None;
    unit.path.clear();
    unit.target = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
    entity.pos = target_pos;
    if let Some(carrier) = world
        .entities
        .get_mut(target)
        .and_then(|entity| entity.unit.as_mut())
    {
        carrier.garrison.push(unit_id);
    }
}

/// `Command::Garrison` onto a transport ship: land units within one tile, up to 10.
pub(super) fn garrison_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
) -> bool {
    let Some(entity) = world.entities.get(target) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some(def) = world.data.unit(entity.def) else {
        return false;
    };
    if !def.special.iter().any(|special| special == "transport") {
        return false;
    }
    let target_pos = entity.pos;
    let mut seen: Vec<EntityId> = Vec::new();
    let mut entered = false;
    for &unit_id in units {
        if seen.contains(&unit_id) {
            continue;
        }
        seen.push(unit_id);
        if transport_len(world, target) >= TRANSPORT_CAPACITY {
            break;
        }
        let Some(pos) = passenger_position(world, issuer, unit_id, target) else {
            continue;
        };
        if pos.chebyshev_tiles(target_pos) > TRANSPORT_REACH {
            continue;
        }
        enter_transport(world, target, target_pos, unit_id);
        entered = true;
    }
    entered
}

/// `Command::Ungarrison` on a transport: unload everyone onto the nearest land tile.
pub(super) fn ungarrison_command(world: &mut World, issuer: PlayerId, target: EntityId) -> bool {
    let Some(entity) = world.entities.get(target) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some(unit) = entity.unit.as_ref() else {
        return false;
    };
    if unit.garrison.is_empty() {
        return false;
    }
    let from = entity.pos.tile();
    let Some(tile) = nearest_land_tile(world, issuer, from) else {
        return false;
    };
    let spawn = Pos::tile_center(tile);
    eject_occupants(world, target, spawn)
}

/// Ejects a dying transport's passengers onto the nearest land tile.
pub(super) fn eject_before_death(world: &mut World, target: EntityId) {
    let Some(entity) = world.entities.get(target) else {
        return;
    };
    let Some(unit) = entity.unit.as_ref() else {
        return;
    };
    if unit.garrison.is_empty() {
        return;
    }
    let (owner, from) = (entity.owner, entity.pos.tile());
    let tile = nearest_land_tile(world, owner, from).unwrap_or(from);
    eject_occupants(world, target, Pos::tile_center(tile));
}

/// Clears stale entries from a transport's occupant list.
pub(super) fn clean(world: &mut World, target: EntityId) {
    let live: Vec<EntityId> = world
        .entities
        .get(target)
        .and_then(|entity| entity.unit.as_ref())
        .map(|unit| {
            unit.garrison
                .iter()
                .copied()
                .filter(|&unit_id| {
                    world
                        .entities
                        .get(unit_id)
                        .and_then(|entity| entity.unit.as_ref())
                        .is_some_and(|unit| unit.garrisoned == Some(target))
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(unit) = world
        .entities
        .get_mut(target)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.garrison = live;
    }
}

/// Deterministic nearest land-passable tile scan: Chebyshev rings, row-major inside.
fn nearest_land_tile(world: &World, player: PlayerId, from: Tile) -> Option<Tile> {
    let grid = world.pass_grid_for(player, MoveLayer::Land);
    let max_r = i32::from(world.map.width().max(world.map.height()));
    for radius in 0..=max_r {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let (Ok(x), Ok(y)) = (
                    u16::try_from(i32::from(from.x) + dx),
                    u16::try_from(i32::from(from.y) + dy),
                ) else {
                    continue;
                };
                let tile = Tile { x, y };
                if grid.get(tile) {
                    return Some(tile);
                }
            }
        }
    }
    None
}

/// Ejects all listed occupants to `spawn`, restoring their saved orders.
fn eject_occupants(world: &mut World, target: EntityId, spawn: Pos) -> bool {
    let listed: Vec<EntityId> = world
        .entities
        .get(target)
        .and_then(|entity| entity.unit.as_ref())
        .map(|unit| unit.garrison.clone())
        .unwrap_or_default();
    if let Some(unit) = world
        .entities
        .get_mut(target)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.garrison.clear();
    }
    let mut ejected = false;
    for unit_id in listed {
        let Some(entity) = world.entities.get_mut(unit_id) else {
            continue;
        };
        if entity
            .unit
            .as_ref()
            .is_none_or(|unit| unit.garrisoned != Some(target))
        {
            continue;
        }
        restore_passenger(entity, spawn);
        ejected = true;
    }
    ejected
}

/// Restores one passenger's order and places it at `spawn`.
fn restore_passenger(entity: &mut Entity, spawn: Pos) {
    entity.pos = spawn;
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    let order = unit.saved_order.take().unwrap_or(Order::Idle);
    unit.order = order;
    if !matches!(order, Order::Gather { .. }) {
        unit.gather = None;
    }
    unit.garrisoned = None;
    unit.dest = spawn;
    unit.moving = false;
    unit.route = Route::None;
    unit.path.clear();
    unit.target = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
}
