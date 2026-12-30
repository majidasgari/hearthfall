//! Tests for AI difficulty levels and the naval module (tasks 17.5 and 17.6).

use hf_ai::difficulty::AiDifficulty;
use hf_ai::naval;
use hf_ai::state::AiState;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Map, Order, Terrain, World};

const PLAYER: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);

fn state(difficulty: AiDifficulty) -> AiState {
    AiState::new(PLAYER, difficulty)
}

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn unit_def(world: &World, key: &str) -> hf_core::DefId {
    world.data.unit_key(key).expect("unit key")
}

fn building_def(world: &World, key: &str) -> hf_core::DefId {
    world.data.building_key(key).expect("building key")
}

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, x: u16, y: u16) -> EntityId {
    let def = unit_def(world, key);
    world
        .spawn_unit(def, owner, Pos::tile_center(tile(x, y)))
        .expect("spawn unit")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, x: u16, y: u16) -> EntityId {
    let def = building_def(world, key);
    world
        .spawn_building(def, owner, tile(x, y))
        .expect("spawn building")
}

/// 48x48 shallow sea with a 15x15 grass patch at (6..=20, 6..=20).
fn water_world(reveal_radius: i32) -> World {
    let mut world = World::new(11);
    world.map = Map::new(48, 48, Terrain::Shallows);
    for y in 6..=20 {
        for x in 6..=20 {
            world.map.set_terrain(tile(x, y), Terrain::Grass);
        }
    }
    spawn_building(&mut world, "hall", PLAYER, 10, 10);
    world.reveal_owner_tiles(PLAYER, tile(12, 14), reveal_radius);
    world
}

fn add_settlers(world: &mut World) -> Vec<EntityId> {
    vec![
        spawn_unit(world, "settler", PLAYER, 12, 17),
        spawn_unit(world, "settler", PLAYER, 14, 17),
        spawn_unit(world, "settler", PLAYER, 16, 17),
    ]
}

fn attack_commands(cmds: &[Command]) -> Vec<&Command> {
    cmds.iter()
        .filter(|c| matches!(c, Command::Attack { .. } | Command::AttackMove { .. }))
        .collect()
}

#[test]
fn difficulty_values_match_the_closed_contract() {
    let expected = [
        (AiDifficulty::Novice, 80u32, 200u32, 0u8, "novice"),
        (AiDifficulty::Easy, 50, 120, 1, "easy"),
        (AiDifficulty::Standard, 30, 60, 2, "standard"),
        (AiDifficulty::Hard, 20, 30, 3, "hard"),
        (AiDifficulty::Brutal, 10, 10, 4, "brutal"),
    ];
    assert_eq!(AiDifficulty::ALL.len(), expected.len());
    for (i, &(difficulty, think, reaction, skill, key)) in expected.iter().enumerate() {
        assert_eq!(AiDifficulty::ALL[i], difficulty);
        assert_eq!(difficulty.think_interval_ticks(), think);
        assert_eq!(difficulty.reaction_ticks(), reaction);
        assert_eq!(difficulty.skill(), skill);
        assert_eq!(difficulty.key(), key);
        assert_eq!(AiDifficulty::from_key(key), Some(difficulty));
        assert_eq!(difficulty.think_interval_ticks() % 10, 0);
    }
    assert_eq!(AiDifficulty::from_key("Standard"), None);
    assert_eq!(AiDifficulty::from_key(""), None);
    assert_eq!(AiDifficulty::from_key("unknown"), None);
}

#[test]
fn difficulty_fog_and_harvest_bonus_are_exact() {
    for difficulty in [
        AiDifficulty::Novice,
        AiDifficulty::Easy,
        AiDifficulty::Standard,
        AiDifficulty::Hard,
    ] {
        assert!(difficulty.use_fog(), "{difficulty:?} uses fog");
        assert_eq!(difficulty.harvest_bonus_permille(), 1000);
    }
    assert!(!AiDifficulty::Brutal.use_fog());
    assert_eq!(AiDifficulty::Brutal.harvest_bonus_permille(), 1200);
}

#[test]
fn difficulty_methods_are_ordered_by_skill() {
    let levels = AiDifficulty::ALL;
    for pair in levels.windows(2) {
        let (lower, higher) = (pair[0], pair[1]);
        assert!(lower.think_interval_ticks() > higher.think_interval_ticks());
        assert!(lower.reaction_ticks() > higher.reaction_ticks());
        assert_eq!(lower.skill() + 1, higher.skill());
        assert!(lower < higher);
    }
    assert_eq!(levels[0].skill(), 0);
    assert_eq!(levels[4].skill(), 4);
}

