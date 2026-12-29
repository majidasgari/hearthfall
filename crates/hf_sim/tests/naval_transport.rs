//! Phase 14 transport-ship death ejects: dying or deleted ferries must unload
//! their passengers safely onto land.

use hf_sim::apply::apply_command;
use hf_sim::path::MoveLayer;
use hf_sim::{
    Command, EntityId, Map, Order, PlayerId, Pos, SimEvent, Terrain, Tile, UnitState, World,
};

const P0: PlayerId = PlayerId(0);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn fill_water(world: &mut World, x0: u16, x1: u16, y0: u16, y1: u16) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            assert!(world.map.set_terrain(Tile { x, y }, Terrain::DeepWater));
        }
    }
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state exists")
}

/// Lake with a ferry on water and two levy adjacent on the north shore.
fn ferry_scene() -> (World, EntityId, Vec<EntityId>) {
    let mut world = World::new(11);
    world.map = Map::new(24, 18, Terrain::Grass);
    fill_water(&mut world, 5, 18, 5, 10);
    let ferry = spawn_unit(&mut world, "ferry", P0, Tile { x: 10, y: 5 });
    let levy = vec![
        spawn_unit(&mut world, "levy", P0, Tile { x: 9, y: 4 }),
        spawn_unit(&mut world, "levy", P0, Tile { x: 10, y: 4 }),
    ];
    (world, ferry, levy)
}

fn board(world: &mut World, ferry: EntityId, levy: &[EntityId]) {
    let mut events = Vec::new();
    assert!(apply_command(
        world,
        P0,
        &Command::Garrison {
            units: levy.to_vec(),
            target: ferry,
        },
        &mut events,
    ));
    for &id in levy {
        let state = unit(world, id);
        assert_eq!(state.garrisoned, Some(ferry), "levy boarded the ferry");
        assert_eq!(state.order, Order::Idle);
        assert!(!state.moving);
    }
}

#[test]
fn dead_ferry_ejects_passengers_before_removal() {
    let (mut world, ferry, levy) = ferry_scene();
    let move_target = Pos::tile_center(Tile { x: 7, y: 2 });
    // Give one passenger a prior Move order before boarding.
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![levy[0]],
            to: move_target,
            queue: false,
        },
        &mut events,
    ));
    assert_eq!(unit(&world, levy[0]).order, Order::Move { to: move_target });
    events.clear();
    board(&mut world, ferry, &levy);
    assert_eq!(
        unit(&world, levy[0]).saved_order,
        Some(Order::Move { to: move_target })
    );

    world.entities.get_mut(ferry).unwrap().hp = 0;
    events.clear();
    world.step(&[], &mut events);

    assert!(!world.entities.contains(ferry), "dead ferry removed");
    assert!(events.contains(&SimEvent::Died { id: ferry }));
    let land = world.pass_grid(MoveLayer::Land);
    for &id in &levy {
        let entity = world.entities.get(id).expect("passenger survives");
        let state = entity.unit.as_ref().expect("passenger unit state");
        assert_eq!(state.garrisoned, None, "passenger ejected");
        assert!(!state.moving, "passenger not moving");
        let tile = entity.pos.tile();
        assert!(land.get(tile), "passenger {id:?} on land {tile:?}");
        assert!(
            !events.contains(&SimEvent::Died { id }),
            "passenger {id:?} did not die"
        );
    }
    let state = unit(&world, levy[0]);
    assert_eq!(state.saved_order, None);
    assert_eq!(state.order, Order::Move { to: move_target });
}

#[test]
fn tusker_kill_ejects_ferry_passengers_before_removal() {
    let (mut world, ferry, levy) = ferry_scene();
    board(&mut world, ferry, &levy);
    let def = world.data.node_key("tusker").expect("tusker definition");
    world
        .spawn_resource(def, Tile { x: 11, y: 4 })
        .expect("tusker spawns");
    world.entities.get_mut(ferry).unwrap().hp = 4;

    let mut events = Vec::new();
    for _ in 0..45 {
        world.step(&[], &mut events);
        if !world.entities.contains(ferry) {
            break;
        }
    }

    assert!(!world.entities.contains(ferry), "bitten ferry removed");
    assert!(events.contains(&SimEvent::Died { id: ferry }));
    let land = world.pass_grid(MoveLayer::Land);
    for &id in &levy {
        let entity = world.entities.get(id).expect("passenger survives");
        assert!(entity.hp > 0, "passenger {id:?} still has hp");
        let state = entity.unit.as_ref().expect("passenger unit state");
        assert_eq!(state.garrisoned, None, "passenger ejected");
        assert!(!state.moving, "passenger not moving");
        let tile = entity.pos.tile();
        assert!(land.get(tile), "passenger {id:?} on land {tile:?}");
        assert!(
            !events.contains(&SimEvent::Died { id }),
            "passenger {id:?} did not die"
        );
    }
}

#[test]
fn delete_ferry_command_ejects_passengers() {
    let (mut world, ferry, levy) = ferry_scene();
    board(&mut world, ferry, &levy);
    let mut events = Vec::new();
    let deleted = apply_command(
        &mut world,
        P0,
        &Command::Delete { entity: ferry },
        &mut events,
    );
    assert!(deleted, "Delete on owned ferry has an effect");
    assert!(!world.entities.contains(ferry), "ferry is gone");
    let land = world.pass_grid(MoveLayer::Land);
    for &id in &levy {
        let entity = world.entities.get(id).expect("passenger survives");
        let state = entity.unit.as_ref().expect("passenger unit state");
        assert_eq!(state.garrisoned, None, "passenger ejected");
        assert!(!state.moving, "passenger not moving");
        let tile = entity.pos.tile();
        assert!(land.get(tile), "passenger {id:?} on land {tile:?}");
        assert!(
            !events.contains(&SimEvent::Died { id }),
            "passenger {id:?} did not die"
        );
    }
}
