//! Game-shell regression tests for attacker tracking and resigned AIs.

use hf_ai::Game;
use hf_ai::difficulty::AiDifficulty;
use hf_ai::state::AiPhase;
use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Order, World};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def: DefId = world.data.unit_key(key).expect("unit def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("spawn unit")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def: DefId = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("spawn building")
}

#[test]
fn game_step_records_the_attacking_entity_from_the_event() {
    let mut world = World::new(41);
    spawn_building(&mut world, "hall", ME, Tile { x: 8, y: 8 });
    let settler = spawn_unit(&mut world, "settler", ME, Tile { x: 11, y: 11 });
    let attacker = spawn_unit(&mut world, "levy", FOE, Tile { x: 12, y: 11 });
    world.reveal_owner_tiles(ME, Tile { x: 11, y: 11 }, 6);
    let mut game = Game::from_world(world).with_ais(vec![(ME, AiDifficulty::Standard)]);
    let mut events = Vec::new();
    game.step(
        &[(
            FOE,
            Command::Attack {
                units: vec![attacker],
                target: settler,
                queue: false,
            },
        )],
        &mut events,
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, hf_sim::SimEvent::Attacked { target, by } if *target == settler && *by == attacker)),
        "expected an Attacked event: {events:?}"
    );
    assert_eq!(game.ais[0].attacked_by, Some(attacker));
    assert_eq!(game.ais[0].attacked_target, Some(settler));
    assert!(game.ais[0].attacked_settler_near_hall);
}

#[test]
fn resigned_ai_issues_no_commands_through_game_step() {
    let mut world = World::new(42);
    spawn_building(&mut world, "hall", ME, Tile { x: 8, y: 8 });
    let outrider = spawn_unit(&mut world, "outrider", ME, Tile { x: 12, y: 12 });
    let settler = spawn_unit(&mut world, "settler", ME, Tile { x: 13, y: 12 });
    world.reveal_owner_tiles(ME, Tile { x: 12, y: 12 }, 8);
    let mut game = Game::from_world(world).with_ais(vec![(ME, AiDifficulty::Standard)]);
    game.ais[0].phase = AiPhase::Resigned;
    let mut events = Vec::new();
    for _ in 0..40 {
        game.step(&[], &mut events);
    }
    let outrider_order = game
        .world
        .entities
        .get(outrider)
        .and_then(|e| e.unit.as_ref())
        .map(|u| u.order);
    let settler_order = game
        .world
        .entities
        .get(settler)
        .and_then(|e| e.unit.as_ref())
        .map(|u| u.order);
    assert_eq!(outrider_order, Some(Order::Idle));
    assert_eq!(settler_order, Some(Order::Idle));
    assert_eq!(game.ais[0].phase, AiPhase::Resigned);
}
