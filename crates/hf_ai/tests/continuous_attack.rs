//! Regression test: continuous fresh `SimEvent::Attacked` events must not keep
//! resetting the defense reaction timer.

use hf_ai::Game;
use hf_ai::difficulty::AiDifficulty;
use hf_ai::state::AiPhase;
use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Order, SimEvent, World};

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

fn is_attack_event(event: &SimEvent, target: EntityId, by: EntityId) -> bool {
    matches!(event, SimEvent::Attacked { target: t, by: b } if *t == target && *b == by)
}

#[test]
fn continuous_fresh_attacks_do_not_reset_the_defense_timer() {
    let mut world = World::new(43);
    spawn_building(&mut world, "hall", ME, Tile { x: 4, y: 4 });
    let settler = spawn_unit(&mut world, "settler", ME, Tile { x: 9, y: 9 });
    let attacker = spawn_unit(&mut world, "levy", FOE, Tile { x: 10, y: 9 });
    // Defenders are further than the levy's 5-tile sight from the attacker, so
    // they stay idle until the AI actually issues the defense order.
    let defenders: Vec<EntityId> = (9..=11)
        .map(|x| spawn_unit(&mut world, "levy", ME, Tile { x, y: 16 }))
        .collect();
    world.reveal_owner_tiles(ME, Tile { x: 10, y: 9 }, 8);
    let mut game = Game::from_world(world).with_ais(vec![(ME, AiDifficulty::Standard)]);
    let mut events = Vec::new();
    let mut attack_ticks: Vec<u32> = Vec::new();

    // Tick 0: order the enemy levy to attack the settler. It stays adjacent and
    // auto-attacks every 40 ticks (2000 ms reload), producing fresh events.
    for _ in 0..60 {
        let tick = game.tick();
        events.clear();
        let cmds: Vec<(PlayerId, Command)> = if tick == 0 {
            vec![(
                FOE,
                Command::Attack {
                    units: vec![attacker],
                    target: settler,
                    queue: false,
                },
            )]
        } else {
            Vec::new()
        };
        game.step(&cmds, &mut events);
        if events
            .iter()
            .any(|event| is_attack_event(event, settler, attacker))
        {
            attack_ticks.push(tick);
        }
        assert_eq!(
            game.ais[0].attacked_at,
            Some(0),
            "fresh Attacked at tick {tick} must not reset a reaction window started at tick 0"
        );
        assert_ne!(
            game.ais[0].phase,
            AiPhase::Defending,
            "Standard AI must not start defending before tick 60 (now {})",
            game.tick()
        );
    }
    assert_eq!(game.tick(), 60);
    assert!(
        attack_ticks.iter().any(|&t| t <= 5),
        "expected an early Attacked event, got ticks {attack_ticks:?}"
    );
    assert!(
        attack_ticks.iter().any(|&t| (30..=50).contains(&t)),
        "expected a fresh Attacked event around tick 40, got ticks {attack_ticks:?}"
    );

    // Tick 60 is a Standard AI think pass; defense must start now.
    events.clear();
    game.step(&[], &mut events);
    assert_eq!(
        game.ais[0].phase,
        AiPhase::Defending,
        "Standard AI must react at start + 60 despite continuous attacks"
    );
    assert_eq!(game.ais[0].attacked_by, Some(attacker));

    let ordered: Vec<EntityId> = defenders
        .iter()
        .copied()
        .filter(|&id| {
            game.world
                .entities
                .get(id)
                .and_then(|entity| entity.unit.as_ref())
                .is_some_and(|unit| unit.order == Order::Attack { target: attacker })
        })
        .collect();
    assert!(
        !ordered.is_empty(),
        "at least one own defender must be ordered to Attack the attacker"
    );

    // The settler may be busy with an AI Build order, which TownBell does not
    // pull in, so the defense is proven by the attack order above.
}
