//! Resource gathering, drop-off and field reseeding (phase 07, tasks 6.2/6.3).
//!
//! One pass per tick over every real unit with `Order::Gather { target }`, in slot
//! order. The system writes travel intent (`dest`/`moving`) and routing resets only;
//! pathfinding and actual movement ran earlier in `movement::run`.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource};
use hf_data::Stat;

use crate::entity::{GatherPhase, Order, ResourceState, Route, UnitState};
use crate::event::SimEvent;
use crate::world::World;

use super::contact;

#[path = "gather_helpers.rs"]
mod helpers;

use helpers::{
    TargetInfo, kill_animal, nearest_dropoff, nearest_same_node, pay_field_reseed, start_dropoff,
    target_info,
};

/// Maximum resource carried before a trip to a drop-off, in thousandths.
pub const CARRY_CAP: i64 = 10_000;
/// Position units beyond a drop-off footprint at which a unit can deposit.
pub const DROP_REACH: i32 = 1_000;
/// Chebyshev tile distance at which a unit reaches a node or animal.
pub const NODE_REACH_TILES: i32 = 1;

/// Damage a tusker deals to the unit per strike.
const TUSKER_DAMAGE: i32 = 4;
/// Squared drop-off reach, to compare against squared footprint distances.
const DROP_REACH_SQ: i64 = (DROP_REACH as i64) * (DROP_REACH as i64);

/// Runs one tick of gathering for all gather-ordered units in slot order.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    contact::prune(world);
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            world.data.unit(entity.def).is_some()
                && entity.unit.as_ref().is_some_and(|unit| {
                    matches!(unit.order, Order::Gather { .. }) && unit.garrisoned.is_none()
                })
                && !world.data.unit(entity.def).is_some_and(|def| {
                    def.special
                        .iter()
                        .any(|s| s == "trade" || s == "carry_relic")
                })
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        process_unit(world, id, events);
    }
}

/// The unit fields one gather tick needs, snapshotted before any mutation.
struct Context {
    unit_def: DefId,
    owner: PlayerId,
    pos: Pos,
    target: EntityId,
}

fn process_unit(world: &mut World, id: EntityId, events: &mut Vec<SimEvent>) {
    let Some(context) = unit_context(world, id) else {
        return;
    };
    let Some(target) = target_info(world, context.target) else {
        // A fishing ship delivering a final load after its node was removed is
        // handled by the naval fishing system later in the tick.
        let naval_handles = world
            .data
            .unit(context.unit_def)
            .is_some_and(crate::gather_rules::is_fishing_ship);
        if !naval_handles {
            idle_unit(world, id);
        }
        return;
    };
    let Some(unit_def) = world.data.unit(context.unit_def) else {
        return;
    };
    let Some(node_def) = world
        .entities
        .get(context.target)
        .and_then(|entity| entity.resource.as_ref())
        .and_then(|resource| world.data.node(resource.node))
    else {
        idle_unit(world, id);
        return;
    };
    let can_gather = crate::gather_rules::can_gather(unit_def, node_def);
    let naval_gather = crate::gather_rules::is_naval_gather(unit_def, node_def);
    if !can_gather {
        idle_unit(world, id);
        return;
    }
    if naval_gather {
        return;
    }
    if target.live && !contact_live_animal(world, id, &context, &target, events) {
        return;
    }
    // The target is a carcass (killed just now or earlier) or an ordinary node.
    if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
        gather.target = context.target;
    }
    let Some(phase) = gather_phase(world, id) else {
        idle_unit(world, id);
        return;
    };
    match phase {
        GatherPhase::ToNode | GatherPhase::BackToNode => {
            approach_node(world, id, context.pos, target.pos);
        }
        GatherPhase::Working => work(world, id, &context, &target, events),
        GatherPhase::ToDropoff => deliver(world, id, &context, target.pos),
    }
}

/// The unit context, or `None` when the unit is gone, not a real unit, or no
/// longer on a gather order.
fn unit_context(world: &World, id: EntityId) -> Option<Context> {
    let entity = world.entities.get(id)?;
    let unit = entity.unit.as_ref()?;
    let Order::Gather { target } = unit.order else {
        return None;
    };
    world.data.unit(entity.def)?;
    Some(Context {
        unit_def: entity.def,
        owner: entity.owner,
        pos: entity.pos,
        target,
    })
}

