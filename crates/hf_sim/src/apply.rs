//! Command validation and application.

use hf_core::{EntityId, PlayerId, Pos};

use crate::apply_build::{build_command, repair_command, set_rally_command, train_command};
use crate::command::Command;
use crate::entity::{GatherPhase, GatherState, Order, Route};
use crate::event::SimEvent;
use crate::world::World;

/// Applies one command if it is valid. Returns `true` when the command had an effect.
///
/// Every command is validated in the simulation; invalid commands are ignored and never panic.
/// [`Command::Move`], [`Command::Gather`], [`Command::Stop`], [`Command::Delete`],
/// [`Command::Build`], [`Command::Repair`], [`Command::Train`], [`Command::CancelQueue`],
/// [`Command::SetRally`], [`Command::Research`] and [`Command::SetStance`] have an effect.
pub fn apply_command(
    world: &mut World,
    issuer: PlayerId,
    cmd: &Command,
    events: &mut Vec<SimEvent>,
) -> bool {
    match cmd {
        Command::Delete { entity } => delete_entity(world, issuer, *entity, events),
        Command::Move { units, to, .. } => order_units(world, issuer, units, Some(*to)),
        Command::Attack { units, target, .. } => {
            crate::apply_combat::attack_command(world, issuer, units, *target)
        }
        Command::AttackMove { units, to, .. } => {
            crate::apply_combat::attack_move_command(world, issuer, units, *to)
        }
        Command::Gather { units, target, .. } => gather_units(world, issuer, units, *target),
        Command::Build {
            units, def, tile, ..
        } => build_command(world, issuer, units, *def, *tile),
        Command::Repair { units, target, .. } => repair_command(world, issuer, units, *target),
        Command::Train {
            building,
            def,
            count,
        } => train_command(world, issuer, *building, *def, *count),
        Command::CancelQueue { building, slot } => {
            crate::apply_research::cancel_command(world, issuer, *building, *slot)
        }
        Command::SetRally { building, target } => {
            set_rally_command(world, issuer, *building, *target)
        }
        Command::Research { building, def } => {
            crate::apply_research::research_command(world, issuer, *building, *def)
        }
        Command::Stop { units } => order_units(world, issuer, units, None),
        Command::SetStance { units, stance } => set_stance(world, issuer, units, *stance),
        _ => false,
    }
}

/// Sets the combat stance of every owned live unit in `units`.
///
/// Duplicate, unknown, stale, other-owner and non-unit ids are ignored.
fn set_stance(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    stance: crate::command::Stance,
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
        unit.stance = stance;
        if matches!(stance, crate::command::Stance::NoAttack)
            && !matches!(unit.order, Order::Attack { .. })
        {
            unit.target = None;
        }
        changed = true;
    }
    changed
}

/// Gives every owned unit in `units` the given order, returning whether at least one changed.
///
/// Duplicate ids are harmless; unknown, stale, other-owner and non-unit ids are ignored.
/// `None` means stop/idle.
fn order_units(world: &mut World, issuer: PlayerId, units: &[EntityId], to: Option<Pos>) -> bool {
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
        match to {
            Some(to) => {
                unit.order = Order::Move { to };
                unit.target = None;
                unit.dest = to;
                unit.moving = true;
                unit.route = Route::None;
                unit.path.clear();
                unit.gather = None;
                unit.wait_ticks = 0;
                unit.repaths = 0;
            }
            None => {
                // Stop resets the routing state to idle; stance and facing are kept.
                unit.order = Order::Idle;
                unit.target = None;
                unit.home = pos;
                unit.dest = pos;
                unit.moving = false;
                unit.route = Route::None;
                unit.path.clear();
                unit.gather = None;
                unit.wait_ticks = 0;
                unit.repaths = 0;
            }
        }
        changed = true;
    }
    changed
}

/// Orders every owned unit in `units` to gather from the resource entity `target`.
///
/// The target must be live and carry resource state. A `field` node accepts only one
/// worker: if any other unit already has `Order::Gather { target }` the command is
/// ignored for that unit (every other unit id in `units` still gets its order).
fn gather_units(world: &mut World, issuer: PlayerId, units: &[EntityId], target: EntityId) -> bool {
    let Some(target_entity) = world.entities.get(target) else {
        return false;
    };
    let Some(resource) = target_entity.resource.as_ref() else {
        return false;
    };
    let Some(node_def) = world.data.node(resource.node) else {
        return false;
    };
    let yields = node_def.yields;
    let is_field = node_def.key == "field";
    let target_pos = target_entity.pos;
    let mut changed = false;
    for &id in units {
        if is_field && has_other_gatherer(world, id, target) {
            continue;
        }
        let Some(entity) = world.entities.get_mut(id) else {
            continue;
        };
        if entity.owner != issuer {
            continue;
        }
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        unit.order = Order::Gather { target };
        unit.target = None;
        unit.gather = Some(GatherState {
            target,
            carrying: 0,
            res: yields,
            phase: GatherPhase::ToNode,
        });
        unit.dest = target_pos;
        unit.moving = true;
        unit.route = Route::None;
        unit.path.clear();
        unit.wait_ticks = 0;
        unit.repaths = 0;
        changed = true;
    }
    changed
}

/// True when a unit other than `except` already gathers `target`.
fn has_other_gatherer(world: &World, except: EntityId, target: EntityId) -> bool {
    world.entities.iter().any(|entity| {
        entity.id != except
            && entity
                .unit
                .as_ref()
                .is_some_and(|unit| unit.order == Order::Gather { target })
    })
}

fn delete_entity(
    world: &mut World,
    issuer: PlayerId,
    entity: EntityId,
    events: &mut Vec<SimEvent>,
) -> bool {
    let Some(existing) = world.entities.get(entity) else {
        return false;
    };
    if existing.owner != issuer {
        return false;
    }
    if world.entities.remove(entity).is_none() {
        return false;
    }
    events.push(SimEvent::Died { id: entity });
    true
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
