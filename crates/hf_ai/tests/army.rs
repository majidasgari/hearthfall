//! Scouting, army training, counters, attack, defense and resign tests for hf_ai.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::military;
use hf_ai::scout;
use hf_ai::state::{AiPhase, AiState};
use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Order, World};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("spawn unit")
}
fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("spawn building")
}
fn spawn_many(world: &mut World, key: &str, owner: PlayerId, n: u16, tile: Tile) -> Vec<EntityId> {
    let mut out = Vec::new();
    for i in 0..n {
        out.push(spawn_unit(
            world,
            key,
            owner,
            Tile {
                x: tile.x + i,
                y: tile.y,
            },
        ));
    }
    out
}
fn hall_world(seed: u64) -> World {
    let mut world = World::new(seed);
    spawn_building(&mut world, "hall", ME, Tile { x: 4, y: 4 });
    world
}
fn think_military(world: &World, state: &mut AiState) -> Vec<Command> {
    let mut cmds = Vec::new();
    military::think(world, state, &mut cmds);
    cmds
}
fn think_scout(world: &World, state: &mut AiState) -> Vec<Command> {
    let mut cmds = Vec::new();
    scout::think(world, state, &mut cmds);
    cmds
}
fn train_keys<'a>(world: &'a World, cmds: &[Command]) -> Vec<&'a str> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Train { def, .. } => Some(*def),
            _ => None,
        })
        .map(|def| world.data.unit(def).expect("unit").key.as_str())
        .collect()
}
fn build_cmd(cmds: &[Command]) -> Option<(DefId, Tile)> {
    cmds.iter().find_map(|c| match c {
        Command::Build { def, tile, .. } => Some((*def, *tile)),
        _ => None,
    })
}
fn attack_or_bell(cmds: &[Command]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, Command::Attack { .. } | Command::TownBell { .. }))
}

#[test]
fn scout_moves_outrider_and_records_only_visible_enemies_under_fog() {
    let mut world = World::new(11);
    let outrider = spawn_unit(&mut world, "outrider", ME, Tile { x: 10, y: 10 });
    spawn_building(&mut world, "hall", FOE, Tile { x: 48, y: 48 });
    spawn_unit(&mut world, "levy", FOE, Tile { x: 48, y: 52 });
    spawn_unit(&mut world, "levy", FOE, Tile { x: 49, y: 52 });
    world.reveal_owner_tiles(ME, Tile { x: 10, y: 10 }, 8);
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_scout(&world, &mut state);
    assert_eq!(cmds.len(), 1, "idle outrider must receive one Move");
    match &cmds[0] {
        Command::Move { units, .. } => assert_eq!(units, &vec![outrider]),
        other => panic!("expected Move, got {other:?}"),
    }
    assert!(state.enemy_seen.is_empty(), "hidden enemies use fog");
    world.reveal_owner_tiles(ME, Tile { x: 48, y: 50 }, 3);
    think_scout(&world, &mut state);
    let hall = world.data.building_key("hall").expect("hall");
    let levy = world.data.unit_key("levy").expect("levy");
    assert_eq!(state.enemy_seen, vec![(levy, 2), (hall, 1)]);
    let mut sorted = state.enemy_seen.clone();
    sorted.sort_by_key(|(def, _)| *def);
    assert_eq!(sorted, state.enemy_seen);
    let mut brutal = AiState::new(ME, AiDifficulty::Brutal);
    world.players[0].vision.clear();
    think_scout(&world, &mut brutal);
    assert_eq!(brutal.enemy_seen, vec![(levy, 2), (hall, 1)]);
    state.phase = AiPhase::Resigned;
    assert!(think_scout(&world, &mut state).is_empty());
}