/// Resolves a live animal target. Returns `true` when the animal died this tick
/// so the unit falls through to the ordinary carcass logic; `false` while it is
/// still walking to/fighting a live animal, or when the unit itself died.
fn contact_live_animal(
    world: &mut World,
    id: EntityId,
    context: &Context,
    target: &TargetInfo,
    events: &mut Vec<SimEvent>,
) -> bool {
    if context.pos.chebyshev_tiles(target.pos) > NODE_REACH_TILES {
        set_destination(world, id, target.pos, true);
        return false;
    }
    match target.key.as_str() {
        "goat" | "elk" => {
            kill_animal(world, context.target);
            events.push(SimEvent::Died { id: context.target });
            true
        }
        "tusker" => fight_tusker(world, id, context, target, events),
        // Unknown live animals are not harvestable; hold at arm's length.
        _ => {
            set_destination(world, id, target.pos, false);
            false
        }
    }
}

/// A tusker within reach: every 40th tick of contact it takes the unit's attack
/// and deals 4 damage back. Returns `true` only when the tusker died on this tick.
fn fight_tusker(
    world: &mut World,
    id: EntityId,
    context: &Context,
    target: &TargetInfo,
    events: &mut Vec<SimEvent>,
) -> bool {
    if contact::strike(world, context.target, id) {
        let attack = world
            .data
            .unit(context.unit_def)
            .map_or(0, |def| def.attack);
        let mut target_died = false;
        if let Some(entity) = world.entities.get_mut(context.target) {
            entity.hp -= attack;
            target_died = entity.hp <= 0;
        }
        if target_died {
            kill_animal(world, context.target);
        }
        let mut unit_died = false;
        if let Some(entity) = world.entities.get_mut(id) {
            entity.hp -= TUSKER_DAMAGE;
            unit_died = entity.hp <= 0;
        }
        if target_died {
            events.push(SimEvent::Died { id: context.target });
        }
        if unit_died {
            events.push(SimEvent::Died { id });
            world.entities.remove(id);
            return false;
        }
    }
    let alive = world
        .entities
        .get(context.target)
        .and_then(|entity| entity.resource.as_ref())
        .is_some_and(|resource| resource.animal);
    if alive {
        let moving = world
            .entities
            .get(id)
            .is_some_and(|entity| entity.pos.chebyshev_tiles(target.pos) > NODE_REACH_TILES);
        set_destination(world, id, target.pos, moving);
        return false;
    }
    true
}

/// `ToNode` / `BackToNode`: reach the node, then transition to `Working`.
fn approach_node(world: &mut World, id: EntityId, unit_pos: Pos, target_pos: Pos) {
    if unit_pos.chebyshev_tiles(target_pos) <= NODE_REACH_TILES {
        if let Some(unit) = unit_mut(world, id) {
            unit.moving = false;
            if let Some(gather) = unit.gather.as_mut() {
                gather.phase = GatherPhase::Working;
            }
        }
    } else {
        set_destination(world, id, target_pos, true);
    }
}

/// `Working`: take a tick's rate, handle an emptied node and leave when full.
fn work(
    world: &mut World,
    id: EntityId,
    context: &Context,
    target: &TargetInfo,
    events: &mut Vec<SimEvent>,
) {
    let Some(carrying) = gather_carry(world, id) else {
        return;
    };
    let Some(unit_def) = world.data.unit(context.unit_def) else {
        return;
    };
    let carry_cap = i64::from(world.unit_stat(context.owner, unit_def, Stat::Carry)) * 1000;
    let gather_permille = world.gather_permille(context.owner, unit_def, &target.key);
    let rate = (target.rate * i64::from(gather_permille) / 1000).max(1);
    let Some(remaining) = resource(world, context.target).map(|r| r.remaining) else {
        idle_unit(world, id);
        return;
    };
    let take = rate
        .min(remaining.max(0))
        .min((carry_cap - carrying).max(0));
    if let Some(resource) = resource_mut(world, context.target) {
        resource.remaining -= take;
    }
    if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
        gather.carrying += take;
    }
    let remaining = resource(world, context.target).map_or(0, |r| r.remaining);
    if remaining == 0 {
        if target.key == "field" {
            let Some(resource) = resource(world, context.target) else {
                idle_unit(world, id);
                return;
            };
            let (payer, max) = (resource.owner.unwrap_or(context.owner), resource.max);
            if !pay_field_reseed(world, payer) {
                idle_unit(world, id);
                return;
            }
            if let Some(resource) = resource_mut(world, context.target) {
                resource.remaining = max;
            }
        } else {
            world.entities.remove(context.target);
            events.push(SimEvent::Died { id: context.target });
            match nearest_same_node(world, context.pos, &target.key) {
                Some(new_target) => retarget(world, id, new_target),
                None => {
                    idle_unit(world, id);
                    return;
                }
            }
        }
    }
    // Carry check, only while the unit is still gathering.
    let Some((carrying, res)) = gather_load(world, id) else {
        return;
    };
    if carrying >= carry_cap {
        match nearest_dropoff(world, context.owner, context.pos, res) {
            Some((_, building_pos, _)) => start_dropoff(world, id, building_pos),
            None => idle_unit(world, id),
        }
    }
}

