//! Queued-order cleanup on garrison and transport entry.

use hf_sim::{
    Command, EntityId, Map, Order, PlayerId, Pos, Route, Terrain, Tile, UnitState, World,
    apply_command,
};

const P0: PlayerId = PlayerId(0);

fn spawn_unit(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).unwrap();
    world.spawn_unit(def, P0, Pos::tile_center(tile)).unwrap()
}

fn spawn_building(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).unwrap();
    world.spawn_building(def, P0, tile).unwrap()
}

fn apply(world: &mut World, command: &Command) -> bool {
    apply_command(world, P0, command, &mut Vec::new())
}

fn tick(world: &mut World, ticks: u32) {
    let mut events = Vec::new();
    for _ in 0..ticks {
        world.step(&[], &mut events);
    }
}

fn unit(world: &World, id: EntityId) -> UnitState {
    world.entities.get(id).unwrap().unit.clone().unwrap()
}

fn set_queue(world: &mut World, id: EntityId, orders: Vec<Order>) {
    let entity = world.entities.get_mut(id).unwrap();
    entity.unit.as_mut().unwrap().order_queue = orders;
}

fn fill_water(world: &mut World, x0: u16, x1: u16, y0: u16, y1: u16) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            assert!(world.map.set_terrain(Tile { x, y }, Terrain::DeepWater));
        }
    }
}

#[test]
fn entering_garrison_clears_queue_and_speed_cap_then_restores_saved_order() {
    let mut world = World::new(21);
    let hall = spawn_building(&mut world, "hall", Tile { x: 10, y: 10 });
    let hall_pos = world.entities.get(hall).unwrap().pos;
    let mover = spawn_unit(&mut world, "settler", Tile { x: 11, y: 14 });
    let helper = spawn_unit(&mut world, "settler", Tile { x: 12, y: 14 });
    let move_to = Pos::new(6000, 8000);
    let waypoint = Pos::new(9000, 9000);

    assert!(apply(
        &mut world,
        &Command::Move {
            units: vec![mover, helper],
            to: move_to,
            queue: false,
        }
    ));
    let active = unit(&world, mover);
    assert!(active.speed_cap > 0, "group move caps speed");
    assert!(matches!(active.order, Order::Move { .. }));
    let saved = active.order;
    assert!(apply(
        &mut world,
        &Command::Move {
            units: vec![mover],
            to: waypoint,
            queue: true,
        }
    ));
    assert_eq!(unit(&world, mover).order_queue.len(), 1);

    assert!(apply(
        &mut world,
        &Command::Garrison {
            units: vec![mover],
            target: hall,
        }
    ));
    let state = unit(&world, mover);
    assert_eq!(state.garrisoned, Some(hall));
    assert_eq!(state.order, Order::Idle);
    assert!(state.order_queue.is_empty(), "queued waypoints cleared");
    assert_eq!(state.speed_cap, 0, "speed cap cleared");
    assert_eq!(state.saved_order, Some(saved));
    assert_eq!(state.route, Route::None);
    assert!(!state.moving);
    assert_eq!(world.entities.get(mover).unwrap().pos, hall_pos);

    tick(&mut world, 25);
    let inside = unit(&world, mover);
    assert_eq!(inside.garrisoned, Some(hall));
    assert_eq!(inside.order, Order::Idle);
    assert!(inside.order_queue.is_empty(), "queue stays empty inside");
    assert_eq!(inside.saved_order, Some(saved));
    assert_eq!(world.entities.get(mover).unwrap().pos, hall_pos);

    assert!(apply(&mut world, &Command::Ungarrison { building: hall }));
    let out = unit(&world, mover);
    assert_eq!(out.garrisoned, None);
    assert_eq!(out.order, saved);
    assert_eq!(out.saved_order, None);
    assert!(out.order_queue.is_empty(), "queue empty after ungarrison");
    assert_eq!(out.speed_cap, 0);
}