#[test]
fn military_trains_from_each_production_building() {
    let mut world = hall_world(12);
    spawn_building(&mut world, "barracks", ME, Tile { x: 10, y: 4 });
    spawn_building(&mut world, "archery_yard", ME, Tile { x: 10, y: 8 });
    spawn_building(&mut world, "stables", ME, Tile { x: 10, y: 12 });
    world.players[0].era = 3;
    world.players[0].resources = [2_000_000; 4];
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    let keys = train_keys(&world, &cmds);
    assert_eq!(keys.len(), 3, "one unit per production building: {cmds:?}");
    assert!(keys.contains(&"levy"), "{keys:?}");
    assert!(keys.contains(&"bowman"), "{keys:?}");
    assert!(keys.contains(&"dune_rider"), "{keys:?}");
    assert!(
        cmds.iter()
            .all(|c| matches!(c, Command::Train { count: 1, .. }))
    );
    let mut world = hall_world(26);
    let works = spawn_building(&mut world, "engine_works", ME, Tile { x: 12, y: 4 });
    world.players[0].era = 3;
    world.players[0].resources = [2_000_000; 4];
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    assert!(train_keys(&world, &cmds).contains(&"ram"));
    assert!(matches!(
        &cmds[..],
        [Command::Train { building, .. }] if *building == works
    ));
}

#[test]
fn attack_move_at_standard_threshold_targets_seen_enemy_building() {
    let mut world = hall_world(13);
    let enemy_hall = spawn_building(&mut world, "hall", FOE, Tile { x: 50, y: 4 });
    world.reveal_owner_tiles(ME, Tile { x: 52, y: 6 }, 4);
    let mut units = spawn_many(&mut world, "levy", ME, 7, Tile { x: 12, y: 10 });
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    assert!(!cmds.iter().any(|c| matches!(c, Command::AttackMove { .. })));
    units.push(spawn_unit(&mut world, "levy", ME, Tile { x: 20, y: 10 }));
    let cmds = think_military(&world, &mut state);
    let to = world.entities.get(enemy_hall).expect("enemy hall").pos;
    let attack = cmds.iter().find_map(|c| match c {
        Command::AttackMove { units, to, queue } => Some((units.clone(), *to, *queue)),
        _ => None,
    });
    let (sent, target, queue) = attack.expect("AttackMove at threshold");
    assert_eq!(sent, units);
    assert!(target != to && target.dist(to) <= 3_500);
    assert!(!queue);
    assert_eq!(state.phase, AiPhase::Attacking);
}

#[test]
fn attack_move_falls_back_to_map_centre_without_seen_enemy() {
    let mut world = hall_world(14);
    spawn_building(&mut world, "hall", FOE, Tile { x: 50, y: 4 });
    spawn_many(&mut world, "levy", ME, 8, Tile { x: 12, y: 10 });
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    let centre = Pos::tile_center(Tile {
        x: world.map.width() / 2,
        y: world.map.height() / 2,
    });
    let attack = cmds.iter().find_map(|c| match c {
        Command::AttackMove { to, .. } => Some(*to),
        _ => None,
    });
    assert_eq!(attack, Some(centre));
    assert_eq!(state.phase, AiPhase::Attacking);
}

#[test]
fn counters_pick_cavalry_against_archers_and_spears_against_cavalry() {
    let mut world = hall_world(15);
    spawn_building(&mut world, "stables", ME, Tile { x: 10, y: 4 });
    spawn_building(&mut world, "archery_yard", ME, Tile { x: 10, y: 8 });
    world.players[0].era = 3;
    world.players[0].resources = [2_000_000; 4];
    spawn_many(&mut world, "bowman", FOE, 4, Tile { x: 40, y: 40 });
    world.reveal_owner_tiles(ME, Tile { x: 42, y: 40 }, 5);
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    let keys = train_keys(&world, &cmds);
    let cav = keys
        .iter()
        .any(|k| matches!(*k, "dune_rider" | "knight" | "outrider"));
    assert!(cav, "archers should draw cavalry: {keys:?}");
    assert!(keys.contains(&"javelineer"), "{keys:?}");
    let mut world = hall_world(16);
    spawn_building(&mut world, "barracks", ME, Tile { x: 10, y: 4 });
    world.players[0].era = 3;
    world.players[0].resources = [2_000_000; 4];
    spawn_many(&mut world, "knight", FOE, 4, Tile { x: 40, y: 40 });
    world.reveal_owner_tiles(ME, Tile { x: 42, y: 40 }, 5);
    let mut standard = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut standard);
    assert_eq!(train_keys(&world, &cmds), vec!["spear_levy"]);
    let mut easy = AiState::new(ME, AiDifficulty::Easy);
    let cmds = think_military(&world, &mut easy);
    assert_eq!(train_keys(&world, &cmds), vec!["levy"]);
}

