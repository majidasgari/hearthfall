//! Relic pickup, Abbey deposit and per-tick relic gold income (task 14.2).

use hf_core::{EntityId, PlayerId, Pos, Resource};

use crate::entity::{Order, Route};
use crate::event::SimEvent;
use crate::world::World;

/// Gold income per deposited relic per tick: 0.5 gold/s / 20 ticks = 25 thousandths.
pub const RELIC_GOLD_PER_TICK: i64 = 25;

/// Runs one tick of relic handling and Abbey relic income.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    pickup_and_deposit(world, events);
    income(world);
}

fn is_relic(world: &World, id: EntityId) -> bool {
    world
        .entities
        .get(id)
        .and_then(|entity| entity.resource.as_ref())
        .and_then(|resource| world.data.node(resource.node))
        .is_some_and(|node| node.key == "relic")
}

fn has_special(world: &World, def: hf_core::DefId, key: &str) -> bool {
    world
        .data
        .unit(def)
        .is_some_and(|def| def.special.iter().any(|special| special == key))
}

fn pickup_and_deposit(world: &mut World, events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.hp > 0
                && has_special(world, entity.def, "carry_relic")
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        let Some((pos, carrying, order)) = world.entities.get(id).and_then(|entity| {
            let unit = entity.unit.as_ref()?;
            Some((entity.pos, unit.carrying_relic, unit.order))
        }) else {
            continue;
        };
        if carrying {
            try_deposit(world, id, pos);
            continue;
        }
        if let Order::Gather { target } = order
            && is_relic(world, target)
        {
            try_pickup(world, id, pos, target, events);
        }
    }
}

fn try_pickup(
    world: &mut World,
    id: EntityId,
    pos: Pos,
    relic: EntityId,
    events: &mut Vec<SimEvent>,
) {
    let Some(relic_pos) = world.entities.get(relic).map(|entity| entity.pos) else {
        idle(world, id);
        return;
    };
    if pos.chebyshev_tiles(relic_pos) <= 1 {
        world.entities.remove(relic);
        events.push(SimEvent::Died { id: relic });
        if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
            unit.carrying_relic = true;
            unit.order = Order::Idle;
            unit.gather = None;
            unit.moving = false;
            unit.dest = pos;
            unit.route = Route::None;
            unit.path.clear();
        }
    } else if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
        if unit.dest != relic_pos {
            unit.dest = relic_pos;
            unit.route = Route::None;
            unit.path.clear();
        }
        unit.moving = true;
    }
}

fn try_deposit(world: &mut World, id: EntityId, pos: Pos) {
    let Some(owner) = id_owner(world, id) else {
        return;
    };
    let Some((abbey, abbey_pos, dist)) = nearest_abbey(world, owner, pos) else {
        return;
    };
    if dist > 1 {
        let idle = world
            .entities
            .get(id)
            .and_then(|entity| entity.unit.as_ref())
            .is_some_and(|unit| unit.order == Order::Idle);
        if idle && let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
            if unit.dest != abbey_pos {
                unit.dest = abbey_pos;
                unit.route = Route::None;
                unit.path.clear();
            }
            unit.moving = true;
        }
        return;
    }
    if let Some(entity) = world.entities.get_mut(abbey)
        && let Some(building) = entity.building.as_mut()
    {
        building.relics = building.relics.saturating_add(1);
    }
    if let Some(player) = world.players.get_mut(owner.index()) {
        player.relics = player.relics.saturating_add(1);
    }
    if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
        unit.carrying_relic = false;
        unit.order = Order::Idle;
        unit.gather = None;
        unit.moving = false;
        unit.dest = pos;
        unit.route = Route::None;
        unit.path.clear();
    }
}

fn id_owner(world: &World, id: EntityId) -> Option<PlayerId> {
    world.entities.get(id).map(|entity| entity.owner)
}

