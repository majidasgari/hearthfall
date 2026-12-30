//! Integration tests for match settings and game modes (phase 19, task 18.2).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::match_state::{
    HILL_HOLD_TICKS, HILL_RADIUS, MONUMENT_HOLD_TICKS, RELICS_HOLD_TICKS, TICKS_PER_MINUTE,
};
use hf_sim::systems::setup::{apply_mode, apply_settings};
use hf_sim::{
    Command, GameMode, GameState, Map, MatchSettings, Terrain, VictoryCondition, World,
    apply_command,
};

const DEFAULT_RESOURCES: [i64; 4] = [200_000, 200_000, 100_000, 200_000];

fn owner(index: u8) -> PlayerId {
    PlayerId(index)
}

fn players_world(seed: u64, active: usize) -> World {
    let mut world = World::new(seed);
    world.map = Map::new(32, 32, Terrain::Grass);
    for (index, player) in world.players.iter_mut().enumerate() {
        player.active = index < active;
    }
    world
}

fn spawn_building(world: &mut World, key: &str, player: PlayerId, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key(key).expect("building key");
    world
        .spawn_building(def, player, Tile { x, y })
        .expect("building spawns")
}

fn spawn_unit(world: &mut World, key: &str, player: PlayerId, x: u16, y: u16) -> EntityId {
    let def = world.data.unit_key(key).expect("unit key");
    world
        .spawn_unit(def, player, Pos::tile_center(Tile { x, y }))
        .expect("unit spawns")
}

fn count_buildings(world: &World, player: PlayerId, key: &str) -> usize {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == player
                && entity.building.is_some()
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| def.key == key)
        })
        .count()
}

fn count_units(world: &World, player: PlayerId, key: &str) -> usize {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == player
                && entity.unit.is_some()
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == key)
        })
        .count()
}

fn unit_tiles(world: &World, player: PlayerId, key: &str) -> Vec<Tile> {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == player
                && entity.unit.is_some()
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == key)
        })
        .map(|entity| entity.pos.tile())
        .collect()
}

fn land_passable(terrain: Terrain) -> bool {
    matches!(
        terrain,
        Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
    )
}

/// A standard mapgen-like start: one hall, three settlers and one outrider.
fn seed_start(world: &mut World, player: PlayerId, hall_x: u16, hall_y: u16) {
    spawn_building(world, "hall", player, hall_x, hall_y);
    let ux = hall_x + 6;
    let uy = hall_y + 7;
    for offset in 0..3u16 {
        spawn_unit(world, "settler", player, ux + offset, uy);
    }
    spawn_unit(world, "outrider", player, ux, uy + 2);
}

#[test]
fn apply_settings_sets_players_victory_and_treaty() {
    let mut world = players_world(1, 8);
    world.state = GameState::Ended {
        winner: Some(owner(0)),
        condition: VictoryCondition::Conquest,
    };
    let settings = MatchSettings {
        population: 150,
        start_era: 2,
        end_era: 3,
        victory: VictoryCondition::Hilltop,
        reveal_map: true,
        treaty_minutes: 2,
        time_limit_minutes: 5,
        score_target: 4321,
        teams: vec![7, 7, 7, 7, 4, 4, 4, 4],
        ..MatchSettings::default()
    };

    apply_settings(&mut world, &settings, &[1, 1, 2]);

    assert_eq!(world.settings, settings);
    assert_eq!(world.state, GameState::Running);
    for player in &world.players {
        assert_eq!(player.pop_limit, 150);
        assert_eq!(player.era, 2);
        assert_eq!(player.vision.len(), 32 * 32);
        assert!(player.vision.iter().all(|&value| value == 2));
    }
    let teams: Vec<u8> = world.players.iter().map(|player| player.team).collect();
    assert_eq!(teams, vec![1, 1, 2, 7, 4, 4, 4, 4]);
    let victory = &world.victory;
    assert_eq!(victory.condition, VictoryCondition::Hilltop);
    assert_eq!(victory.time_limit_ticks, 5 * TICKS_PER_MINUTE);
    assert_eq!(victory.score_target, 4321);
    assert_eq!(victory.monument_hold_ticks, MONUMENT_HOLD_TICKS);
    assert_eq!(victory.relics_hold_ticks, RELICS_HOLD_TICKS);
    assert_eq!(victory.hill_hold_ticks, HILL_HOLD_TICKS);
    assert_eq!(victory.hill_center, Tile { x: 16, y: 16 });
    assert_eq!(victory.hill_radius, HILL_RADIUS);
    assert_eq!(victory.hold, [0; 8]);
    assert_eq!(victory.hill_holder, None);
    assert_eq!(world.treaty_ticks_left, 2 * TICKS_PER_MINUTE);
}