/// `ToDropoff`: walk to the nearest accepting drop-off and deposit within reach.
fn deliver(world: &mut World, id: EntityId, context: &Context, node_pos: Pos) {
    let Some((carrying, res)) = gather_load(world, id) else {
        return;
    };
    let Some((_, building_pos, dist_sq)) = nearest_dropoff(world, context.owner, context.pos, res)
    else {
        if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
            gather.phase = GatherPhase::ToNode;
        }
        return;
    };
    if dist_sq <= DROP_REACH_SQ {
        if let Some(player) = world.players.get_mut(context.owner.index()) {
            let bonus = i64::from(player.harvest_bonus_permille);
            player.resources[res.index()] += carrying * bonus / 1000;
        }
        set_destination(world, id, node_pos, true);
        if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
            gather.carrying = 0;
            gather.phase = GatherPhase::BackToNode;
        }
    } else if world
        .entities
        .get(id)
        .and_then(|entity| entity.unit.as_ref())
        .is_some_and(|unit| !unit.moving)
    {
        set_destination(world, id, building_pos, true);
    }
}

/// Clears the gather order and stops the unit.
fn idle_unit(world: &mut World, id: EntityId) {
    if let Some(unit) = unit_mut(world, id) {
        unit.order = Order::Idle;
        unit.gather = None;
        unit.moving = false;
    }
}

/// Moves a unit to another node of the same key, keeping order and gather in sync.
fn retarget(world: &mut World, id: EntityId, new_target: EntityId) {
    if let Some(unit) = unit_mut(world, id) {
        unit.order = Order::Gather { target: new_target };
        unit.moving = false;
        unit.route = Route::None;
        unit.path.clear();
        if let Some(gather) = unit.gather.as_mut() {
            gather.target = new_target;
            gather.phase = GatherPhase::ToNode;
        }
    }
}

/// Sets a unit's destination and moving flag, resetting stale routing whenever
/// the destination changes so the planner routes to the new goal.
fn set_destination(world: &mut World, id: EntityId, dest: Pos, moving: bool) {
    if let Some(unit) = unit_mut(world, id) {
        if unit.dest != dest {
            unit.dest = dest;
            unit.route = Route::None;
            unit.path.clear();
        }
        unit.moving = moving;
    }
}

fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}

fn resource(world: &World, id: EntityId) -> Option<&ResourceState> {
    world.entities.get(id)?.resource.as_ref()
}

fn resource_mut(world: &mut World, id: EntityId) -> Option<&mut ResourceState> {
    world.entities.get_mut(id)?.resource.as_mut()
}

fn gather_phase(world: &World, id: EntityId) -> Option<GatherPhase> {
    let gather = world.entities.get(id)?.unit.as_ref()?.gather.as_ref()?;
    Some(gather.phase)
}

fn gather_load(world: &World, id: EntityId) -> Option<(i64, Resource)> {
    let gather = world.entities.get(id)?.unit.as_ref()?.gather.as_ref()?;
    Some((gather.carrying, gather.res))
}

fn gather_carry(world: &World, id: EntityId) -> Option<i64> {
    gather_load(world, id).map(|(carrying, _)| carrying)
}