#[test]
fn naval_builds_a_harbor_on_a_valid_shore_tile() {
    let mut world = water_world(30);
    let settlers = add_settlers(&mut world);
    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    assert_eq!(cmds.len(), 1, "expected one harbor Build: {cmds:?}");
    let (unit, def, site) = match &cmds[0] {
        Command::Build {
            units,
            def,
            tile,
            queue,
        } => {
            assert_eq!(units.len(), 1);
            assert!(!queue);
            (units[0], *def, *tile)
        }
        other => panic!("expected Build, got {other:?}"),
    };
    assert!(settlers.contains(&unit), "builder must be an own settler");
    assert_eq!(def, building_def(&world, "harbor"));
    assert!(world.can_place(def, site));
    for y in site.y..site.y + 3 {
        for x in site.x..site.x + 3 {
            assert!(world.map.terrain(tile(x, y)).is_some_and(Terrain::is_water));
        }
    }

    let mut events = Vec::new();
    assert!(hf_sim::apply_command(
        &mut world,
        PLAYER,
        &cmds[0],
        &mut events
    ));
    let site_exists = world.entities.iter().any(|e| {
        e.owner == PLAYER && e.def == def && e.building.as_ref().is_some_and(|b| !b.is_complete())
    });
    assert!(site_exists, "simulation should start the harbor site");
    let mut again = Vec::new();
    naval::think(&world, &mut st, &mut again);
    assert!(
        again.iter().all(|c| !matches!(c, Command::Build { .. })),
        "must not reissue Build while a site exists"
    );
}

#[test]
fn naval_trains_a_fishing_skiff_once_harbor_completes() {
    let mut world = water_world(30);
    let harbor = spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    assert_eq!(cmds.len(), 1, "expected only Train: {cmds:?}");
    match &cmds[0] {
        Command::Train {
            building,
            def,
            count,
        } => {
            assert_eq!(*building, harbor);
            assert_eq!(*def, unit_def(&world, "fishing_skiff"));
            assert_eq!(*count, 1);
        }
        other => panic!("expected Train, got {other:?}"),
    }
    assert!(!cmds.iter().any(|c| matches!(c, Command::Build { .. })));
}

#[test]
fn naval_war_galleys_scale_with_skill() {
    let mut world = water_world(30);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    world.players[PLAYER.index()].era = 2;
    spawn_unit(&mut world, "fishing_skiff", PLAYER, 26, 7);
    spawn_unit(&mut world, "fishing_skiff", PLAYER, 27, 7);
    spawn_unit(&mut world, "war_galley", PLAYER, 26, 9);
    spawn_unit(&mut world, "war_galley", PLAYER, 27, 9);
    let galley = unit_def(&world, "war_galley");

    let trains_galley = |difficulty: AiDifficulty| -> bool {
        let mut st = state(difficulty);
        let mut cmds = Vec::new();
        naval::think(&world, &mut st, &mut cmds);
        cmds.iter().any(|c| {
            matches!(
                c,
                Command::Train { def, .. } if *def == galley
            )
        })
    };
    assert!(!trains_galley(AiDifficulty::Novice));
    assert!(!trains_galley(AiDifficulty::Easy));
    assert!(
        !trains_galley(AiDifficulty::Standard),
        "standard target is 2"
    );
    assert!(trains_galley(AiDifficulty::Hard));
    assert!(trains_galley(AiDifficulty::Brutal));
}

#[test]
fn naval_squadron_attack_moves_on_visible_enemy_ship() {
    let mut world = water_world(30);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    let a = spawn_unit(&mut world, "war_galley", PLAYER, 26, 9);
    let b = spawn_unit(&mut world, "war_galley", PLAYER, 27, 9);
    let enemy = spawn_unit(&mut world, "war_galley", ENEMY, 34, 10);
    let enemy_pos = world.entities.get(enemy).expect("enemy").pos;
    assert!(world.is_visible(PLAYER, enemy_pos.tile()));

    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    let attacks = attack_commands(&cmds);
    assert_eq!(attacks.len(), 1, "expected one engagement: {cmds:?}");
    match attacks[0] {
        Command::AttackMove { units, to, .. } => {
            assert_eq!(*to, enemy_pos);
            assert!(units.contains(&a) && units.contains(&b));
        }
        other => panic!("expected AttackMove at range, got {other:?}"),
    }
}

