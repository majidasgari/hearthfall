//! Integration tests for stances and attack-move targeting (phase 10, task
//! 9.3). Auto-target priority and tie-breaking live in `target_priority.rs`.
//! Only `systems::target::run` is driven directly so the tests do not depend
//! on combat or movement being finished.

use hf_core::{EntityId, PlayerId, Pos};
use hf_sim::systems::target;
use hf_sim::{Command, Order, Route, Stance, World, apply_command};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
/// Stand-in for a unit's spawn position / home post in these tests.
const START: Pos = Pos::new(500, 500);

fn spawn(world: &mut World, owner: PlayerId, key: &str, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn unit_mut(world: &mut World, id: EntityId) -> &mut hf_sim::UnitState {
    world
        .entities
        .get_mut(id)
        .expect("entity is live")
        .unit
        .as_mut()
        .expect("unit state exists")
}

fn unit_of(world: &World, id: EntityId) -> hf_sim::UnitState {
    world
        .entities
        .get(id)
        .expect("entity is live")
        .unit
        .clone()
        .expect("unit state exists")
}

fn set_stance(world: &mut World, id: EntityId, stance: Stance) {
    unit_mut(world, id).stance = stance;
}

fn kill(world: &mut World, id: EntityId) {
    world.entities.get_mut(id).expect("entity is live").hp = 0;
}

#[test]
fn hold_ground_acquires_without_moving() {
    let mut world = World::new(9303);
    let me = spawn(&mut world, P0, "levy", START);
    set_stance(&mut world, me, Stance::HoldGround);
    // 4000 units away: in sight (5000) but far outside a levy's melee range.
    let enemy = spawn(&mut world, P1, "levy", Pos::new(4500, 500));

    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, Some(enemy));
    assert!(!unit.moving, "HoldGround never walks toward a target");
    assert_eq!(unit.dest, START);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.stance, Stance::HoldGround);
}

#[test]
fn defensive_acquires_then_returns_home() {
    let mut world = World::new(9304);
    let pos = Pos::new(9500, 9500);
    let home = Pos::new(500, 9500);
    let me = spawn(&mut world, P0, "levy", pos);
    {
        let unit = unit_mut(&mut world, me);
        unit.stance = Stance::Defensive;
        unit.home = home;
    }
    let enemy = spawn(&mut world, P1, "levy", Pos::new(10900, 9500)); // dist 1400

    // An enemy in sight is acquired instead of walking home.
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, Some(enemy));
    assert!(!unit.moving);
    assert_eq!(unit.dest, pos);
    assert_eq!(unit.order, Order::Idle);

    // The target is gone: clear it and head back to the post, still Idle.
    kill(&mut world, enemy);
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert_eq!(unit.dest, home);
    assert!(unit.moving);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.route, Route::None);

    // Once at home the unit stays there.
    {
        let entity = world.entities.get_mut(me).expect("entity is live");
        entity.pos = home;
        let unit = entity.unit.as_mut().expect("unit state exists");
        unit.dest = home;
        unit.moving = false;
        unit.route = Route::None;
    }
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert_eq!(unit.dest, home);
    assert!(!unit.moving, "a unit already at its post stays put");
}

#[test]
fn no_attack_ignores_hostiles() {
    let mut world = World::new(9305);
    let me = spawn(&mut world, P0, "levy", START);
    set_stance(&mut world, me, Stance::NoAttack);
    let enemy = spawn(&mut world, P1, "levy", Pos::new(1500, 500));

    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert!(!unit.moving);
    assert_eq!(unit.dest, START);

    // Even a target that was already recorded is dropped.
    unit_mut(&mut world, me).target = Some(enemy);
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert!(!unit.moving);
    assert_eq!(unit.dest, START);
    assert_eq!(unit.order, Order::Idle);
}

#[test]
fn aggressive_acquires_and_stops_at_current_position() {
    let mut world = World::new(9306);
    let me = spawn(&mut world, P0, "levy", START);
    {
        let unit = unit_mut(&mut world, me);
        unit.stance = Stance::Aggressive;
        unit.moving = true;
        unit.dest = Pos::new(4000, 4000);
        unit.path = vec![Pos::new(1500, 1500)];
    }
    let enemy = spawn(&mut world, P1, "levy", Pos::new(1800, 500));

    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, Some(enemy));
    assert!(
        !unit.moving,
        "acquiring a target stops the unit where it stands"
    );
    assert_eq!(unit.dest, START);
    assert!(unit.path.is_empty());
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.stance, Stance::Aggressive);
}