#[test]
fn garrisoned_unit_does_not_consume_manually_queued_orders() {
    let mut world = World::new(22);
    let hall = spawn_building(&mut world, "hall", Tile { x: 10, y: 10 });
    let unit_id = spawn_unit(&mut world, "settler", Tile { x: 11, y: 14 });
    assert!(apply(
        &mut world,
        &Command::Garrison {
            units: vec![unit_id],
            target: hall,
        }
    ));
    let queued = Order::Move {
        to: Pos::new(7000, 7000),
    };
    set_queue(&mut world, unit_id, vec![queued]);

    tick(&mut world, 10);
    let state = unit(&world, unit_id);
    assert_eq!(state.garrisoned, Some(hall));
    assert_eq!(state.order, Order::Idle, "order not activated");
    assert_eq!(state.order_queue, vec![queued], "queued order not consumed");
    assert!(!state.moving);
}

#[test]
fn boarding_transport_clears_queue_and_speed_cap_then_restores_order() {
    let mut world = World::new(23);
    world.map = Map::new(24, 18, Terrain::Grass);
    fill_water(&mut world, 5, 18, 5, 10);
    let ferry = spawn_unit(&mut world, "ferry", Tile { x: 10, y: 5 });
    let levy_a = spawn_unit(&mut world, "levy", Tile { x: 9, y: 4 });
    let levy_b = spawn_unit(&mut world, "levy", Tile { x: 10, y: 4 });
    let move_to = Pos::new(7000, 3000);
    let waypoint = Pos::new(5000, 1500);
    let units = vec![levy_a, levy_b];

    assert!(apply(
        &mut world,
        &Command::Move {
            units: units.clone(),
            to: move_to,
            queue: false,
        }
    ));
    let saved: Vec<Order> = units
        .iter()
        .map(|&id| {
            let state = unit(&world, id);
            assert!(state.speed_cap > 0, "group move caps speed");
            assert!(matches!(state.order, Order::Move { .. }));
            state.order
        })
        .collect();
    assert!(apply(
        &mut world,
        &Command::Move {
            units: vec![levy_a],
            to: waypoint,
            queue: true,
        }
    ));
    assert_eq!(unit(&world, levy_a).order_queue.len(), 1);

    assert!(apply(
        &mut world,
        &Command::Garrison {
            units: units.clone(),
            target: ferry,
        }
    ));
    for (slot, &id) in units.iter().enumerate() {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, Some(ferry));
        assert_eq!(state.order, Order::Idle);
        assert!(state.order_queue.is_empty(), "queued waypoints cleared");
        assert_eq!(state.speed_cap, 0, "speed cap cleared");
        assert_eq!(state.saved_order, Some(saved[slot]));
        assert_eq!(state.route, Route::None);
        assert!(!state.moving);
    }

    tick(&mut world, 15);
    for (slot, &id) in units.iter().enumerate() {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, Some(ferry));
        assert_eq!(state.order, Order::Idle);
        assert!(state.order_queue.is_empty());
        assert_eq!(state.saved_order, Some(saved[slot]));
    }

    let queued = Order::Move {
        to: Pos::new(4000, 4000),
    };
    set_queue(&mut world, levy_b, vec![queued]);
    tick(&mut world, 5);
    let defensive = unit(&world, levy_b);
    assert_eq!(defensive.order, Order::Idle, "order not activated");
    assert_eq!(
        defensive.order_queue,
        vec![queued],
        "queued order not consumed"
    );
    set_queue(&mut world, levy_b, Vec::new());

    assert!(apply(&mut world, &Command::Ungarrison { building: ferry }));
    for (slot, &id) in units.iter().enumerate() {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, None);
        assert_eq!(state.order, saved[slot]);
        assert_eq!(state.saved_order, None);
        assert!(state.order_queue.is_empty());
        assert_eq!(state.speed_cap, 0);
    }
}
