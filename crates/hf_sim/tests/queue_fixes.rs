//! Regression tests for order-queue fixes: attack clearing, queued group
//! speed caps and the field one-worker rule for queued gatherers.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Formation, Order, UnitState, World, apply_command};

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

fn pos_of(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is live").pos
}

fn step(world: &mut World) {
    world.step(&[], &mut Vec::new());
}

#[test]
fn attack_not_queued_clears_queued_orders() {
    let mut world = World::new(31_001);
    let unit = spawn(&mut world, P0, "levy", Pos::new(5_000, 5_000));
    let enemy = spawn(&mut world, P1, "levy", Pos::new(9_000, 5_000));
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![unit],
            to: Pos::new(7_000, 5_000),
            queue: true,
        },
        &mut events,
    ));
    let queued = unit_of(&world, unit);
    assert_eq!(queued.order, Order::Idle);
    assert_eq!(queued.order_queue.len(), 1);
    assert_eq!(queued.queued_speed_caps, vec![0]);

    assert!(apply_command(
        &mut world,
        P0,
        &Command::Attack {
            units: vec![unit],
            target: enemy,
            queue: false,
        },
        &mut events,
    ));
    let state = unit_of(&world, unit);
    assert_eq!(state.order, Order::Attack { target: enemy });
    assert!(state.order_queue.is_empty());
    assert!(state.queued_speed_caps.is_empty());
    assert_eq!(state.target, Some(enemy));
    assert!(!state.moving);
}

#[test]
fn queued_group_move_applies_slowest_cap_on_activation() {
    let mut world = World::new(31_102);
    // Two lanes far apart so separation never adds extra displacement.
    let outrider = spawn(&mut world, P0, "outrider", Pos::new(10_000, 10_000));
    let settler = spawn(&mut world, P0, "settler", Pos::new(10_000, 18_000));
    let slow = world.speed_of(settler);
    assert_eq!(world.speed_of(outrider), 1360);
    assert_eq!(slow, 900);
    let ids = vec![outrider, settler];
    let to = Pos::new(24_000, 14_000);
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        P0,
        &Command::SetFormation {
            units: ids.clone(),
            formation: Formation::Line,
        },
        &mut events,
    ));
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: ids.clone(),
            to,
            queue: true,
        },
        &mut events,
    ));
    for &id in &ids {
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.order_queue.len(), 1);
        assert_eq!(unit.queued_speed_caps, vec![slow]);
    }

    step(&mut world);
    for &id in &ids {
        let unit = unit_of(&world, id);
        assert!(matches!(unit.order, Order::Move { .. }));
        assert_eq!(unit.speed_cap, slow);
        assert!(unit.order_queue.is_empty());
        assert!(unit.queued_speed_caps.is_empty());
    }
    let before: Vec<Pos> = ids.iter().map(|&id| pos_of(&world, id)).collect();
    let ticks = 60i64;
    for _ in 0..ticks {
        step(&mut world);
    }
    let limit = i64::from(slow / 20) * ticks;
    for (index, &id) in ids.iter().enumerate() {
        let moved = pos_of(&world, id).dist(before[index]);
        assert!(moved <= limit, "unit {id:?} moved {moved} > limit {limit}");
        assert!(moved >= limit - 300, "unit {id:?} barely moved: {moved}");
        let unit = unit_of(&world, id);
        assert_eq!(unit.speed_cap, slow);
        assert!(matches!(unit.order, Order::Move { .. }));
    }
}

#[test]
fn queued_field_gather_accepts_only_one_worker() {
    let mut world = World::new(31_203);
    let field_def = world
        .data
        .building_key("field")
        .expect("field building def");
    let field = world
        .spawn_building(field_def, P0, Tile { x: 20, y: 20 })
        .expect("field spawns");
    let first = spawn(
        &mut world,
        P0,
        "settler",
        Pos::tile_center(Tile { x: 19, y: 20 }),
    );
    let second = spawn(
        &mut world,
        P0,
        "settler",
        Pos::tile_center(Tile { x: 19, y: 21 }),
    );
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![first, second],
            to: Pos::new(5_000, 5_000),
            queue: false,
        },
        &mut events,
    ));
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Gather {
            units: vec![first, second],
            target: field,
            queue: true,
        },
        &mut events,
    ));
    let queued: usize = [first, second]
        .iter()
        .map(|&id| {
            let unit = unit_of(&world, id);
            assert_eq!(unit.order_queue.len(), unit.queued_speed_caps.len());
            unit.order_queue
                .iter()
                .filter(|order| **order == Order::Gather { target: field })
                .count()
        })
        .sum();
    assert_eq!(queued, 1, "exactly one worker may queue the field");
    assert!(
        unit_of(&world, first)
            .order_queue
            .contains(&Order::Gather { target: field })
    );
    assert!(
        !unit_of(&world, second)
            .order_queue
            .contains(&Order::Gather { target: field })
    );

    // Active worker vs latecomer: a queued gather attempted after another
    // worker is already active on the field is refused by `gather_setup`.
    let mut world = World::new(31_204);
    let field_def = world
        .data
        .building_key("field")
        .expect("field building def");
    let field = world
        .spawn_building(field_def, P0, Tile { x: 20, y: 20 })
        .expect("field spawns");
    let active = spawn(
        &mut world,
        P0,
        "settler",
        Pos::tile_center(Tile { x: 19, y: 20 }),
    );
    let latecomer = spawn(
        &mut world,
        P0,
        "settler",
        Pos::tile_center(Tile { x: 19, y: 21 }),
    );
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Gather {
            units: vec![active],
            target: field,
            queue: false,
        },
        &mut events,
    ));
    assert_eq!(
        unit_of(&world, active).order,
        Order::Gather { target: field }
    );
    // Force a queued gather on the latecomer as if it had been queued before
    // the active worker started.
    world
        .entities
        .get_mut(latecomer)
        .expect("latecomer is live")
        .unit
        .as_mut()
        .expect("unit state")
        .push_queued_order(Order::Gather { target: field }, 0);
    step(&mut world);
    let late = unit_of(&world, latecomer);
    assert_eq!(late.order, Order::Idle);
    assert!(late.order_queue.is_empty());
    assert!(late.queued_speed_caps.is_empty());
    assert_eq!(
        unit_of(&world, active).order,
        Order::Gather { target: field }
    );
}