#[test]
fn naval_squadron_attacks_enemy_ship_near_own_harbor() {
    let mut world = water_world(30);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    let a = spawn_unit(&mut world, "war_galley", PLAYER, 26, 9);
    let b = spawn_unit(&mut world, "war_galley", PLAYER, 27, 9);
    let enemy = spawn_unit(&mut world, "war_galley", ENEMY, 29, 10);

    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    let attacks = attack_commands(&cmds);
    assert_eq!(attacks.len(), 1, "expected one engagement: {cmds:?}");
    match attacks[0] {
        Command::Attack { units, target, .. } => {
            assert_eq!(*target, enemy);
            assert!(units.contains(&a) && units.contains(&b));
        }
        other => panic!("expected direct Attack when close, got {other:?}"),
    }
}

#[test]
fn naval_respects_fog_except_on_brutal() {
    let mut world = water_world(15);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    spawn_unit(&mut world, "war_galley", PLAYER, 26, 9);
    spawn_unit(&mut world, "war_galley", PLAYER, 27, 9);
    let enemy = spawn_unit(&mut world, "war_galley", ENEMY, 34, 10);
    let enemy_pos = world.entities.get(enemy).expect("enemy").pos;
    assert!(!world.is_visible(PLAYER, enemy_pos.tile()));

    let mut standard = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut standard, &mut cmds);
    assert!(
        attack_commands(&cmds).is_empty(),
        "fog hides the enemy: {cmds:?}"
    );

    let mut brutal = state(AiDifficulty::Brutal);
    cmds.clear();
    naval::think(&world, &mut brutal, &mut cmds);
    let attacks = attack_commands(&cmds);
    assert_eq!(attacks.len(), 1, "Brutal ignores fog: {cmds:?}");
    assert!(matches!(
        attacks[0],
        Command::AttackMove { to, .. } if *to == enemy_pos
    ));
}

#[test]
fn naval_skiffs_gather_visible_deep_fish() {
    let mut world = water_world(24);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    let skiff = spawn_unit(&mut world, "fishing_skiff", PLAYER, 26, 10);
    let fish_def = world.data.node_key("deep_fish").expect("deep fish");
    let fish = world
        .spawn_resource(fish_def, tile(31, 10))
        .expect("spawn deep fish");
    assert!(world.is_visible(PLAYER, tile(31, 10)));

    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    let gathers: Vec<_> = cmds
        .iter()
        .filter(|c| matches!(c, Command::Gather { .. }))
        .collect();
    assert_eq!(gathers.len(), 1, "expected one Gather: {cmds:?}");
    match gathers[0] {
        Command::Gather { units, target, .. } => {
            assert_eq!(*units, vec![skiff]);
            assert_eq!(*target, fish);
        }
        other => panic!("unexpected {other:?}"),
    }
    let skiff_unit = world.entities.get(skiff).expect("skiff");
    assert_eq!(skiff_unit.unit.as_ref().expect("unit").order, Order::Idle);
}

#[test]
fn naval_skiffs_respect_fog_for_deep_fish() {
    let mut world = water_world(15);
    spawn_building(&mut world, "harbor", PLAYER, 21, 10);
    spawn_unit(&mut world, "fishing_skiff", PLAYER, 26, 10);
    let fish_def = world.data.node_key("deep_fish").expect("deep fish");
    world.spawn_resource(fish_def, tile(31, 10)).expect("fish");
    assert!(!world.is_visible(PLAYER, tile(31, 10)));

    let has_gather = |difficulty: AiDifficulty| -> bool {
        let mut st = state(difficulty);
        let mut cmds = Vec::new();
        naval::think(&world, &mut st, &mut cmds);
        cmds.iter().any(|c| matches!(c, Command::Gather { .. }))
    };
    assert!(!has_gather(AiDifficulty::Standard));
    assert!(!has_gather(AiDifficulty::Hard));
    assert!(has_gather(AiDifficulty::Brutal));
}

#[test]
fn naval_does_nothing_without_water_or_hall() {
    let mut dry = World::new(5);
    spawn_building(&mut dry, "hall", PLAYER, 10, 10);
    add_settlers(&mut dry);
    dry.reveal_owner_tiles(PLAYER, tile(12, 12), 30);
    let mut st = state(AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&dry, &mut st, &mut cmds);
    assert!(
        cmds.is_empty(),
        "no water means no naval commands: {cmds:?}"
    );

    let mut no_hall = World::new(5);
    no_hall.map = Map::new(48, 48, Terrain::Shallows);
    for (x, y) in [(26u16, 10u16), (28, 10), (30, 10)] {
        spawn_unit(&mut no_hall, "settler", PLAYER, x, y);
    }
    no_hall.reveal_owner_tiles(PLAYER, tile(12, 12), 30);
    cmds.clear();
    naval::think(&no_hall, &mut st, &mut cmds);
    assert!(cmds.is_empty(), "no hall means no naval commands: {cmds:?}");
}
