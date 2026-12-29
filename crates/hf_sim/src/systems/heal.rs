//! Chaplain healing (task 14.1).

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::Stat;

use crate::entity::UnitState;
use crate::event::SimEvent;
use crate::world::World;

/// Healing reach in position units (4 tiles).
const HEAL_RANGE: i64 = 4_000;
/// Ticks per healed hit point (2 HP/s at 20 ticks/s).
const HEAL_TICKS: u8 = 10;

/// Heals friendly units within 4 tiles for 2 HP/s (1 HP per 10 ticks).
pub fn run(world: &mut World, _events: &mut Vec<SimEvent>) {
    let healers: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.hp > 0
                && entity.resource.is_none()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none() && unit.convert_progress == 0)
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.special.iter().any(|special| special == "heal"))
        })
        .map(|entity| entity.id)
        .collect();
    for id in healers {
        heal_one(world, id);
    }
}

/// Advances one chaplain's healing accumulator against its current best target.
fn heal_one(world: &mut World, id: EntityId) {
    let Some((owner, pos)) = world.entities.get(id).and_then(|entity| {
        let unit = entity.unit.as_ref()?;
        (entity.hp > 0 && unit.convert_progress == 0 && unit.garrisoned.is_none())
            .then_some((entity.owner, entity.pos))
    }) else {
        return;
    };
    let Some((target, max_hp)) = best_target(world, owner, pos) else {
        if let Some(unit) = unit_mut(world, id) {
            unit.heal_target = None;
            unit.heal_acc = 0;
        }
        return;
    };
    let mut heal = false;
    if let Some(unit) = unit_mut(world, id) {
        if unit.heal_target != Some(target) {
            unit.heal_target = Some(target);
            unit.heal_acc = 0;
        }
        unit.heal_acc = unit.heal_acc.saturating_add(1);
        if unit.heal_acc >= HEAL_TICKS {
            unit.heal_acc = 0;
            heal = true;
        }
    }
    if heal && let Some(entity) = world.entities.get_mut(target) {
        entity.hp = entity.hp.saturating_add(1).min(max_hp);
    }
}

/// Picks the friendly damaged unit in reach with the lowest HP ratio, then the
/// lowest `EntityId`.
fn best_target(world: &World, owner: PlayerId, pos: Pos) -> Option<(EntityId, i32)> {
    let mut best: Option<(i32, i32, EntityId)> = None;
    for entity in world.entities.iter() {
        if entity.hp <= 0 || entity.resource.is_some() {
            continue;
        }
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        if unit.garrisoned.is_some() {
            continue;
        }
        if entity.owner != owner && !world.allied(owner, entity.owner) {
            continue;
        }
        if pos.dist(entity.pos) > HEAL_RANGE {
            continue;
        }
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        let max_hp = world.unit_stat(entity.owner, def, Stat::Hp);
        if entity.hp >= max_hp {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_hp, best_max, best_id)) => {
                let lhs = i64::from(entity.hp) * i64::from(best_max);
                let rhs = i64::from(best_hp) * i64::from(max_hp);
                lhs < rhs || (lhs == rhs && entity.id < best_id)
            }
        };
        if better {
            best = Some((entity.hp, max_hp, entity.id));
        }
    }
    best.map(|(_, max_hp, id)| (id, max_hp))
}

fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}
