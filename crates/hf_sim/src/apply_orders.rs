//! Unit order commands: Move/AttackMove groups, Stop, Patrol, Guard, Follow
//! and SetFormation.

use hf_core::{EntityId, PlayerId, Pos};

use crate::command::Formation;
use crate::entity::Order;
use crate::order_flow::{begin_order, reset_routing};
use crate::world::World;

/// `Move` / `AttackMove` for a group: applies group formation slots and the
/// slowest-unit speed cap when at least two valid units are ordered.
pub(crate) fn move_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    to: Pos,
    queue: bool,
    attack_move: bool,
) -> bool {
    let mut valid: Vec<EntityId> = Vec::new();
    for &id in units {
        if valid.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        if entity.owner != issuer || entity.hp <= 0 || entity.unit.is_none() {
            continue;
        }
        if world.data.unit(entity.def).is_none() {
            continue;
        }
        valid.push(id);
    }
    if valid.is_empty() {
        return false;
    }
    valid.sort();

    let mut changed = false;
    if queue {
        if valid.len() >= 2 {
            let slots = group_slots(world, &valid, to);
            let slowest = valid
                .iter()
                .map(|&id| world.speed_of(id))
                .filter(|&speed| speed > 0)
                .min()
                .unwrap_or(0);
            for (id, slot) in valid.iter().copied().zip(slots) {
                let order = if attack_move {
                    Order::AttackMove { to: slot }
                } else {
                    Order::Move { to: slot }
                };
                if crate::order_flow::queue_or_apply_with_cap(world, id, order, true, slowest) {
                    changed = true;
                }
            }
        } else {
            for &id in &valid {
                let order = if attack_move {
                    Order::AttackMove { to }
                } else {
                    Order::Move { to }
                };
                if crate::order_flow::queue_or_apply(world, id, order, true) {
                    changed = true;
                }
            }
        }
        return changed;
    }

    if valid.len() >= 2 {
        let slots = group_slots(world, &valid, to);
        let slowest = valid
            .iter()
            .map(|&id| world.speed_of(id))
            .filter(|&speed| speed > 0)
            .min()
            .unwrap_or(0);
        for (id, slot) in valid.iter().copied().zip(slots) {
            let order = if attack_move {
                Order::AttackMove { to: slot }
            } else {
                Order::Move { to: slot }
            };
            if let Some(unit) = world
                .entities
                .get_mut(id)
                .and_then(|entity| entity.unit.as_mut())
            {
                unit.clear_queued_orders();
            }
            if begin_order(world, id, order) {
                if let Some(unit) = world
                    .entities
                    .get_mut(id)
                    .and_then(|entity| entity.unit.as_mut())
                {
                    unit.speed_cap = slowest;
                }
                changed = true;
            }
        }
    } else {
        let id = valid[0];
        let order = if attack_move {
            Order::AttackMove { to }
        } else {
            Order::Move { to }
        };
        changed = crate::order_flow::queue_or_apply(world, id, order, false);
    }
    changed
}

/// Formation slot positions for the valid units sorted by EntityId.
fn group_slots(world: &World, valid: &[EntityId], to: Pos) -> Vec<Pos> {
    let count = valid.len();
    let from = centroid(world, valid);
    let formation = world
        .entities
        .get(valid[0])
        .and_then(|entity| entity.unit.as_ref())
        .map_or(Formation::Line, |unit| unit.formation);
    crate::systems::formation::slots(formation, count, from, to)
}

/// Integer centroid of the group's current positions.
fn centroid(world: &World, ids: &[EntityId]) -> Pos {
    let mut sx: i64 = 0;
    let mut sy: i64 = 0;
    let mut count: i64 = 0;
    for &id in ids {
        if let Some(entity) = world.entities.get(id) {
            sx += i64::from(entity.pos.x);
            sy += i64::from(entity.pos.y);
            count += 1;
        }
    }
    if count == 0 {
        return Pos::default();
    }
    Pos::new((sx / count) as i32, (sy / count) as i32)
}

