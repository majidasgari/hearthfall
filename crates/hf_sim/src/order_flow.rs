//! Order activation and FIFO waypoint queues for units.

use hf_core::EntityId;

use crate::entity::{GatherPhase, GatherState, Order, Route, UnitState};
use crate::world::World;

/// Resets routing, gather and support state before a new order starts.
pub(crate) fn reset_routing(unit: &mut UnitState) {
    unit.target = None;
    unit.route = Route::None;
    unit.path.clear();
    unit.gather = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
    crate::apply_support::clear_support(unit);
}

/// Activates `order` on a live real unit. Returns `false` when the order is invalid.
pub(crate) fn begin_order(world: &mut World, id: EntityId, order: Order) -> bool {
    let Some(entity) = world.entities.get(id) else {
        return false;
    };
    if entity.hp <= 0 || entity.unit.is_none() {
        return false;
    }
    let pos = entity.pos;
    let owner = entity.owner;
    let def = entity.def;
    if world.data.unit(def).is_none() {
        return false;
    }

    // Validate target-dependent orders and prepare their extra state before mutating.
    let mut gather_start: Option<(hf_core::Pos, GatherState, Option<EntityId>)> = None;
    let dest = match order {
        Order::Idle => pos,
        Order::Move { to } | Order::AttackMove { to } => to,
        Order::Attack { target } => {
            let Some(target_entity) = world.entities.get(target) else {
                return false;
            };
            if target_entity.hp <= 0 || !world.hostile(owner, target_entity.owner) {
                return false;
            }
            pos
        }
        Order::Gather { target } => match gather_setup(world, id, def, owner, target) {
            Some((target_pos, state, home)) => {
                gather_start = Some((target_pos, state, home));
                target_pos
            }
            None => return false,
        },
        Order::Build { site } | Order::Repair { site } => {
            let Some(site_entity) = world.entities.get(site) else {
                return false;
            };
            if site_entity.hp <= 0 || site_entity.building.is_none() {
                return false;
            }
            site_entity.pos
        }
        Order::Patrol { a, b, going_to_b } => {
            if going_to_b {
                b
            } else {
                a
            }
        }
        Order::Guard { target } | Order::Follow { target } => {
            let Some(target_entity) = world.entities.get(target) else {
                return false;
            };
            if target_entity.hp <= 0 {
                return false;
            }
            target_entity.pos
        }
    };

    let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    else {
        return false;
    };
    reset_routing(unit);
    unit.order = order;
    unit.dest = dest;
    unit.moving = matches!(
        order,
        Order::Move { .. }
            | Order::AttackMove { .. }
            | Order::Build { .. }
            | Order::Repair { .. }
            | Order::Patrol { .. }
            | Order::Guard { .. }
            | Order::Follow { .. }
            | Order::Gather { .. }
    );
    if let Some((target_pos, state, trade_home)) = gather_start {
        unit.gather = Some(state);
        unit.dest = target_pos;
        unit.moving = true;
        if let Some(home) = trade_home {
            unit.trade_home = Some(home);
            unit.trade_far = None;
            unit.trade_leg = 0;
        }
    }
    match order {
        Order::Attack { target } => unit.target = Some(target),
        Order::Guard { .. } | Order::Follow { .. } => unit.target = None,
        Order::Idle => {
            unit.home = pos;
            unit.dest = pos;
        }
        _ => {}
    }
    unit.speed_cap = 0;
    true
}

/// Validates and builds the initial gather cycle for `target`.
///
/// Returns `(target_pos, gather_state, trade_home)` where `trade_home == target`
/// for trade-route targets.
fn gather_setup(
    world: &World,
    id: EntityId,
    def: hf_core::DefId,
    owner: hf_core::PlayerId,
    target: EntityId,
) -> Option<(hf_core::Pos, GatherState, Option<EntityId>)> {
    let entity = world.entities.get(target)?;
    if entity.hp <= 0 {
        return None;
    }
    let unit_def = world.data.unit(def)?;
    if let Some(resource) = entity.resource.as_ref() {
        let node = world.data.node(resource.node)?;
        if node.key == "field" && has_other_gatherer(world, id, target) {
            return None;
        }
        if node.key == "relic" {
            let can = unit_def.special.iter().any(|s| s == "carry_relic");
            let carrying = world
                .entities
                .get(id)
                .and_then(|e| e.unit.as_ref())
                .is_some_and(|u| u.carrying_relic);
            if !can || carrying {
                return None;
            }
        } else if !crate::gather_rules::can_gather(unit_def, node) {
            return None;
        }
        let state = crate::apply_build::gather_state_for(world, target)?;
        return Some((entity.pos, state, None));
    }
    // Trade route target: own complete market or harbor.
    let building = entity.building.as_ref()?;
    if entity.owner != owner || !building.is_complete() {
        return None;
    }
    let building_def = world.data.building(entity.def)?;
    if building_def.key != "market" && building_def.key != "harbor" {
        return None;
    }
    if !unit_def.special.iter().any(|s| s == "trade") {
        return None;
    }
    let ship = crate::gather_rules::is_ship(unit_def);
    if (ship && building_def.key != "harbor") || (!ship && building_def.key != "market") {
        return None;
    }
    let state = GatherState {
        target,
        carrying: 0,
        res: hf_core::Resource::Gold,
        phase: GatherPhase::ToNode,
    };
    Some((entity.pos, state, Some(target)))
}

/// True when a unit other than `except` gathers `target`, actively or queued.
pub(crate) fn has_other_gatherer(world: &World, except: EntityId, target: EntityId) -> bool {
    world.entities.iter().any(|entity| {
        entity.id != except
            && entity.unit.as_ref().is_some_and(|unit| {
                unit.order == Order::Gather { target }
                    || unit.order_queue.contains(&Order::Gather { target })
            })
    })
}

/// Pushes a queued order or replaces the current order (clearing the queue).
pub(crate) fn queue_or_apply(world: &mut World, id: EntityId, order: Order, queue: bool) -> bool {
    queue_or_apply_with_cap(world, id, order, queue, 0)
}

/// Pushes a queued order with a speed cap, or replaces the current order.
pub(crate) fn queue_or_apply_with_cap(
    world: &mut World,
    id: EntityId,
    order: Order,
    queue: bool,
    speed_cap: i32,
) -> bool {
    if queue {
        let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
        else {
            return false;
        };
        unit.push_queued_order(order, speed_cap);
        return true;
    }
    if let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.clear_queued_orders();
    }
    begin_order(world, id, order)
}

/// Starts the next queued order of every idle unit with a non-empty queue.
pub(crate) fn progress(world: &mut World) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.as_ref().is_some_and(|unit| {
                unit.order == Order::Idle
                    && !unit.order_queue.is_empty()
                    && unit.garrisoned.is_none()
                    && !unit.deployed
                    && unit.deploy_ticks == 0
            })
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        while let Some((order, speed_cap)) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
            .and_then(UnitState::pop_queued_order)
        {
            if begin_order(world, id, order) {
                if speed_cap > 0
                    && matches!(order, Order::Move { .. } | Order::AttackMove { .. })
                    && let Some(unit) = world
                        .entities
                        .get_mut(id)
                        .and_then(|entity| entity.unit.as_mut())
                {
                    unit.speed_cap = speed_cap;
                }
                break;
            }
        }
    }
}
