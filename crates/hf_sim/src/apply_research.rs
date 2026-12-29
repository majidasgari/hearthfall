//! Command handlers for technology research and its cancellation (tasks 8.1/8.2).

use hf_core::{DefId, EntityId, PlayerId, Resource};

use crate::world::World;

/// Resource components in stockpile order.
const COMPONENTS: [Resource; 4] = [
    Resource::Food,
    Resource::Timber,
    Resource::Gold,
    Resource::Stone,
];

/// `Research`: starts `def` at an own complete building with an idle queue.
///
/// The building must be complete, owned by `issuer`, have no queued units and
/// no research in progress, the tech must belong to that building and be
/// available to the player (era, prerequisites, requirements and cost).
pub(crate) fn research_command(
    world: &mut World,
    issuer: PlayerId,
    building: EntityId,
    def: DefId,
) -> bool {
    let Some(entity) = world.entities.get(building) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let building_def = entity.def;
    let Some(state) = entity.building.as_ref() else {
        return false;
    };
    if !state.is_complete() || !state.queue.is_empty() || state.research.is_some() {
        return false;
    }
    let Some(tech) = world.data.tech(def) else {
        return false;
    };
    if tech.building != building_def {
        return false;
    }
    let ticks = tech.research_ticks;
    if !world.tech_available(issuer, def) {
        return false;
    }
    let Some(player) = world.players.get_mut(issuer.index()) else {
        return false;
    };
    deduct(&mut player.resources, &tech.cost);
    let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|entity| entity.building.as_mut())
    else {
        return false;
    };
    state.research = Some((def, ticks));
    true
}

/// `CancelQueue` dispatch: slot 0 cancels an active research when the training
/// queue is empty; otherwise the command cancels the queued unit as before.
pub(crate) fn cancel_command(
    world: &mut World,
    issuer: PlayerId,
    building: EntityId,
    slot: u16,
) -> bool {
    let research_active = world
        .entities
        .get(building)
        .and_then(|entity| entity.building.as_ref())
        .is_some_and(|state| state.queue.is_empty() && state.research.is_some());
    if slot == 0 && research_active {
        cancel_research(world, issuer, building)
    } else {
        crate::apply_build::cancel_queue_command(world, issuer, building, slot)
    }
}

/// Cancels the research in progress at an own building and refunds its cost.
pub(crate) fn cancel_research(world: &mut World, issuer: PlayerId, building: EntityId) -> bool {
    let Some(entity) = world.entities.get(building) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some((def, _)) = entity.building.as_ref().and_then(|state| state.research) else {
        return false;
    };
    let Some(tech) = world.data.tech(def) else {
        return false;
    };
    if let Some(player) = world.players.get_mut(issuer.index()) {
        for resource in COMPONENTS {
            player.resources[resource.index()] += tech.cost.get(resource);
        }
    }
    if let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|entity| entity.building.as_mut())
    {
        state.research = None;
    }
    true
}

/// Subtracts every component of `cost` from the stockpile.
fn deduct(resources: &mut [i64; 4], cost: &hf_data::Cost) {
    for resource in COMPONENTS {
        resources[resource.index()] -= cost.get(resource);
    }
}