#[test]
fn treaty_blocks_hostility_until_it_expires() {
    let mut world = players_world(2, 2);
    let settings = MatchSettings {
        treaty_minutes: 1,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    assert_eq!(world.treaty_ticks_left, TICKS_PER_MINUTE);
    assert!(!world.hostile(owner(0), owner(1)), "treaty blocks attack");

    let mut events = Vec::new();
    for _ in 0..TICKS_PER_MINUTE - 1 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.treaty_ticks_left, 1);
    assert!(!world.hostile(owner(0), owner(1)));
    world.step(&[], &mut events);
    assert_eq!(world.treaty_ticks_left, 0);
    assert!(
        world.hostile(owner(0), owner(1)),
        "hostility resumes after treaty"
    );
}

#[test]
fn end_era_refuses_era_tech_beyond_limit() {
    fn can_start(end_era: u8) -> bool {
        let mut world = players_world(7, 1);
        let settings = MatchSettings {
            start_era: 2,
            end_era,
            ..MatchSettings::default()
        };
        apply_settings(&mut world, &settings, &[]);
        world.players[0].resources = [100_000_000; 4];
        let hall = spawn_building(&mut world, "hall", owner(0), 2, 2);
        spawn_building(&mut world, "market", owner(0), 10, 2);
        spawn_building(&mut world, "forge", owner(0), 15, 2);
        let era3 = world.data.tech_key("era_3").expect("era_3");
        let before = world.players[0].resources;
        let accepted = apply_command(
            &mut world,
            owner(0),
            &Command::Research {
                building: hall,
                def: era3,
            },
            &mut Vec::new(),
        );
        if !accepted {
            assert_eq!(world.players[0].resources, before, "refusal is free");
        }
        accepted
    }
    assert!(can_start(4), "era 3 allowed when end_era is 4");
    assert!(!can_start(2), "era 3 refused when end_era is 2");
}

