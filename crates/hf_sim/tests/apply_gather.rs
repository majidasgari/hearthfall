//! Command-level checks for `Command::Gather`: state setup, clearing, validation
//! and the one-worker rule for field nodes.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, GatherPhase, Order, Resource, Route, SimEvent, World, apply_command};

fn spawn_settler(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world.spawn_unit(def, owner, pos).expect("settler spawns")
}

fn spawn_node(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).expect("node key");
    world.spawn_resource(def, tile).expect("node spawns")
}

fn gather(world: &mut World, issuer: PlayerId, units: Vec<EntityId>, target: EntityId) -> bool {
    let mut events: Vec<SimEvent> = Vec::new();
    apply_command(
        world,
        issuer,
        &Command::Gather {
            units,
            target,
            queue: false,
        },
        &mut events,
    )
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

#[test]
fn gather_sets_the_order_and_stop_or_move_clears_it() {
    let mut world = World::new(11);
    let bush = spawn_node(&mut world, "berry_bush", Tile { x: 10, y: 10 });
    let settler = spawn_settler(
        &mut world,
        PlayerId(0),
        Pos::tile_center(Tile { x: 10, y: 11 }),
    );
    let target_pos = world.entities.get(bush).expect("bush is live").pos;

    assert!(gather(&mut world, PlayerId(0), vec![settler], bush));
    let unit = unit_of(&world, settler);
    assert_eq!(unit.order, Order::Gather { target: bush });
    let state = unit.gather.as_ref().expect("gather state");
    assert_eq!(state.target, bush);
    assert_eq!(state.carrying, 0);
    assert_eq!(state.res, Resource::Food);
    assert_eq!(state.phase, GatherPhase::ToNode);
    assert_eq!(unit.dest, target_pos);
    assert!(unit.moving);
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());

    // Stop clears the gather cycle and returns to idle.
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        PlayerId(0),
        &Command::Stop {
            units: vec![settler],
        },
        &mut events,
    ));
    let unit = unit_of(&world, settler);
    assert_eq!(unit.order, Order::Idle);
    assert!(unit.gather.is_none());
    assert!(!unit.moving);
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());

    // A queued Move becomes a waypoint without disturbing the current Gather.
    assert!(gather(&mut world, PlayerId(0), vec![settler], bush));
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        PlayerId(0),
        &Command::Move {
            units: vec![settler],
            to: Pos::new(4000, 4000),
            queue: true,
        },
        &mut events,
    ));
    let unit = unit_of(&world, settler);
    assert_eq!(unit.order, Order::Gather { target: bush });
    assert!(unit.gather.is_some());
    assert_eq!(
        unit.order_queue,
        vec![Order::Move {
            to: Pos::new(4000, 4000)
        }]
    );
    // A non-queued Move replaces Gather and drops the gather cycle.
    assert!(apply_command(
        &mut world,
        PlayerId(0),
        &Command::Move {
            units: vec![settler],
            to: Pos::new(4000, 4000),
            queue: false,
        },
        &mut events,
    ));
    let unit = unit_of(&world, settler);
    assert_eq!(
        unit.order,
        Order::Move {
            to: Pos::new(4000, 4000)
        }
    );
    assert!(unit.order_queue.is_empty());
    assert!(unit.gather.is_none());
    assert!(unit.moving);
}

#[test]
fn gather_ignores_targets_without_resources_and_unowned_units() {
    let mut world = World::new(12);
    let hall_def = world.data.building_key("hall").expect("hall def");
    let hall = world
        .spawn_building(hall_def, PlayerId(0), Tile { x: 2, y: 2 })
        .expect("hall spawns");
    let bush = spawn_node(&mut world, "berry_bush", Tile { x: 10, y: 10 });
    let owned = spawn_settler(
        &mut world,
        PlayerId(0),
        Pos::tile_center(Tile { x: 10, y: 11 }),
    );
    let other = spawn_settler(
        &mut world,
        PlayerId(1),
        Pos::tile_center(Tile { x: 11, y: 10 }),
    );
    let missing = EntityId {
        index: 999,
        generation: 1,
    };

    assert!(!gather(&mut world, PlayerId(0), vec![owned], hall));
    assert!(!gather(&mut world, PlayerId(0), vec![owned], missing));
    assert!(!gather(&mut world, PlayerId(1), vec![owned], bush));
    assert!(!gather(&mut world, PlayerId(0), vec![other], bush));
    assert!(unit_of(&world, owned).gather.is_none());
    assert_eq!(unit_of(&world, owned).order, Order::Idle);
    assert!(unit_of(&world, other).gather.is_none());

    // Duplicate ids are harmless; the command still reports an effect.
    assert!(gather(&mut world, PlayerId(0), vec![owned, owned], bush));
    assert_eq!(unit_of(&world, owned).order, Order::Gather { target: bush });
}

#[test]
fn a_field_accepts_only_one_worker_even_in_one_command() {
    let mut world = World::new(13);
    let field_def = world
        .data
        .building_key("field")
        .expect("field building def");
    let field = world
        .spawn_building(field_def, PlayerId(0), Tile { x: 20, y: 20 })
        .expect("field spawns");
    let first = spawn_settler(
        &mut world,
        PlayerId(0),
        Pos::tile_center(Tile { x: 19, y: 20 }),
    );
    let second = spawn_settler(
        &mut world,
        PlayerId(0),
        Pos::tile_center(Tile { x: 19, y: 21 }),
    );

    // Both units come in one command: the first takes the field, the second is ignored.
    assert!(gather(&mut world, PlayerId(0), vec![first, second], field));
    let first_unit = unit_of(&world, first);
    assert_eq!(first_unit.order, Order::Gather { target: field });
    let state = first_unit.gather.as_ref().expect("first gathers");
    assert_eq!(state.res, Resource::Food);
    assert_eq!(state.phase, GatherPhase::ToNode);
    let second_unit = unit_of(&world, second);
    assert_eq!(second_unit.order, Order::Idle);
    assert!(second_unit.gather.is_none());

    // The worker itself may re-issue its order; nobody else may join.
    assert!(gather(&mut world, PlayerId(0), vec![first], field));
    assert!(!gather(&mut world, PlayerId(0), vec![second], field));
    assert!(unit_of(&world, second).gather.is_none());
    assert_eq!(
        unit_of(&world, first).order,
        Order::Gather { target: field }
    );
}
