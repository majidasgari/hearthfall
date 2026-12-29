//! Integration test for movement orders issued while a siege unit is deploying
//! (phase 13 review finding 2).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::systems::siege;
use hf_sim::{Command, SimEvent, UnitState, World, apply_command};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("entity is live")
        .unit
        .as_ref()
        .expect("unit state")
}

fn pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is live").pos
}

fn fired(events: &[SimEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
}

#[test]
fn move_during_deploy_does_not_deadlock_the_countdown() {
    let mut world = World::new(12);
    let sling = spawn_unit(&mut world, "great_sling", P0, Pos::new(8500, 8500));
    // Hall (4x4, origin 16,8) centre is (18000, 10000): 9734 units from the
    // sling, inside range 16 and outside min range 4.
    let hall = spawn_building(&mut world, "hall", P1, Tile { x: 16, y: 8 });
    let mut events = Vec::new();

    apply_command(
        &mut world,
        P0,
        &Command::Deploy {
            units: vec![sling],
            deployed: true,
        },
        &mut events,
    );
    let start_pos = pos(&world, sling);
    for _ in 0..10 {
        world.step(&[], &mut events);
    }
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 110);
    assert_eq!(pos(&world, sling), start_pos);

    // A Move issued mid-deploy must not leave the unit stuck: the next tick
    // cancels the movement and still advances the deployment countdown.
    apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![sling],
            to: Pos::new(3000, 3000),
            queue: false,
        },
        &mut events,
    );
    assert!(
        unit(&world, sling).moving,
        "Move sets moving while deploying"
    );

    world.step(&[], &mut events);
    let state = unit(&world, sling);
    assert_eq!(state.deploy_ticks, 109, "countdown continued after Move");
    assert!(!state.moving, "movement was cancelled while deploying");
    assert_eq!(pos(&world, sling), start_pos);

    // Keep stepping until deployment finishes; the sling must never move.
    let mut ticks = 0u32;
    while unit(&world, sling).deploy_ticks > 0 {
        world.step(&[], &mut events);
        ticks += 1;
        assert!(
            ticks <= siege::DEPLOY_TICKS + 1,
            "deploy countdown stalled at {}",
            unit(&world, sling).deploy_ticks
        );
        assert_eq!(
            pos(&world, sling),
            start_pos,
            "sling moved while deploying at tick {ticks}"
        );
    }
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 0);

    // Once deployment is ready, an Attack order fires normally.
    apply_command(
        &mut world,
        P0,
        &Command::Attack {
            units: vec![sling],
            target: hall,
            queue: false,
        },
        &mut events,
    );
    let mut fired_at = None;
    for tick in 0..(siege::DEPLOY_TICKS + 5) {
        events.clear();
        world.step(&[], &mut events);
        if fired(&events) {
            assert_eq!(
                unit(&world, sling).deploy_ticks,
                0,
                "fired while still deploying"
            );
            fired_at = Some(tick);
            break;
        }
    }
    assert!(
        fired_at.is_some(),
        "great sling never fired after deploying"
    );
    assert!(
        !world.projectiles.is_empty(),
        "the fired stone is in flight"
    );
}