fn nearest_abbey(world: &World, owner: PlayerId, pos: Pos) -> Option<(EntityId, Pos, i64)> {
    let mut best: Option<(i64, EntityId, Pos)> = None;
    for entity in world.entities.iter() {
        if entity.owner != owner || entity.hp <= 0 {
            continue;
        }
        let Some(state) = entity.building.as_ref() else {
            continue;
        };
        if !state.is_complete() {
            continue;
        }
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        if !def.special.iter().any(|special| special == "relic_dropoff") {
            continue;
        }
        let dist = footprint_dist(pos, entity.pos, def.w, def.h);
        let candidate = (dist, entity.id, entity.pos);
        if best.is_none_or(|current| (candidate.0, candidate.1) < (current.0, current.1)) {
            best = Some(candidate);
        }
    }
    best.map(|(dist, id, building_pos)| (id, building_pos, dist))
}

/// Distance from `pos` to a building footprint rectangle, or `None` when the
/// position units exceed the one-tile reach on the clamped axis.
fn footprint_dist(pos: Pos, building_pos: Pos, w: u8, h: u8) -> i64 {
    let w = i64::from(w);
    let h = i64::from(h);
    let px = i64::from(pos.x);
    let py = i64::from(pos.y);
    let origin_x = (i64::from(building_pos.x) - w * 500).div_euclid(1000);
    let origin_y = (i64::from(building_pos.y) - h * 500).div_euclid(1000);
    let x0 = origin_x * 1000;
    let x1 = (origin_x + w) * 1000;
    let y0 = origin_y * 1000;
    let y1 = (origin_y + h) * 1000;
    let dx = (x0 - px).max(0).max(px - x1);
    let dy = (y0 - py).max(0).max(py - y1);
    let dx_tiles = dx / 1000 + i64::from(dx % 1000 != 0);
    let dy_tiles = dy / 1000 + i64::from(dy % 1000 != 0);
    dx_tiles.max(dy_tiles)
}

fn idle(world: &mut World, id: EntityId) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
        unit.order = Order::Idle;
        unit.gather = None;
        unit.moving = false;
        unit.dest = pos;
        unit.route = Route::None;
        unit.path.clear();
    }
}

fn income(world: &mut World) {
    let gold = Resource::Gold.index();
    let permilles: Vec<i32> = world
        .players
        .iter()
        .map(|player| world.relic_gold_permille(player.id).max(0))
        .collect();
    for (index, player) in world.players.iter_mut().enumerate() {
        if !player.active || player.relics == 0 {
            continue;
        }
        let permille = i64::from(permilles.get(index).copied().unwrap_or(1000));
        let per = RELIC_GOLD_PER_TICK * permille / 1000;
        player.resources[gold] =
            player.resources[gold].saturating_add(i64::from(player.relics) * per);
    }
}

/// Removes the relics stored in a building that is being removed and returns
/// how many were lost. Call before deleting the entity.
pub(crate) fn drop_building_relics(world: &mut World, id: EntityId) -> u8 {
    let Some(entity) = world.entities.get_mut(id) else {
        return 0;
    };
    let Some(building) = entity.building.as_mut() else {
        return 0;
    };
    let lost = building.relics;
    if lost == 0 {
        return 0;
    }
    building.relics = 0;
    let owner = entity.owner;
    if let Some(player) = world.players.get_mut(owner.index()) {
        player.relics = player.relics.saturating_sub(lost);
    }
    lost
}

/// Transfers a converted Abbey's stored relics to its new owner (task 14.1).
pub(crate) fn on_building_converted(
    world: &mut World,
    target: EntityId,
    old_owner: PlayerId,
    new_owner: PlayerId,
) {
    let Some(lost) = world
        .entities
        .get(target)
        .and_then(|entity| entity.building.as_ref())
        .map(|building| building.relics)
        .filter(|&relics| relics > 0)
    else {
        return;
    };
    if let Some(player) = world.players.get_mut(old_owner.index()) {
        player.relics = player.relics.saturating_sub(lost);
    }
    if let Some(player) = world.players.get_mut(new_owner.index()) {
        player.relics = player.relics.saturating_add(lost);
    }
}
