//! Command validation and application.

use hf_core::{EntityId, PlayerId};

use crate::command::Command;
use crate::event::SimEvent;
use crate::world::World;

/// Applies one command if it is valid. Returns `true` when the command had an effect.
///
/// Every command is validated in the simulation; invalid commands are ignored and never panic.
/// At this phase only [`Command::Delete`] has an effect; all other commands are accepted by
/// shape only and report `false`.
pub fn apply_command(
    world: &mut World,
    issuer: PlayerId,
    cmd: &Command,
    events: &mut Vec<SimEvent>,
) -> bool {
    match cmd {
        Command::Delete { entity } => delete_entity(world, issuer, *entity, events),
        _ => false,
    }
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

    #[test]
    fn non_delete_commands_change_nothing() {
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
        assert!(events.is_empty());
        assert_eq!(world.checksum(), before);
    }
}
