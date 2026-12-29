//! Repair half of the construction system (phase 08, task 7.2).
//!
//! Heals two hit points per tick and charges the unit's owner in thousandths
//! of the building's cost per hit point.

use hf_core::{EntityId, Resource};
use hf_data::Cost;

use crate::entity::Order;
use crate::world::World;

use super::construct::{WorkArea, reset_idle};

/// Resource components in stockpile order.
const COMPONENTS: [Resource; 4] = [
    Resource::Food,
    Resource::Timber,
    Resource::Gold,
    Resource::Stone,
];
/// Hit points one repairer restores per tick.
const REPAIR_PER_TICK: i32 = 2;

/// Heals every damaged building targeted by a repair-ordered unit, in slot order.
pub(crate) fn repair(world: &mut World) {
    let workers: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity
                .unit
                .as_ref()
                .is_some_and(|unit| matches!(unit.order, Order::Repair { .. }))
        })
        .map(|entity| entity.id)
        .collect();
    for worker in workers {
        repair_one(world, worker);
    }
}

/// Applies one tick of repair for a single unit.
fn repair_one(world: &mut World, worker: EntityId) {
    let Some(site) = repair_order(world, worker) else {
        return;
    };
    let Some((max_hp, hp, area, cost)) = repair_target(world, site) else {
        reset_idle(world, worker);
        return;
    };
    if hp >= max_hp {
        reset_idle(world, worker);
        return;
    }
    let Some(unit_pos) = world.entities.get(worker).map(|entity| entity.pos) else {
        return;
    };
    if !area.contains(unit_pos) {
        return;
    }
    let Some(payer) = world.entities.get(worker).map(|entity| entity.owner) else {
        return;
    };
    let heal = (max_hp - hp).min(REPAIR_PER_TICK);
    let max_hp = i64::from(max_hp.max(1));
    let costs = COMPONENTS.map(|resource| {
        let per_hp = cost.get(resource) / max_hp;
        per_hp.saturating_mul(i64::from(heal))
    });
    let affordable = match world.players.get(payer.index()) {
        Some(player) => COMPONENTS
            .iter()
            .enumerate()
            .all(|(index, resource)| player.resources[resource.index()] >= costs[index]),
        None => false,
    };
    if !affordable {
        reset_idle(world, worker);
        return;
    }
    if let Some(player) = world.players.get_mut(payer.index()) {
        for (index, resource) in COMPONENTS.iter().enumerate() {
            player.resources[resource.index()] -= costs[index];
        }
    }
    if let Some(entity) = world.entities.get_mut(site) {
        entity.hp = hp + heal;
    }
}

/// The site of a unit's repair order, if it has one.
fn repair_order(world: &World, worker: EntityId) -> Option<EntityId> {
    let unit = world.entities.get(worker)?.unit.as_ref()?;
    match unit.order {
        Order::Repair { site } => Some(site),
        _ => None,
    }
}

/// Max hp, current hp, work area and cost of a live building target.
fn repair_target(world: &World, site: EntityId) -> Option<(i32, i32, WorkArea, Cost)> {
    let entity = world.entities.get(site)?;
    entity.building.as_ref()?;
    let def = world.data.building(entity.def)?;
    let area = WorkArea::around(def, entity.pos)?;
    Some((
        world.building_hp_max(entity.owner, def),
        entity.hp,
        area,
        world.building_cost(entity.owner, def),
    ))
}