/// `Stop`: resets the unit to Idle and clears its queued orders.
pub(crate) fn stop_command(world: &mut World, issuer: PlayerId, units: &[EntityId]) -> bool {
    let mut changed = false;
    for &id in units {
        let Some(entity) = world.entities.get_mut(id) else {
            continue;
        };
        if entity.owner != issuer {
            continue;
        }
        let pos = entity.pos;
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        reset_routing(unit);
        unit.order = Order::Idle;
        unit.home = pos;
        unit.dest = pos;
        unit.moving = false;
        unit.speed_cap = 0;
        unit.clear_queued_orders();
        changed = true;
    }
    changed
}

/// `SetFormation`: stores the selected formation on every owned live unit.
pub(crate) fn set_formation_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    formation: Formation,
) -> bool {
    let mut changed = false;
    for &id in units {
        let Some(entity) = world.entities.get_mut(id) else {
            continue;
        };
        if entity.owner != issuer {
            continue;
        }
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        unit.formation = formation;
        changed = true;
    }
    changed
}

/// `Patrol`: walks between the unit's current position and `to` until replaced.
pub(crate) fn patrol_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    to: Pos,
) -> bool {
    let mut changed = false;
    for &id in units {
        let Some((owner, pos, def)) = world
            .entities
            .get(id)
            .map(|entity| (entity.owner, entity.pos, entity.def))
        else {
            continue;
        };
        if owner != issuer || world.data.unit(def).is_none() {
            continue;
        }
        let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) else {
            continue;
        };
        reset_routing(unit);
        unit.order = Order::Patrol {
            a: pos,
            b: to,
            going_to_b: true,
        };
        unit.dest = to;
        unit.moving = true;
        unit.home = pos;
        unit.speed_cap = 0;
        unit.clear_queued_orders();
        changed = true;
    }
    changed
}

/// `Guard`: stays within 2 tiles of `target`, fighting hostiles near it.
pub(crate) fn guard_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
) -> bool {
    let Some(target_pos) = guard_target_pos(world, target) else {
        return false;
    };
    let mut changed = false;
    for &id in units {
        if id == target {
            continue;
        }
        let Some((owner, pos, def)) = world
            .entities
            .get(id)
            .map(|entity| (entity.owner, entity.pos, entity.def))
        else {
            continue;
        };
        if owner != issuer || world.data.unit(def).is_none() {
            continue;
        }
        let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) else {
            continue;
        };
        reset_routing(unit);
        unit.order = Order::Guard { target };
        unit.dest = target_pos;
        unit.moving = true;
        unit.home = pos;
        unit.speed_cap = 0;
        unit.clear_queued_orders();
        changed = true;
    }
    changed
}

/// `Follow`: stays within 1.5 tiles of `target`, re-pathing as it moves.
pub(crate) fn follow_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
) -> bool {
    let Some(target_pos) = guard_target_pos(world, target) else {
        return false;
    };
    let mut changed = false;
    for &id in units {
        if id == target {
            continue;
        }
        let Some((owner, pos, def)) = world
            .entities
            .get(id)
            .map(|entity| (entity.owner, entity.pos, entity.def))
        else {
            continue;
        };
        if owner != issuer || world.data.unit(def).is_none() {
            continue;
        }
        let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) else {
            continue;
        };
        reset_routing(unit);
        unit.order = Order::Follow { target };
        unit.dest = target_pos;
        unit.moving = true;
        unit.home = pos;
        unit.speed_cap = 0;
        unit.clear_queued_orders();
        changed = true;
    }
    changed
}

/// Position of a live guard/follow target, or `None` when missing or dead.
fn guard_target_pos(world: &World, target: EntityId) -> Option<Pos> {
    let entity = world.entities.get(target)?;
    (entity.hp > 0).then_some(entity.pos)
}
