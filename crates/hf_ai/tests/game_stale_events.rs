//! Regression test for stale `SimEvent::Attacked` events reused across ticks.

use hf_ai::Game;
use hf_ai::difficulty::AiDifficulty;
use hf_ai::state::AiPhase;
use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, SimEvent, World};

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
fn stale_attacked_events_do_not_freeze_the_reaction_timer() {
    let mut world = World::new(43);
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
    let is_attack_event = |event: &SimEvent| matches!(event, SimEvent::Attacked { target, by } if *target == settler && *by == attacker);
    assert!(
        events.iter().any(is_attack_event),
        "expected an Attacked event: {events:?}"
    );
    assert_eq!(game.tick(), 1);
    assert_eq!(game.ais[0].attacked_at, Some(0));

    // Move the attacker out of reach and stop it so no fresh Attacked events
    // are produced, while the original event stays in the reused Vec.
    move_attacker_far(&mut game, attacker);

    let mut stop_sent = false;
    // Standard reaction_ticks is 60: stepping to tick 60 must not start defense.
    for _ in 0..59 {
        let cmds = next_commands(&mut stop_sent, attacker);
        game.step(&cmds, &mut events);
        assert!(
            events.iter().any(is_attack_event),
            "stale event must remain in the reused Vec: {events:?}"
        );
        assert_eq!(
            game.ais[0].attacked_at,
            Some(0),
            "stale event must not rewrite attacked_at at tick {}",
            game.tick()
        );
        assert_ne!(game.ais[0].phase, AiPhase::Defending);
    }
    assert_eq!(game.tick(), 60);

    // Tick 60 is a thinking pass for player 0, so defense should now trigger.
    for _ in 0..16 {
        let cmds = next_commands(&mut stop_sent, attacker);
        game.step(&cmds, &mut events);
        assert!(events.iter().any(is_attack_event));
        assert_eq!(game.ais[0].attacked_at, Some(0));
        if game.ais[0].phase == AiPhase::Defending {
            break;
        }
    }
    assert_eq!(
        game.ais[0].attacked_by,
        Some(attacker),
        "the recorded attacker should remain valid"
    );
    assert_eq!(
        game.ais[0].phase,
        AiPhase::Defending,
        "Standard AI should react after the 60-tick reaction delay"
    );
    let attacker_entity = game
        .world
        .entities
        .get(attacker)
        .expect("attacker should still exist");
    assert!(attacker_entity.hp > 0);
    assert!(game.world.is_visible(ME, attacker_entity.pos.tile()));
}

fn move_attacker_far(game: &mut Game, attacker: EntityId) {
    let entity = game
        .world
        .entities
        .get_mut(attacker)
        .expect("attacker should still exist");
    // Still inside the Hall's sight, so the hostile stays visible under fog.
    entity.pos = Pos::tile_center(Tile { x: 17, y: 11 });
    assert!(entity.hp > 0);
}

fn next_commands(stop_sent: &mut bool, attacker: EntityId) -> Vec<(PlayerId, Command)> {
    if *stop_sent {
        return Vec::new();
    }
    *stop_sent = true;
    vec![(
        FOE,
        Command::Stop {
            units: vec![attacker],
        },
    )]
}