#[test]
fn attack_move_engages_then_resumes() {
    let mut world = World::new(9307);
    let me = spawn(&mut world, P0, "levy", START);
    let to = Pos::new(8000, 500);
    {
        let unit = unit_mut(&mut world, me);
        unit.order = Order::AttackMove { to };
        unit.dest = to;
        unit.moving = true;
    }

    // With no hostile in sight the unit keeps travelling to `to`.
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert!(unit.moving);
    assert_eq!(unit.dest, to);

    // A hostile in sight stops it to fight.
    let enemy = spawn(&mut world, P1, "levy", Pos::new(2200, 500)); // dist 1700
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, Some(enemy));
    assert!(!unit.moving);
    assert_eq!(unit.dest, START);
    assert_eq!(unit.order, Order::AttackMove { to });

    // The target is removed: clear it and resume the march on the same tick.
    assert!(world.entities.remove(enemy).is_some());
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert_eq!(unit.dest, to);
    assert!(unit.moving);
    assert_eq!(unit.order, Order::AttackMove { to });

    // Arrived at `to` with nothing in sight: stay stopped, order unchanged.
    {
        let entity = world.entities.get_mut(me).expect("entity is live");
        entity.pos = to;
        let unit = entity.unit.as_mut().expect("unit state exists");
        unit.dest = to;
        unit.moving = false;
        unit.home = to;
    }
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert!(!unit.moving, "already at the attack-move destination");
    assert_eq!(unit.dest, to);
    assert_eq!(unit.order, Order::AttackMove { to });
}

#[test]
fn attack_move_does_not_drop_a_far_target() {
    let mut world = World::new(9308);
    let me = spawn(&mut world, P0, "levy", START);
    let to = Pos::new(8000, 500);
    let far = spawn(&mut world, P1, "levy", Pos::new(30_000, 500)); // far outside sight
    {
        let unit = unit_mut(&mut world, me);
        unit.order = Order::AttackMove { to };
        unit.target = Some(far);
        unit.dest = Pos::new(3000, 500);
        unit.moving = true;
    }

    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, Some(far), "AttackMove pursues beyond sight");
    assert!(unit.moving);
    assert_eq!(unit.dest, Pos::new(3000, 500));
    assert_eq!(unit.order, Order::AttackMove { to });
}

#[test]
fn idle_targets_that_leave_sight_are_cleared() {
    let mut world = World::new(9309);
    let aggressive = spawn(&mut world, P0, "levy", START);
    let defensive_pos = Pos::new(500, 1500);
    let defensive = spawn(&mut world, P0, "levy", defensive_pos);
    let far = spawn(&mut world, P1, "levy", Pos::new(30_000, 3000));
    unit_mut(&mut world, aggressive).target = Some(far);
    unit_mut(&mut world, defensive).target = Some(far);

    target::run(&mut world);
    let unit = unit_of(&world, aggressive);
    assert_eq!(unit.target, None, "target left sight");
    assert!(!unit.moving);
    assert_eq!(unit.dest, START, "Aggressive does not return home");
    let unit = unit_of(&world, defensive);
    assert_eq!(unit.target, None, "target left sight");
    assert!(!unit.moving, "already at its home post");
    assert_eq!(unit.dest, defensive_pos);

    // A stale id is cleared safely without panicking.
    unit_mut(&mut world, aggressive).target = Some(EntityId {
        index: 9999,
        generation: 7,
    });
    target::run(&mut world);
    assert_eq!(unit_of(&world, aggressive).target, None);
}

#[test]
fn explicit_orders_are_left_alone() {
    let mut world = World::new(9310);
    let me = spawn(&mut world, P0, "levy", START);
    let enemy = spawn(&mut world, P1, "levy", Pos::new(1500, 500));
    let orders = [
        Order::Attack { target: enemy },
        Order::Move {
            to: Pos::new(3000, 3000),
        },
        Order::Gather { target: enemy },
        Order::Build { site: enemy },
        Order::Repair { site: enemy },
    ];
    for order in orders {
        {
            let unit = unit_mut(&mut world, me);
            unit.order = order;
            unit.target = Some(enemy);
            unit.moving = false;
            unit.dest = START;
            unit.route = Route::None;
            unit.home = START;
        }
        target::run(&mut world);
        let unit = unit_of(&world, me);
        assert_eq!(
            unit.order, order,
            "target.rs must not rewrite explicit orders"
        );
        assert_eq!(unit.target, Some(enemy));
        assert!(!unit.moving);
        assert_eq!(unit.dest, START);
    }
}

#[test]
fn set_stance_command_changes_acquisition() {
    let mut world = World::new(9311);
    let me = spawn(&mut world, P0, "levy", START);
    let enemy = spawn(&mut world, P1, "levy", Pos::new(1500, 500));
    let mut events = Vec::new();

    let changed = apply_command(
        &mut world,
        P0,
        &Command::SetStance {
            units: vec![me],
            stance: Stance::NoAttack,
        },
        &mut events,
    );
    assert!(changed);
    assert_eq!(unit_of(&world, me).stance, Stance::NoAttack);
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None, "NoAttack never acquires");
    assert!(!unit.moving);

    let changed = apply_command(
        &mut world,
        P0,
        &Command::SetStance {
            units: vec![me],
            stance: Stance::Defensive,
        },
        &mut events,
    );
    assert!(changed);
    assert_eq!(unit_of(&world, me).stance, Stance::Defensive);
    target::run(&mut world);
    assert_eq!(unit_of(&world, me).target, Some(enemy));

    // Another player's units are not changed by the command.
    let changed = apply_command(
        &mut world,
        P0,
        &Command::SetStance {
            units: vec![enemy],
            stance: Stance::NoAttack,
        },
        &mut events,
    );
    assert!(!changed);
    assert_eq!(unit_of(&world, enemy).stance, Stance::Aggressive);
}
