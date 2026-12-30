//! Regression tests for guard targeting under `Stance::NoAttack`.

use hf_sim::{Command, EntityId, Order, PlayerId, Pos, Stance, UnitState, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, owner: PlayerId, key: &str, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("entity is live")
        .unit
        .clone()
        .expect("unit state exists")
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is live").hp
}

fn step(world: &mut World, cmds: &[(PlayerId, Command)]) {
    let mut events = Vec::new();
    world.step(cmds, &mut events);
}

fn stance(owner: PlayerId, units: &[EntityId], stance: Stance) -> (PlayerId, Command) {
    (
        owner,
        Command::SetStance {
            units: units.to_vec(),
            stance,
        },
    )
}

fn guard_cmd(units: &[EntityId], target: EntityId) -> (PlayerId, Command) {
    (
        P0,
        Command::Guard {
            units: units.to_vec(),
            target,
        },
    )
}

fn attack_cmd(units: &[EntityId], target: EntityId) -> (PlayerId, Command) {
    (
        P0,
        Command::Attack {
            units: units.to_vec(),
            target,
            queue: false,
        },
    )
}

#[test]
fn no_attack_guard_never_acquires_hostile_near_charge() {
    let mut world = World::new(51_001);
    let charge_pos = Pos::new(20_000, 20_000);
    let charge = spawn(&mut world, P0, "settler", charge_pos);
    let guard = spawn(&mut world, P0, "levy", Pos::new(20_000, 19_500));
    // Inside two tiles of the charge, well within the three-tile guard range and
    // inside melee reach, so an acquiring guard would fire on it immediately.
    let hostile = spawn(&mut world, P1, "levy", Pos::new(21_000, 20_000));
    let hostile_hp = hp_of(&world, hostile);

    step(
        &mut world,
        &[
            stance(P1, &[hostile], Stance::NoAttack),
            stance(P0, &[charge], Stance::NoAttack),
            stance(P0, &[guard], Stance::NoAttack),
            guard_cmd(&[guard], charge),
        ],
    );

    for _ in 0..30 {
        step(&mut world, &[]);
        let unit = unit_of(&world, guard);
        assert_eq!(unit.target, None, "NoAttack guard must not acquire");
        assert_eq!(unit.order, Order::Guard { target: charge });
        assert!(world.entities.get(hostile).is_some());
        assert_eq!(hp_of(&world, hostile), hostile_hp, "no attack fired");
    }
}

#[test]
fn no_attack_guards_drop_existing_target_and_stop_damage() {
    let mut world = World::new(51_002);
    let charge_pos = Pos::new(20_000, 20_000);
    let charge = spawn(&mut world, P0, "settler", charge_pos);
    let guard = spawn(&mut world, P0, "levy", Pos::new(20_000, 19_500));
    let hostile = spawn(&mut world, P1, "levy", Pos::new(21_000, 20_000));
    world.entities.get_mut(hostile).expect("hostile live").hp = 5_000;
    let initial_hp = hp_of(&world, hostile);

    step(
        &mut world,
        &[
            stance(P1, &[hostile], Stance::NoAttack),
            stance(P0, &[charge], Stance::NoAttack),
            guard_cmd(&[guard], charge),
        ],
    );

    let mut acquired = false;
    for _ in 0..200 {
        step(&mut world, &[]);
        if unit_of(&world, guard).target == Some(hostile) {
            acquired = true;
            break;
        }
    }
    assert!(acquired, "Aggressive guard acquires the nearby hostile");

    for _ in 0..10 {
        step(&mut world, &[]);
    }
    assert!(
        hp_of(&world, hostile) < initial_hp,
        "guard fired before the stance change"
    );

    step(&mut world, &[stance(P0, &[guard], Stance::NoAttack)]);
    assert_eq!(
        unit_of(&world, guard).target,
        None,
        "stance change clears stored target"
    );
    let stopped_hp = hp_of(&world, hostile);
    for _ in 0..30 {
        step(&mut world, &[]);
        let unit = unit_of(&world, guard);
        assert_eq!(unit.target, None, "target stays cleared under NoAttack");
        assert_eq!(unit.order, Order::Guard { target: charge });
        assert!(world.entities.get(hostile).is_some());
        assert_eq!(
            hp_of(&world, hostile),
            stopped_hp,
            "hostile stops taking damage after the stance change"
        );
    }
}

#[test]
fn explicit_attack_order_still_fires_under_no_attack() {
    let mut world = World::new(51_003);
    let attacker = spawn(&mut world, P0, "levy", Pos::new(20_000, 20_000));
    let target = spawn(&mut world, P1, "levy", Pos::new(21_000, 20_000));
    world.entities.get_mut(target).expect("target live").hp = 5_000;
    let initial_hp = hp_of(&world, target);

    step(
        &mut world,
        &[
            stance(P1, &[target], Stance::NoAttack),
            stance(P0, &[attacker], Stance::NoAttack),
            attack_cmd(&[attacker], target),
        ],
    );
    let unit = unit_of(&world, attacker);
    assert_eq!(unit.order, Order::Attack { target });
    assert_eq!(unit.target, Some(target));

    for _ in 0..10 {
        step(&mut world, &[]);
        assert_eq!(
            unit_of(&world, attacker).order,
            Order::Attack { target },
            "explicit attack order is preserved"
        );
    }
    assert!(
        hp_of(&world, target) < initial_hp,
        "explicit Attack order fires even under NoAttack"
    );
}
