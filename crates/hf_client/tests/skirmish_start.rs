//! Headless verification of the skirmish start: real map, AI opponents, victory
//! settings, deterministic seeding and the `--skirmish` command-line summary.

use hf_client::app::App;
use hf_client::screens::setup::SetupState;
use hf_sim::{GameMode, Order, PlayerId, VictoryCondition, World};
use std::process::Command;

const AI: PlayerId = PlayerId(1);

fn ai_settler_orders(world: &World) -> Vec<Order> {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == AI
                && entity.unit.is_some()
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == "settler")
        })
        .filter_map(|entity| entity.unit.as_ref().map(|unit| unit.order))
        .collect()
}

fn ai_resources_and_units(world: &World) -> ([i64; 4], usize) {
    let resources = world.player(AI).expect("AI player exists").resources;
    let units = world
        .entities
        .iter()
        .filter(|entity| entity.owner == AI && entity.unit.is_some())
        .count();
    (resources, units)
}

fn run_ticks(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        let produced = app.clock.advance(50);
        assert_eq!(produced, 1, "50 ms at normal speed emits one tick");
        let mut events = Vec::new();
        for _ in 0..produced {
            app.sim_tick(&mut events);
        }
    }
}

#[test]
fn default_setup_starts_two_player_skirmish() {
    let setup = SetupState::default();
    assert_eq!(setup.opponents, 1);
    assert_eq!(setup.ai_difficulty, "easy");
    assert_eq!(setup.settings.map, "open_plains");
    assert_eq!(setup.settings.map_size, 144);
    assert_eq!(setup.settings.mode, "skirmish");
    assert!(!setup.faction.is_empty());

    let app = App::from_skirmish(&setup, 1234).expect("default setup builds a skirmish app");
    let world = app
        .session
        .as_ref()
        .expect("skirmish app has a session")
        .world();

    let active = world.players.iter().filter(|player| player.active).count();
    assert_eq!(active, 2, "default setup has the local player and one AI");
    assert_eq!(world.players[0].id, PlayerId(0));
    assert_eq!(world.players[1].id, AI);
    assert!(world.players[0].active);
    assert!(world.players[1].active);

    let halls = world
        .entities
        .iter()
        .filter(|entity| {
            entity.building.is_some()
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| def.key == "hall")
        })
        .count();
    assert_eq!(halls, 2, "each active player starts with one Hall");

    let size = setup.settings.map_size;
    assert_eq!(size, 144);
    assert_eq!(world.map.width(), size);
    assert_eq!(world.map.height(), size);
    assert_eq!(app.map.width(), size);
    assert_eq!(app.map.height(), size);

    assert_eq!(world.settings.mode, GameMode::Skirmish);
    assert_eq!(world.settings.victory, VictoryCondition::Conquest);
    assert_eq!(world.victory.condition, VictoryCondition::Conquest);

    let player0 = &world.players[0];
    let player0_faction = player0.faction.expect("local player has a faction");
    assert_eq!(
        world
            .data
            .faction(player0_faction)
            .expect("local faction is loaded")
            .key,
        setup.faction
    );

    let player1 = &world.players[1];
    let player1_faction = player1.faction.expect("AI player has a faction");
    let expected_ai = world
        .data
        .factions()
        .next()
        .expect("at least one faction is loaded")
        .def_id;
    assert_eq!(
        player1_faction, expected_ai,
        "AI slot 1 uses faction index (1 - 1) % count"
    );

    assert_eq!(app.clock.speed_permille, setup.settings.speed_permille);
}

#[test]
fn ai_acts_within_300_ticks() {
    let setup = SetupState::default();
    let mut app = App::from_skirmish(&setup, 1234).expect("skirmish app");
    let (initial_resources, initial_units, initial_orders) = {
        let world = app.session.as_ref().expect("session").world();
        let (resources, units) = ai_resources_and_units(world);
        (resources, units, ai_settler_orders(world))
    };
    assert!(
        !initial_orders.is_empty(),
        "the AI starts with at least one settler"
    );

    run_ticks(&mut app, 300);

    let world = app.session.as_ref().expect("session").world();
    assert_eq!(world.tick, 300);
    let (resources, units) = ai_resources_and_units(world);
    let orders = ai_settler_orders(world);
    let settler_busy = orders.iter().any(|order| *order != Order::Idle);
    let changed = settler_busy || resources != initial_resources || units != initial_units;
    assert!(
        changed,
        "AI did nothing in 300 ticks: orders {initial_orders:?} -> {orders:?}, \
         resources {initial_resources:?} -> {resources:?}, units {initial_units} -> {units}"
    );
}

#[test]
fn deterministic_seed_and_different_seed() {
    let build = |seed| App::from_skirmish(&SetupState::default(), seed).expect("skirmish app");

    let checksum = |app: &App| app.session.as_ref().expect("session").world().checksum();

    let first = build(1234);
    let second = build(1234);
    let other = build(5678);

    assert_eq!(
        checksum(&first),
        checksum(&second),
        "same seed yields the same initial checksum"
    );
    assert_ne!(
        checksum(&first),
        checksum(&other),
        "different seeds yield different initial checksums"
    );

    let mut first = first;
    let mut second = second;
    run_ticks(&mut first, 20);
    run_ticks(&mut second, 20);
    assert_eq!(checksum(&first), checksum(&second));
}

#[test]
fn headless_skirmish_prints_exact_line() {
    // The client binary is `hf_client`; prefer a `hearthfall` bin if one exists.
    let bin = option_env!("CARGO_BIN_EXE_hearthfall").unwrap_or(env!("CARGO_BIN_EXE_hf_client"));
    let output = Command::new(bin)
        .args([
            "--skirmish",
            "--seed",
            "42",
            "--opponents",
            "1",
            "--difficulty",
            "standard",
            "--map",
            "open_plains",
            "--size",
            "144",
            "--frames",
            "5",
            "--fixed-dt",
            "50",
        ])
        .output()
        .expect("run headless skirmish binary");
    assert!(
        output.status.success(),
        "binary failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "expected exactly one stdout line: {stdout:?}"
    );
    let prefix = "skirmish: players 2 map open_plains 144 seed 42 tick 5 checksum ";
    let rest = lines[0]
        .strip_prefix(prefix)
        .unwrap_or_else(|| panic!("unexpected summary line: {:?}", lines[0]));
    assert!(
        !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()),
        "checksum must be an unsigned decimal integer: {rest:?}"
    );
    rest.parse::<u64>()
        .unwrap_or_else(|_| panic!("checksum does not fit u64: {rest:?}"));
}