#[test]
fn defense_waits_for_reaction_delay_then_attacks_and_rings_the_bell() {
    let mut world = World::new(17);
    let hall = spawn_building(&mut world, "hall", ME, Tile { x: 4, y: 4 });
    let defenders = spawn_many(&mut world, "levy", ME, 3, Tile { x: 8, y: 6 });
    spawn_unit(&mut world, "settler", ME, Tile { x: 6, y: 8 });
    let attacker = spawn_unit(&mut world, "levy", FOE, Tile { x: 14, y: 6 });
    world.reveal_owner_tiles(ME, Tile { x: 14, y: 6 }, 4);
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    state.attacked_at = Some(0);
    world.tick = 59;
    let cmds = think_military(&world, &mut state);
    assert!(!attack_or_bell(&cmds));
    world.tick = 60;
    let cmds = think_military(&world, &mut state);
    let attack = cmds.iter().find_map(|c| match c {
        Command::Attack { units, target, .. } => Some((units.clone(), *target)),
        _ => None,
    });
    assert_eq!(attack, Some((defenders, attacker)));
    let bell = Command::TownBell { hall, ring: true };
    assert!(cmds.contains(&bell));
    assert_eq!(state.phase, AiPhase::Defending);
    let mut idle = AiState::new(ME, AiDifficulty::Standard);
    idle.attacked_at = Some(0);
    world.tick = 60 + 60 + 201;
    let cmds = think_military(&world, &mut idle);
    assert!(!attack_or_bell(&cmds));
    assert_ne!(idle.phase, AiPhase::Defending);
    spawn_unit(&mut world, "levy", FOE, Tile { x: 12, y: 6 });
    world.reveal_owner_tiles(ME, Tile { x: 12, y: 6 }, 6);
    state.attacked_by = Some(attacker);
    state.attacked_target = Some(hall);
    world.tick = 60;
    let cmds = think_military(&world, &mut state);
    let target = cmds.iter().find_map(|c| match c {
        Command::Attack { target, .. } => Some(*target),
        _ => None,
    });
    assert_eq!(target, Some(attacker));
    assert!(!cmds.iter().any(|c| matches!(c, Command::TownBell { .. })));
    state.attacked_settler_near_hall = true;
    let cmds = think_military(&world, &mut state);
    assert!(cmds.contains(&Command::TownBell { hall, ring: true }));
}

#[test]
fn wave_retreats_when_cut_below_half_and_phase_returns_to_growing() {
    let mut world = World::new(18);
    let hall = spawn_building(&mut world, "hall", ME, Tile { x: 4, y: 4 });
    spawn_many(&mut world, "levy", ME, 3, Tile { x: 30, y: 30 });
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    state.phase = AiPhase::Attacking;
    let cmds = think_military(&world, &mut state);
    let hall_pos = world.entities.get(hall).expect("hall").pos;
    let retreat = cmds.iter().find_map(|c| match c {
        Command::Move { to, units, .. } if units.len() == 3 => Some(*to),
        _ => None,
    });
    assert_eq!(retreat, Some(hall_pos));
    assert_eq!(state.phase, AiPhase::Growing);
}

#[test]
fn resign_waits_60_seconds_and_clears_when_condition_clears() {
    let mut world = World::new(19);
    spawn_unit(&mut world, "levy", ME, Tile { x: 10, y: 10 });
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    assert!(!cmds.contains(&Command::Resign));
    assert_eq!(state.resign_since, Some(0));
    world.tick = 1199;
    let cmds = think_military(&world, &mut state);
    assert!(!cmds.contains(&Command::Resign));
    world.tick = 1200;
    let cmds = think_military(&world, &mut state);
    assert!(cmds.contains(&Command::Resign));
    assert_eq!(state.phase, AiPhase::Resigned);
    world.tick = 1210;
    assert!(think_military(&world, &mut state).is_empty());
    let mut world = World::new(20);
    spawn_unit(&mut world, "settler", ME, Tile { x: 10, y: 10 });
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    think_military(&world, &mut state);
    assert_eq!(state.resign_since, Some(0));
    spawn_building(&mut world, "barracks", ME, Tile { x: 10, y: 4 });
    world.tick = 10;
    think_military(&world, &mut state);
    assert_eq!(state.resign_since, None);
    let mut world = hall_world(24);
    spawn_many(&mut world, "levy", ME, 3, Tile { x: 10, y: 10 });
    world.players[0].resources[0] = 40_000;
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    world.tick = 1300;
    let cmds = think_military(&world, &mut state);
    assert!(!cmds.contains(&Command::Resign));
    assert_ne!(state.phase, AiPhase::Resigned);
    assert_eq!(state.resign_since, None);
}

