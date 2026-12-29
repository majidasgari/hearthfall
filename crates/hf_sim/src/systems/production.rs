//! Training queues and rally points (task 7.3).
//!
//! One pass per tick over every complete building with a non-empty queue, in
//! entity slot order. Only the front item counts down. A finished item spawns
//! its unit at the building's spawn point, emits `SimEvent::Trained`, leaves
//! the queue and applies the building's rally point to the new unit. Units
//! whose spawn fails stay at the front with `ticks_left == 0` and retry next
//! tick; the next item never starts in the same tick.

use hf_core::{DefId, EntityId, Pos};

use crate::apply_build::gather_state_for;
use crate::command::Target;
use crate::entity::{GatherState, Order, Route, UnitState};
use crate::event::SimEvent;
use crate::world::World;

/// Runs one tick of training for all complete buildings with queued units.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity
                .building
                .as_ref()
                .is_some_and(|building| building.is_complete() && !building.queue.is_empty())
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        train_one(world, id, events);
    }
}

/// Advances the front queue item of one building and spawns it when it is due.
fn train_one(world: &mut World, building: EntityId, events: &mut Vec<SimEvent>) {
    let Some(def) = count_down(world, building) else {
        return;
    };
    let Some(owner) = world.entities.get(building).map(|entity| entity.owner) else {
        return;
    };
    let Some(spawn_pos) = world.spawn_point_for(building) else {
        return;
    };
    let Some(unit) = world.spawn_unit(def, owner, spawn_pos) else {
        return;
    };
    events.push(SimEvent::Trained { player: owner, def });
    let rally = pop_front(world, building);
    apply_rally(world, unit, rally);
}

/// Counts the front item down by one tick and returns its def once it is ready
/// to spawn. An item that reached 0 earlier (a failed spawn) retries here.
fn count_down(world: &mut World, building: EntityId) -> Option<DefId> {
    let state = world.entities.get_mut(building)?.building.as_mut()?;
    let item = state.queue.first_mut()?;
    item.ticks_left = item.ticks_left.saturating_sub(1);
    (item.ticks_left == 0).then_some(item.def)
}

/// Removes the finished front item and returns the building's rally point.
fn pop_front(world: &mut World, building: EntityId) -> Option<Target> {
    let state = world.entities.get_mut(building)?.building.as_mut()?;
    if !state.queue.is_empty() {
        state.queue.remove(0);
    }
    state.rally
}

/// Applies a building's rally point to a freshly spawned unit.
fn apply_rally(world: &mut World, unit: EntityId, rally: Option<Target>) {
    match rally {
        None => {}
        Some(Target::Pos(dest)) => set_move(world, unit, dest),
        Some(Target::Entity(target)) => rally_to_entity(world, unit, target),
    }
}

/// `Target::Entity`: gather a resource node, otherwise move to the entity's
/// position; a target that is gone leaves the unit idle.
fn rally_to_entity(world: &mut World, unit: EntityId, target: EntityId) {
    let Some(pos) = world.entities.get(target).map(|entity| entity.pos) else {
        return;
    };
    let can_gather = {
        let unit_def = world
            .entities
            .get(unit)
            .and_then(|entity| world.data.unit(entity.def));
        let node_def = world
            .entities
            .get(target)
            .and_then(|entity| entity.resource.as_ref())
            .and_then(|resource| world.data.node(resource.node));
        unit_def
            .zip(node_def)
            .is_some_and(|(unit_def, node_def)| crate::gather_rules::can_gather(unit_def, node_def))
    };
    if can_gather && let Some(gather) = gather_state_for(world, target) {
        set_gather(world, unit, target, pos, gather);
    } else {
        set_move(world, unit, pos);
    }
}

/// Gives `unit` `Order::Move` toward `dest` with a clean routing state.
fn set_move(world: &mut World, unit: EntityId, dest: Pos) {
    let Some(state) = unit_mut(world, unit) else {
        return;
    };
    start_order(state, Order::Move { to: dest }, dest);
}

/// Gives `unit` a fresh gather order and cycle on `target`.
fn set_gather(world: &mut World, unit: EntityId, target: EntityId, dest: Pos, gather: GatherState) {
    let Some(state) = unit_mut(world, unit) else {
        return;
    };
    start_order(state, Order::Gather { target }, dest);
    state.gather = Some(gather);
}

/// Resets routing and sets the new order; the gather cycle is cleared.
fn start_order(unit: &mut UnitState, order: Order, dest: Pos) {
    unit.order = order;
    unit.dest = dest;
    unit.moving = true;
    unit.route = Route::None;
    unit.path.clear();
    unit.gather = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// Mutable unit state of a live unit entity.
fn unit_mut(world: &mut World, unit: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(unit)?.unit.as_mut()
}
