//! Command validation and application.

use hf_core::{EntityId, PlayerId, Pos};

use crate::apply_build::{
    build_command, cancel_queue_command, repair_command, set_rally_command, train_command,
};
use crate::command::Command;
use crate::entity::{GatherPhase, GatherState, Order, Route};
use crate::event::SimEvent;
use crate::world::World;

/// Applies one command if it is valid. Returns `true` when the command had an effect.
///
/// Every command is validated in the simulation; invalid commands are ignored and never panic.
/// [`Command::Move`], [`Command::Gather`], [`Command::Stop`], [`Command::Delete`],
/// [`Command::Build`], [`Command::Repair`], [`Command::Train`], [`Command::CancelQueue`]
/// and [`Command::SetRally`] have an effect; all other commands are accepted by shape
/// only and report `false`. Definitions are read from `world.data` whenever a command
/// needs them.
pub fn apply_command(
    world: &mut World,
    issuer: PlayerId,
    cmd: &Command,
    events: &mut Vec<SimEvent>,
) -> bool {
    match cmd {
        Command::Delete { entity } => delete_entity(world, issuer, *entity, events),
        Command::Move { units, to, .. } => order_units(world, issuer, units, Some(*to)),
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
            cancel_queue_command(world, issuer, *building, *slot)
        }
        Command::SetRally { building, target } => {
            set_rally_command(world, issuer, *building, *target)
        }
        Command::Stop { units } => order_units(world, issuer, units, None),
        _ => false,
    }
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
mod tests {
    use super::*;
    use crate::world::World;
    use hf_core::{DefId, Pos};

    #[test]
    fn delete_removes_owned_entity_and_emits_died() {
        let mut world = World::new(1);
        let id = world
            .entities
            .insert(DefId(1), PlayerId(0), Pos::new(0, 0), 10);
        let mut events = Vec::new();

        assert!(apply_command(
            &mut world,
            PlayerId(0),
            &Command::Delete { entity: id },
            &mut events
        ));
        assert_eq!(events, vec![SimEvent::Died { id }]);
        assert!(!world.entities.contains(id));
        assert_eq!(world.entities.len(), 0);

        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Delete { entity: id },
            &mut events
        ));
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn delete_ignores_wrong_issuer_and_unknown_ids() {
        let mut world = World::new(2);
        let id = world
            .entities
            .insert(DefId(1), PlayerId(0), Pos::new(0, 0), 10);
        let mut events = Vec::new();
        let missing = EntityId {
            index: 99,
            generation: 1,
        };

        assert!(!apply_command(
            &mut world,
            PlayerId(1),
            &Command::Delete { entity: id },
            &mut events
        ));
        assert!(!apply_command(
            &mut world,
            PlayerId::NATURE,
            &Command::Delete { entity: id },
            &mut events
        ));
        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Delete {
                entity: EntityId::default()
            },
            &mut events
        ));
        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Delete { entity: missing },
            &mut events
        ));
        assert!(events.is_empty());
        assert!(world.entities.contains(id));
    }

    fn spawn_settler(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler def");
        world.spawn_unit(def, owner, pos).expect("settler spawns")
    }

    fn unit_order(world: &World, id: EntityId) -> Option<Order> {
        world
            .entities
            .get(id)
            .and_then(|entity| entity.unit.as_ref())
            .map(|unit| unit.order)
    }

    #[test]
    fn move_and_stop_apply_to_ordered_units() {
        let mut world = World::new(11);
        let a = spawn_settler(&mut world, PlayerId(0), Pos::new(0, 0));
        let b = spawn_settler(&mut world, PlayerId(0), Pos::new(500, 0));
        let mut events = Vec::new();
        let to = Pos::new(4000, 3000);

        assert!(apply_command(
            &mut world,
            PlayerId(0),
            &Command::Move {
                units: vec![a, b],
                to,
                queue: false
            },
            &mut events
        ));
        assert_eq!(unit_order(&world, a), Some(Order::Move { to }));
        assert_eq!(unit_order(&world, b), Some(Order::Move { to }));

        // The queue flag is ignored until M19: the new order replaces the old one.
        let queued_to = Pos::new(10, 10);
        assert!(apply_command(
            &mut world,
            PlayerId(0),
            &Command::Move {
                units: vec![a],
                to: queued_to,
                queue: true
            },
            &mut events
        ));
        assert_eq!(unit_order(&world, a), Some(Order::Move { to: queued_to }));

        assert!(apply_command(
            &mut world,
            PlayerId(0),
            &Command::Stop { units: vec![a] },
            &mut events
        ));
        assert_eq!(unit_order(&world, a), Some(Order::Idle));
        assert_eq!(unit_order(&world, b), Some(Order::Move { to }));
        assert!(events.is_empty());
    }

    #[test]
    fn move_ignores_unknown_stale_other_owner_and_non_unit_ids() {
        let mut world = World::new(12);
        let owned = spawn_settler(&mut world, PlayerId(0), Pos::new(0, 0));
        let other = spawn_settler(&mut world, PlayerId(1), Pos::new(0, 0));
        let non_unit = world
            .entities
            .insert(DefId(0), PlayerId(0), Pos::new(0, 0), 10);
        let stale = EntityId {
            index: owned.index,
            generation: owned.generation + 1,
        };
        let unknown = EntityId {
            index: 999,
            generation: 1,
        };
        let before = world.checksum();
        let mut events = Vec::new();

        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Move {
                units: vec![other, non_unit, stale, unknown],
                to: Pos::new(1, 1),
                queue: false
            },
            &mut events
        ));
        assert!(events.is_empty());
        assert_eq!(world.checksum(), before);
        assert_eq!(unit_order(&world, other), Some(Order::Idle));

        // Duplicate ids are harmless and the command still reports an effect.
        assert!(apply_command(
            &mut world,
            PlayerId(0),
            &Command::Move {
                units: vec![owned, owned, owned],
                to: Pos::new(1, 1),
                queue: false
            },
            &mut events
        ));
        assert_eq!(
            unit_order(&world, owned),
            Some(Order::Move { to: Pos::new(1, 1) })
        );
    }

    #[test]
    fn non_unit_entities_and_other_commands_change_nothing() {
        let mut world = World::new(3);
        let id = world
            .entities
            .insert(DefId(1), PlayerId(0), Pos::new(0, 0), 10);
        let before = world.checksum();
        let mut events = Vec::new();

        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Move {
                units: vec![id],
                to: Pos::new(1, 2),
                queue: false
            },
            &mut events
        ));
        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::Stop { units: vec![id] },
            &mut events
        ));
        assert!(!apply_command(
            &mut world,
            PlayerId(0),
            &Command::AttackMove {
                units: vec![id],
                to: Pos::new(1, 2),
                queue: false
            },
            &mut events
        ));
        assert!(events.is_empty());
        assert_eq!(world.checksum(), before);
    }
}
