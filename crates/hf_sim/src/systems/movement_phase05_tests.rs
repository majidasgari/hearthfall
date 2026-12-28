//! Restored phase-05 movement tests, rewritten for the route-based World API.
//!
//! Every `world.step` call is one movement tick and runs planning plus movement, so the
//! old `run` assertions become `step(&[], ...)` assertions with the same numbers.

use hf_core::{DefId, EntityId, PlayerId, Pos, isqrt};

use crate::apply::apply_command;
use crate::command::{Command, Stance};
use crate::entity::{Order, Route, UnitState};
use crate::world::World;

fn spawn_settler(world: &mut World, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, PlayerId(0), pos)
        .expect("settler spawns")
}

fn order_move(world: &mut World, id: EntityId, to: Pos) {
    let mut events = Vec::new();
    apply_command(
        world,
        PlayerId(0),
        &Command::Move {
            units: vec![id],
            to,
            queue: false,
        },
        &mut events,
    );
}

fn set_facing(world: &mut World, id: EntityId, facing: u8) {
    world
        .entities
        .get_mut(id)
        .expect("unit is live")
        .unit
        .as_mut()
        .expect("unit state exists")
        .facing = facing;
}

fn pos_of(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("unit is live").pos
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("unit is live")
        .unit
        .clone()
        .expect("unit state exists")
}

#[test]
fn settler_moves_45_per_tick_east_and_keeps_move_order() {
    let mut world = World::new(1);
    let id = spawn_settler(&mut world, Pos::new(0, 0));
    let to = Pos::new(900, 0);
    order_move(&mut world, id, to);
    // Start with a non-east facing so the turn to east is observable.
    set_facing(&mut world, id, 5);

    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), Pos::new(45, 0));
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Move { to });
    assert_eq!(unit.facing, 0);

    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), Pos::new(90, 0));
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Move { to });
    assert_eq!(unit.facing, 0);
}

#[test]
fn reaching_target_clamps_pos_sets_idle_and_faces_old_delta() {
    let mut world = World::new(2);
    let id = spawn_settler(&mut world, Pos::new(100, 100));
    let to = Pos::new(130, 130);
    order_move(&mut world, id, to);

    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), to);
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.facing, 1, "delta (30, 30) faces south-east");

    // A unit already on target still finishes the order but keeps facing.
    order_move(&mut world, id, to);
    set_facing(&mut world, id, 5);
    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), to);
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.facing, 5);
}

#[test]
fn diagonal_move_uses_integer_formula_and_faces_southeast() {
    let mut world = World::new(3);
    let id = spawn_settler(&mut world, Pos::new(0, 0));
    let to = Pos::new(1500, 1000);
    order_move(&mut world, id, to);

    // Path following first walks to the goal tile's centre (1500, 1500), so the
    // old straight-to-dest numbers (37, 24) no longer apply. The same integer
    // formula gives d = isqrt(1500^2 + 1500^2) = 2121; step = 900 / 20 = 45;
    // dx' = 1500 * 45 / 2121 = 31, dy' = 1500 * 45 / 2121 = 31.
    let d = 2121i64;
    assert_eq!(isqrt(1500 * 1500 + 1500 * 1500), d);
    assert_eq!(1500 * 45 / d, 31);

    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), Pos::new(31, 31));
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Move { to });
    assert_eq!(unit.facing, 1);

    // Second tick from (31, 31): dx = dy = 1469, d = 2077,
    // dx' = dy' = 1469 * 45 / 2077 = 31.
    let d = isqrt(1469 * 1469 + 1469 * 1469);
    assert_eq!(d, 2077);
    assert_eq!(1469 * 45 / d, 31);
    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, id), Pos::new(62, 62));
    assert_eq!(unit_of(&world, id).facing, 1);
}

#[test]
fn idle_units_and_entities_without_unit_state_are_untouched() {
    let mut world = World::new(4);
    let idle = spawn_settler(&mut world, Pos::new(10, 20));
    let hall = world.data.building_key("hall").expect("hall def");
    let plain = world
        .entities
        .insert(hall, PlayerId(0), Pos::new(300, 400), 2400);
    let hp_before = world.entities.get(plain).expect("live").hp;
    let idle_hp_before = world.entities.get(idle).expect("live").hp;

    world.step(&[], &mut Vec::new());
    assert_eq!(pos_of(&world, idle), Pos::new(10, 20));
    let unit = unit_of(&world, idle);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.route, Route::None);
    assert!(!unit.moving);
    assert_eq!(unit.facing, 0);
    assert_eq!(world.entities.get(idle).expect("live").hp, idle_hp_before);

    let entity = world.entities.get(plain).expect("building is live");
    assert!(entity.unit.is_none());
    assert_eq!(entity.pos, Pos::new(300, 400));
    assert_eq!(entity.hp, hp_before);
}

