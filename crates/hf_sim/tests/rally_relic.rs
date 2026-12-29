//! Rally and direct-gather regression tests for relics (review finding:
//! `can_gather` must never accept a relic node).

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Order, SimEvent, Target, UnitState, World, apply_command};

const P0: PlayerId = PlayerId(0);

fn complete_hall(world: &mut World) -> EntityId {
    let def = world.data.building_key("hall").expect("hall def");
    world
        .spawn_building(def, P0, Tile { x: 10, y: 10 })
        .expect("hall spawns")
}

fn settler_def(world: &World) -> DefId {
    world.data.unit_key("settler").expect("settler def")
}

fn spawn_settler(world: &mut World, tile: Tile) -> EntityId {
    let def = settler_def(world);
    world
        .spawn_unit(def, P0, Pos::tile_center(tile))
        .expect("settler spawns")
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("unit entity is live")
        .unit
        .clone()
        .expect("unit state exists")
}

fn issue(world: &mut World, command: &Command) -> bool {
    let mut events = Vec::new();
    apply_command(world, P0, command, &mut events)
}

#[test]
fn rally_on_a_relic_orders_a_move_and_keeps_the_relic_alive() {
    let mut world = World::new(14201);
    let hall = complete_hall(&mut world);
    let relic = world
        .spawn_relic(Tile { x: 20, y: 20 })
        .expect("relic spawns");
    let relic_pos = world.entities.get(relic).expect("relic is live").pos;
    let settler = settler_def(&world);

    assert!(issue(
        &mut world,
        &Command::SetRally {
            building: hall,
            target: Target::Entity(relic),
        },
    ));
    assert!(issue(
        &mut world,
        &Command::Train {
            building: hall,
            def: settler,
            count: 1,
        },
    ));

    let mut events = Vec::new();
    let mut died_relic = false;
    for _ in 0..440 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Died { id: relic }) {
            died_relic = true;
        }
    }
    // The final tick is the one that emits Trained; check the collected events.
    assert!(
        events.contains(&SimEvent::Trained {
            player: P0,
            def: settler,
        }),
        "settler spawned on tick 440"
    );

    assert!(
        world.entities.get(relic).is_some(),
        "relic must survive a settler rally"
    );
    assert!(!died_relic, "no Died event may be emitted for the relic");

    let trained = world
        .entities
        .iter()
        .find(|entity| entity.owner == P0 && entity.unit.is_some() && entity.resource.is_none())
        .map(|entity| entity.id)
        .expect("trained settler exists");
    let state = unit_of(&world, trained);
    assert_eq!(state.order, Order::Move { to: relic_pos });
    assert!(state.gather.is_none());
}

#[test]
fn direct_gather_on_a_relic_by_a_settler_is_rejected() {
    let mut world = World::new(14202);
    let relic = world
        .spawn_relic(Tile { x: 20, y: 20 })
        .expect("relic spawns");
    let settler = spawn_settler(&mut world, Tile { x: 18, y: 20 });
    let relic_pos = world.entities.get(relic).expect("relic is live").pos;

    assert!(!issue(
        &mut world,
        &Command::Gather {
            units: vec![settler],
            target: relic,
            queue: false,
        },
    ));

    let mut events = Vec::new();
    for _ in 0..20 {
        world.step(&[], &mut events);
    }
    assert!(world.entities.get(relic).is_some(), "relic stays alive");
    assert!(
        !events.contains(&SimEvent::Died { id: relic }),
        "no Died event for the relic"
    );
    let state = unit_of(&world, settler);
    assert_ne!(state.order, Order::Gather { target: relic });
    assert_eq!(state.order, Order::Idle);
    assert_eq!(
        world.entities.get(settler).expect("settler is live").pos,
        Pos::tile_center(Tile { x: 18, y: 20 })
    );
    assert!(state.gather.is_none());
    assert!(relic_pos != Pos::tile_center(Tile { x: 18, y: 20 }));
}