#[test]
fn abundance_gives_huge_resources_and_triples_nodes() {
    let mut world = players_world(10, 2);
    let tree = world.data.node_key("tree").expect("tree node");
    let node = world
        .spawn_resource(tree, Tile { x: 5, y: 5 })
        .expect("node spawns");
    let (before_remaining, before_max) = {
        let entity = world.entities.get(node).expect("node");
        let resource = entity.resource.as_ref().expect("resource state");
        (resource.remaining, resource.max)
    };
    assert!(before_max > 0);
    let settings = MatchSettings {
        mode: GameMode::Abundance,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    apply_mode(&mut world, GameMode::Abundance);

    for index in 0..2 {
        assert_eq!(world.players[index].resources, [100_000_000; 4]);
    }
    assert_eq!(world.players[2].resources, DEFAULT_RESOURCES);
    let entity = world.entities.get(node).expect("node");
    let resource = entity.resource.as_ref().expect("resource state");
    assert_eq!(resource.remaining, before_remaining * 3);
    assert_eq!(resource.max, before_max * 3);
}

#[test]
fn head_start_gives_era_two_and_economy() {
    let mut world = players_world(11, 2);
    seed_start(&mut world, owner(0), 2, 2);
    seed_start(&mut world, owner(1), 18, 2);
    let settings = MatchSettings {
        mode: GameMode::HeadStart,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    apply_mode(&mut world, GameMode::HeadStart);

    for index in 0..2 {
        let player = owner(index);
        assert_eq!(world.players[usize::from(index)].era, 2);
        assert_eq!(world.players[usize::from(index)].resources, [1_000_000; 4]);
        assert_eq!(count_buildings(&world, player, "hall"), 1);
        assert_eq!(count_buildings(&world, player, "granary"), 1);
        assert_eq!(count_buildings(&world, player, "sawpit"), 1);
        assert_eq!(count_units(&world, player, "settler"), 9);
        assert_eq!(count_units(&world, player, "outrider"), 1);
        for entity in world
            .entities
            .iter()
            .filter(|entity| entity.owner == player && entity.building.is_some())
        {
            let state = entity.building.as_ref().expect("building state");
            assert!(state.is_complete(), "start buildings are complete");
        }
    }
    assert_eq!(world.players[2].era, 1);
    assert_eq!(world.players[2].resources, DEFAULT_RESOURCES);
    assert_eq!(count_buildings(&world, owner(2), "hall"), 0);
}

#[test]
fn head_start_spawns_hall_when_missing() {
    let mut world = players_world(12, 2);
    spawn_unit(&mut world, "settler", owner(0), 8, 8);
    let settings = MatchSettings {
        mode: GameMode::HeadStart,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    apply_mode(&mut world, GameMode::HeadStart);

    for index in 0..2 {
        let player = owner(index);
        assert_eq!(count_buildings(&world, player, "hall"), 1);
        assert_eq!(count_buildings(&world, player, "granary"), 1);
        assert_eq!(count_buildings(&world, player, "sawpit"), 1);
    }
    assert_eq!(count_units(&world, owner(0), "settler"), 7);
    assert_eq!(count_units(&world, owner(1), "settler"), 6);
}

#[test]
fn nomad_removes_hall_and_settlers_and_scatters_five() {
    let mut world = players_world(13, 2);
    for y in 0..32 {
        for x in 0..8 {
            assert!(world.map.set_terrain(Tile { x, y }, Terrain::DeepWater));
        }
    }
    for (index, hall_x) in [10u16, 20].into_iter().enumerate() {
        let player = owner(index as u8);
        spawn_building(&mut world, "hall", player, hall_x, 4);
        spawn_building(&mut world, "granary", player, hall_x, 10);
        spawn_unit(&mut world, "settler", player, hall_x + 6, 14);
        spawn_unit(&mut world, "settler", player, hall_x + 7, 14);
        spawn_unit(&mut world, "settler", player, hall_x + 8, 14);
        spawn_unit(&mut world, "outrider", player, hall_x + 6, 16);
    }
    let settings = MatchSettings {
        mode: GameMode::Nomad,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    apply_mode(&mut world, GameMode::Nomad);

    let mut all_tiles = Vec::new();
    for index in 0..2 {
        let player = owner(index);
        assert_eq!(count_buildings(&world, player, "hall"), 0);
        assert_eq!(count_buildings(&world, player, "granary"), 1);
        assert_eq!(count_units(&world, player, "settler"), 5);
        assert_eq!(count_units(&world, player, "outrider"), 1);
        for tile in unit_tiles(&world, player, "settler") {
            assert!(world.map.in_bounds(tile));
            let terrain = world.map.terrain(tile).expect("in bounds");
            assert!(land_passable(terrain), "settler on land at {tile:?}");
            assert!(world.building_at(tile).is_none(), "not on a building");
            assert!(!all_tiles.contains(&tile), "no duplicate tile {tile:?}");
            all_tiles.push(tile);
        }
    }
    assert_eq!(all_tiles.len(), 10);
    assert_eq!(world.players[2].era, 1);
}

#[test]
fn crown_spawns_monarch_for_each_player_and_stores_it() {
    let mut world = players_world(14, 3);
    seed_start(&mut world, owner(0), 2, 2);
    seed_start(&mut world, owner(1), 18, 2);
    let settings = MatchSettings {
        mode: GameMode::Crown,
        ..MatchSettings::default()
    };
    apply_settings(&mut world, &settings, &[]);
    apply_mode(&mut world, GameMode::Crown);

    for index in 0..3 {
        let player = owner(index);
        let id = world.crown_unit[usize::from(index)].expect("monarch exists");
        let entity = world.entities.get(id).expect("monarch alive");
        assert_eq!(entity.owner, player);
        let def = world.data.unit(entity.def).expect("unit def");
        assert_eq!(def.key, "monarch");
        assert!(entity.unit.is_some());
        let tile = entity.pos.tile();
        assert!(world.building_at(tile).is_none(), "not inside a building");
        assert_eq!(count_units(&world, player, "monarch"), 1);
    }
    assert_eq!(count_buildings(&world, owner(0), "hall"), 1);
    assert_eq!(count_units(&world, owner(0), "settler"), 3);
    assert_eq!(world.crown_unit[3], None);
    let fallback = world.crown_unit[2].expect("no-hall monarch");
    let fallback_tile = world.entities.get(fallback).expect("alive").pos.tile();
    assert!((16..=24).contains(&fallback_tile.x));
    assert!((4..=12).contains(&fallback_tile.y));
}
