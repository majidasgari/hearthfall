//! Patrol flips, guard leash/targeting and follow repositioning.
//!
//! Runs once per tick after command/queue application and before target
//! acquisition and movement planning. Only units with `Patrol`, `Guard` or
//! `Follow` orders are touched here; every other order is left to its system.

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::Stat;

use crate::entity::{Order, Route, UnitState};
use crate::systems::stance;
use crate::world::World;

/// A patrolling unit counts as having arrived within this distance of its target.
const PATROL_ARRIVE: i64 = 200;
/// A guard unit tries to stay within this distance of its charge.
const GUARD_LEASH: i64 = 2000;
/// A guard unit only auto-targets hostiles within this distance of the charge.
const GUARD_ACQUIRE: i64 = 3000;
/// A follower tries to stay within this distance of its target.
const FOLLOW_DISTANCE: i64 = 1500;
/// A follower re-paths once its target moves farther than this from its dest.
const FOLLOW_REPATH: i64 = 2000;

/// Read-only unit fields needed before mutating the world.
struct Snap {
    pos: Pos,
    owner: PlayerId,
    target: Option<EntityId>,
    moving: bool,
    dest: Pos,
}

/// Advances patrol flips, guard positioning and follow chasing for this tick.
pub fn run(world: &mut World) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        let Some(order) = world
            .entities
            .get(id)
            .and_then(|entity| entity.unit.as_ref())
            .map(|unit| unit.order)
        else {
            continue;
        };
        match order {
            Order::Patrol { a, b, going_to_b } => patrol_unit(world, id, a, b, going_to_b),
            Order::Guard { target } => guard_unit(world, id, target),
            Order::Follow { target } => follow_unit(world, id, target),
            _ => {}
        }
    }
}

fn snapshot(world: &World, id: EntityId) -> Option<Snap> {
    let entity = world.entities.get(id)?;
    let unit = entity.unit.as_ref()?;
    Some(Snap {
        pos: entity.pos,
        owner: entity.owner,
        target: unit.target,
        moving: unit.moving,
        dest: unit.dest,
    })
}

fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}

/// Flips a patrol once it is standing still or within reach of the current end.
fn patrol_unit(world: &mut World, id: EntityId, a: Pos, b: Pos, going_to_b: bool) {
    let Some(snap) = snapshot(world, id) else {
        return;
    };
    let current_target = if going_to_b { b } else { a };
    if snap.moving && snap.pos.dist(current_target) > PATROL_ARRIVE {
        return;
    }
    let next_going = !going_to_b;
    let next_dest = if next_going { b } else { a };
    let Some(unit) = unit_mut(world, id) else {
        return;
    };
    unit.order = Order::Patrol {
        a,
        b,
        going_to_b: next_going,
    };
    unit.dest = next_dest;
    unit.moving = true;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
    unit.target = None;
    unit.speed_cap = 0;
}

/// Keeps a guard unit fighting hostiles near its charge and returning to it.
fn guard_unit(world: &mut World, id: EntityId, target: EntityId) {
    let Some(snap) = snapshot(world, id) else {
        return;
    };
    let Some(charge) = world.entities.get(target).filter(|entity| entity.hp > 0) else {
        clear_guard(world, id, snap.pos);
        return;
    };
    let charge_pos = charge.pos;
    let may_acquire = world
        .entities
        .get(id)
        .and_then(|entity| entity.unit.as_ref())
        .is_some_and(|unit| stance::may_acquire(unit.stance));

    if may_acquire {
        if let Some(existing) = snap.target
            && valid_guard_target(world, id, snap.owner, existing)
        {
            return;
        }

        if let Some(chosen) = acquire_guard(world, id, snap.owner, snap.pos, charge_pos) {
            if let Some(unit) = unit_mut(world, id) {
                stop(unit, snap.pos);
                unit.target = Some(chosen);
            }
            return;
        }
    }

    if snap.pos.dist(charge_pos) > GUARD_LEASH {
        if let Some(unit) = unit_mut(world, id) {
            unit.target = None;
            walk_to(unit, charge_pos);
        }
    } else if let Some(unit) = unit_mut(world, id) {
        unit.target = None;
        stop(unit, snap.pos);
    }
}

