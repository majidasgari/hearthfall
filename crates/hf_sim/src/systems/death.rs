//! Removes dead entities and clears stale target links.

use hf_core::EntityId;

use crate::entity::{Entity, Order};
use crate::event::SimEvent;
use crate::world::World;

/// Removes every entity with `hp <= 0`, emitting `Died`.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let dead: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.hp <= 0 && !is_carcass(world, entity))
        .map(|entity| entity.id)
        .collect();
    for id in dead {
        crate::systems::garrison::eject_before_death(world, id);
        crate::systems::relic::drop_building_relics(world, id);
        crate::apply_research::release_free_abbey_research(world, id);
        let owner = world
            .entities
            .get(id)
            .map(|entity| (entity.owner, entity.def));
        if world.entities.remove(id).is_some() {
            if let Some((owner, def)) = owner {
                world.dead_owners.push((id, owner, def));
            }
            events.push(SimEvent::Died { id });
        }
    }
    clear_stale_links(world);
}

/// True for an animal carcass: `hp` is 0 on purpose and gather/herd harvest or
/// decay it, so death must leave it in the world.
fn is_carcass(world: &World, entity: &Entity) -> bool {
    let Some(resource) = entity.resource.as_ref() else {
        return false;
    };
    !resource.animal
        && world
            .data
            .node(resource.node)
            .is_some_and(|node| node.is_animal())
}

fn alive(world: &World, id: EntityId) -> bool {
    world.entities.get(id).is_some_and(|entity| entity.hp > 0)
}

/// Clears target and attack-order links that point at missing or dead entities.
fn clear_stale_links(world: &mut World) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.unit.is_some())
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        let Some((target, order, pos)) = world.entities.get(id).and_then(|entity| {
            let unit = entity.unit.as_ref()?;
            Some((unit.target, unit.order, entity.pos))
        }) else {
            continue;
        };
        let stale_target = target.is_some_and(|target| !alive(world, target));
        let stale_order = match order {
            Order::Attack { target } => !alive(world, target),
            _ => false,
        };
        if !stale_target && !stale_order {
            continue;
        }
        if let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
        {
            if stale_target {
                unit.target = None;
            }
            if stale_order {
                unit.order = Order::Idle;
                unit.moving = false;
                unit.dest = pos;
            }
        }
    }
}