#[test]
fn builds_watchtower_keep_and_great_monument_near_hall() {
    let mut world = hall_world(21);
    spawn_unit(&mut world, "settler", ME, Tile { x: 40, y: 40 });
    world.players[0].era = 2;
    world.players[0].resources = [2_000_000; 4];
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    let (tower_def, tower_tile) = build_cmd(&cmds).expect("watchtower build");
    assert_eq!(
        world.data.building(tower_def).expect("def").key,
        "watchtower"
    );
    assert!(world.can_place(tower_def, tower_tile));
    spawn_building(&mut world, "watchtower", ME, tower_tile);
    world.players[0].era = 3;
    let cmds = think_military(&world, &mut state);
    let key = build_cmd(&cmds)
        .map(|(def, _)| def)
        .and_then(|def| world.data.building(def))
        .map(|d| d.key.as_str());
    assert_eq!(key, Some("keep"));
    let mut world = hall_world(22);
    let first = spawn_unit(&mut world, "settler", ME, Tile { x: 40, y: 40 });
    let second = spawn_unit(&mut world, "settler", ME, Tile { x: 41, y: 40 });
    world.players[0].era = 4;
    world.players[0].resources = [2_000_000; 4];
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let mut cmds = vec![Command::Move {
        units: vec![first],
        to: Pos::new(0, 0),
        queue: false,
    }];
    military::think(&world, &mut state, &mut cmds);
    let built = cmds.iter().find_map(|c| match c {
        Command::Build { units, .. } => Some(units.clone()),
        _ => None,
    });
    assert_eq!(built, Some(vec![second]));
    let (def, tile) = build_cmd(&cmds).expect("monument build");
    assert_eq!(world.data.building(def).expect("def").key, "great_monument");
    assert!(world.can_place(def, tile));
}

#[test]
fn chaplain_claims_only_visible_relic_when_abbey_exists() {
    let mut world = hall_world(23);
    spawn_building(&mut world, "abbey", ME, Tile { x: 10, y: 4 });
    let chaplain = spawn_unit(&mut world, "chaplain", ME, Tile { x: 8, y: 8 });
    let relic = world.spawn_relic(Tile { x: 40, y: 40 }).expect("relic");
    world.players[0].era = 3;
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    assert!(!cmds.iter().any(|c| matches!(c, Command::Gather { .. })));
    world.reveal_owner_tiles(ME, Tile { x: 40, y: 40 }, 2);
    let cmds = think_military(&world, &mut state);
    let expected = Command::Gather {
        units: vec![chaplain],
        target: relic,
        queue: false,
    };
    assert!(cmds.contains(&expected), "{cmds:?}");
    let mut copy = world.clone();
    copy.step(&[(ME, expected)], &mut Vec::new());
    let entity = copy.entities.get(chaplain).expect("chaplain");
    let unit = entity.unit.as_ref().expect("unit");
    assert_eq!(unit.order, Order::Gather { target: relic });
}

#[test]
fn hunt_tuskers_does_not_double_order_with_handle_attack() {
    let mut world = hall_world(27);
    let army = spawn_many(&mut world, "levy", ME, 8, Tile { x: 10, y: 10 });
    let node = world.data.node_key("tusker").expect("tusker");
    let beast = world
        .spawn_resource(node, Tile { x: 14, y: 13 })
        .expect("tusker");
    world.reveal_owner_tiles(ME, Tile { x: 14, y: 13 }, 4);
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    let cmds = think_military(&world, &mut state);
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert!(matches!(
        &cmds[0],
        Command::Attack { units, target, queue: false } if units == &army && *target == beast
    ));
}
