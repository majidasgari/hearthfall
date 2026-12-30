//! `Attack` and `AttackMove` command handlers.

use hf_core::{EntityId, PlayerId, Pos};

use crate::entity::Order;
use crate::world::World;

/// `Attack`: every owned live unit in `units` attacks `target` until it dies.
///
/// The target must exist, be alive and be hostile to the issuer. Unknown, stale,
/// other-owner and non-unit ids in `units` are ignored.
pub fn attack_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
    queue: bool,
) -> bool {
    let Some(target_entity) = world.entities.get(target) else {
        return false;
    };
    if target_entity.hp <= 0 || !world.hostile(issuer, target_entity.owner) {
        return false;
    }
    let mut changed = false;
    for &id in units {
        let Some((owner, def)) = world
            .entities
            .get(id)
            .map(|entity| (entity.owner, entity.def))
        else {
            continue;
        };
        if owner != issuer || world.data.unit(def).is_none() {
            continue;
        }
        if crate::order_flow::queue_or_apply(world, id, Order::Attack { target }, queue) {
            changed = true;
        }
    }
    changed
}

/// `AttackMove`: every owned live unit in `units` walks toward `to`, stopping to
/// fight any hostile that comes within sight.
pub fn attack_move_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    to: Pos,
    queue: bool,
) -> bool {
    crate::apply_orders::move_command(world, issuer, units, to, queue, true)
}

#[cfg(test)]
mod tests {
    use hf_core::{PlayerId, Pos};

    use crate::command::Command;
    use crate::entity::Order;
    use crate::world::World;

    #[test]
    fn attack_and_attack_move_validate_owner_and_target() {
        let mut world = World::new(5);
        let levy = world
            .data
            .unit_key("levy")
            .and_then(|def| world.spawn_unit(def, PlayerId(0), Pos::new(0, 0)))
            .expect("levy");
        let enemy = world
            .data
            .unit_key("levy")
            .and_then(|def| world.spawn_unit(def, PlayerId(1), Pos::new(5000, 0)))
            .expect("enemy");
        let own = world
            .data
            .unit_key("levy")
            .and_then(|def| world.spawn_unit(def, PlayerId(0), Pos::new(9000, 0)))
            .expect("own");
        assert!(!crate::apply_command(
            &mut world,
            PlayerId(0),
            &Command::Attack {
                units: vec![levy],
                target: own,
                queue: false,
            },
            &mut Vec::new(),
        ));
        assert!(crate::apply_command(
            &mut world,
            PlayerId(0),
            &Command::Attack {
                units: vec![levy],
                target: enemy,
                queue: false,
            },
            &mut Vec::new(),
        ));
        let unit = world
            .entities
            .get(levy)
            .expect("levy")
            .unit
            .clone()
            .expect("unit");
        assert_eq!(unit.order, Order::Attack { target: enemy });
        assert_eq!(unit.target, Some(enemy));
        assert!(!unit.moving);

        assert!(crate::apply_command(
            &mut world,
            PlayerId(0),
            &Command::AttackMove {
                units: vec![levy],
                to: Pos::new(7000, 7000),
                queue: false,
            },
            &mut Vec::new(),
        ));
        let unit = world
            .entities
            .get(levy)
            .expect("levy")
            .unit
            .clone()
            .expect("unit");
        assert_eq!(
            unit.order,
            Order::AttackMove {
                to: Pos::new(7000, 7000)
            }
        );
        assert_eq!(unit.target, None);
        assert!(unit.moving);

        assert!(crate::apply_command(
            &mut world,
            PlayerId(0),
            &Command::Stop { units: vec![levy] },
            &mut Vec::new(),
        ));
        let unit = world
            .entities
            .get(levy)
            .expect("levy")
            .unit
            .clone()
            .expect("unit");
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.target, None);
        assert_eq!(unit.home, Pos::new(0, 0));
    }
}