/// The guarded entity is gone or dead: return to Idle in place.
fn clear_guard(world: &mut World, id: EntityId, pos: Pos) {
    let Some(unit) = unit_mut(world, id) else {
        return;
    };
    unit.order = Order::Idle;
    unit.target = None;
    unit.speed_cap = 0;
    stop(unit, pos);
}

/// True when `target` is a live, hostile, ungarrisoned entity.
fn valid_guard_target(world: &World, me: EntityId, owner: PlayerId, target: EntityId) -> bool {
    if target == me {
        return false;
    }
    let Some(entity) = world.entities.get(target) else {
        return false;
    };
    if entity.hp <= 0 || !world.hostile(owner, entity.owner) {
        return false;
    }
    !entity
        .unit
        .as_ref()
        .is_some_and(|unit| unit.garrisoned.is_some())
}

/// Picks the nearest qualifying hostile within three tiles of the charge point.
fn acquire_guard(
    world: &World,
    me: EntityId,
    owner: PlayerId,
    pos: Pos,
    charge: Pos,
) -> Option<EntityId> {
    let me_entity = world.entities.get(me)?;
    if !stance::may_acquire(me_entity.unit.as_ref()?.stance) {
        return None;
    }
    let def = world.data.unit(me_entity.def)?;
    let convert = def.special.iter().any(|special| special == "convert");
    if !convert && world.unit_stat(owner, def, Stat::Attack) <= 0 {
        return None;
    }
    let mut best: Option<(i64, EntityId)> = None;
    for entity in world.entities.iter() {
        if entity.id == me || entity.hp <= 0 || !world.hostile(owner, entity.owner) {
            continue;
        }
        if entity
            .unit
            .as_ref()
            .is_some_and(|unit| unit.garrisoned.is_some())
        {
            continue;
        }
        if world.is_stationary_stealthed(entity.id) {
            continue;
        }
        let is_unit = world.data.unit(entity.def).is_some();
        let is_building = entity.building.is_some() && world.data.building(entity.def).is_some();
        if !is_unit && !is_building {
            continue;
        }
        if convert && !is_unit {
            continue;
        }
        if entity.pos.dist(charge) > GUARD_ACQUIRE {
            continue;
        }
        let candidate = (pos.dist(entity.pos), entity.id);
        if best.is_none_or(|current| candidate < current) {
            best = Some(candidate);
        }
    }
    best.map(|(_, id)| id)
}

/// Keeps a follower near its target, chasing and re-pathing as the target moves.
fn follow_unit(world: &mut World, id: EntityId, target: EntityId) {
    let Some(snap) = snapshot(world, id) else {
        return;
    };
    let Some(target_entity) = world.entities.get(target).filter(|entity| entity.hp > 0) else {
        clear_follow(world, id, snap.pos);
        return;
    };
    let target_pos = target_entity.pos;
    let distance = snap.pos.dist(target_pos);
    if snap.moving {
        if distance <= FOLLOW_DISTANCE {
            if let Some(unit) = unit_mut(world, id) {
                stop(unit, target_pos);
            }
            return;
        }
        if target_pos.dist(snap.dest) > FOLLOW_REPATH
            && let Some(unit) = unit_mut(world, id)
        {
            walk_to(unit, target_pos);
        }
        return;
    }
    if (target_pos.dist(snap.dest) > FOLLOW_REPATH || distance > FOLLOW_DISTANCE)
        && let Some(unit) = unit_mut(world, id)
    {
        walk_to(unit, target_pos);
    }
}

/// The followed entity is gone or dead: stop and return to Idle in place.
fn clear_follow(world: &mut World, id: EntityId, pos: Pos) {
    let Some(unit) = unit_mut(world, id) else {
        return;
    };
    unit.order = Order::Idle;
    unit.target = None;
    unit.speed_cap = 0;
    stop(unit, pos);
}

/// Clears routing state and records the current position as destination.
fn stop(unit: &mut UnitState, dest: Pos) {
    unit.moving = false;
    unit.dest = dest;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// Starts walking toward `to`, resetting the route when the destination tile changes.
fn walk_to(unit: &mut UnitState, to: Pos) {
    if unit.dest.tile() != to.tile() {
        unit.route = Route::None;
        unit.path.clear();
        unit.wait_ticks = 0;
        unit.repaths = 0;
    }
    unit.dest = to;
    unit.moving = true;
}