#[test]
fn missing_or_non_unit_definitions_are_skipped() {
    let mut world = World::new(5);
    let hall = world.data.building_key("hall").expect("hall def");
    let non_unit = world
        .entities
        .insert(hall, PlayerId(0), Pos::new(50, 50), 600);
    let missing = world
        .entities
        .insert(DefId(55_000), PlayerId(0), Pos::new(70, 70), 10);
    let target = Pos::new(500, 500);
    let mut before = Vec::new();
    for (id, facing) in [(non_unit, 2), (missing, 4)] {
        // Unit state on a non-unit or unknown definition must be ignored.
        let mut unit = UnitState::idle();
        unit.stance = Stance::Aggressive;
        unit.facing = facing;
        unit.order = Order::Move { to: target };
        unit.dest = target;
        unit.moving = true;
        unit.route = Route::None;
        world.entities.get_mut(id).expect("entity is live").unit = Some(unit);
        let unit = world
            .entities
            .get(id)
            .expect("entity is live")
            .unit
            .as_ref()
            .expect("unit state exists");
        before.push((
            id,
            postcard::to_allocvec(unit).expect("serialize unit state"),
        ));
    }

    for _ in 0..60 {
        world.step(&[], &mut Vec::new());
    }
    for ((id, facing), (_, bytes)) in [(non_unit, 2), (missing, 4)].into_iter().zip(before) {
        let entity = world.entities.get(id).expect("entity is live");
        let unit = entity.unit.as_ref().expect("unit state exists");
        assert_eq!(
            postcard::to_allocvec(unit).expect("serialize unit state"),
            bytes,
            "unit state of {id:?} changed after 60 ticks"
        );
        assert_eq!(unit.order, Order::Move { to: target });
        assert_eq!(unit.facing, facing);
        assert_eq!(unit.dest, target);
        assert_eq!(unit.route, Route::None);
        assert!(unit.moving);
    }
    assert_eq!(pos_of(&world, non_unit), Pos::new(50, 50));
    assert_eq!(pos_of(&world, missing), Pos::new(70, 70));
    // One definition is a building, the other is not in the data at all.
    assert!(world.data.unit(hall).is_none());
    assert!(world.data.unit(DefId(55_000)).is_none());
}

#[test]
fn identical_worlds_step_identically() {
    fn build(seed: u64) -> World {
        let mut world = World::new(seed);
        let east = spawn_settler(&mut world, Pos::new(0, 0));
        order_move(&mut world, east, Pos::new(900, 0));
        let diagonal = spawn_settler(&mut world, Pos::new(2000, 2000));
        order_move(&mut world, diagonal, Pos::new(0, 0));
        let close = spawn_settler(&mut world, Pos::new(5000, 5000));
        order_move(&mut world, close, Pos::new(5020, 5010));
        let _idle = spawn_settler(&mut world, Pos::new(-100, 50));
        let hall = world.data.building_key("hall").expect("hall def");
        world
            .entities
            .insert(hall, PlayerId(1), Pos::new(3000, 3000), 2400);
        world
    }

    let mut a = build(77);
    let mut b = build(77);
    assert_eq!(a.checksum(), b.checksum());
    let ids: Vec<EntityId> = a.entities.iter().map(|entity| entity.id).collect();
    for tick in 0..60 {
        let mut events = Vec::new();
        a.step(&[], &mut events);
        b.step(&[], &mut events);
        assert_eq!(
            a.checksum(),
            b.checksum(),
            "checksums differ at tick {tick}"
        );
        for &id in &ids {
            let ea = a.entities.get(id).expect("a is live");
            let eb = b.entities.get(id).expect("b is live");
            assert_eq!(ea.pos, eb.pos);
            assert_eq!(ea.unit, eb.unit);
            assert_eq!(ea.hp, eb.hp);
        }
    }
    // The world really moved and settled within the 60 ticks.
    let east = a.entities.get(ids[0]).expect("east unit is live");
    assert_eq!(east.pos, Pos::new(900, 0));
    assert_eq!(east.unit.as_ref().map(|unit| unit.order), Some(Order::Idle));
    let close = a.entities.get(ids[2]).expect("close unit is live");
    assert_eq!(close.pos, Pos::new(5020, 5010));
    assert_eq!(
        close.unit.as_ref().map(|unit| unit.order),
        Some(Order::Idle)
    );
}
