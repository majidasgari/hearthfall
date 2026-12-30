//! Regression tests for naval resignation and claimed-unit filtering.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::naval;
use hf_ai::state::{AiPhase, AiState};
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Map, Terrain, World};

const PLAYER: PlayerId = PlayerId(0);

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn spawn_unit(world: &mut World, key: &str, x: u16, y: u16) -> EntityId {
    let def = world.data.unit_key(key).expect("unit key");
    world
        .spawn_unit(def, PLAYER, Pos::tile_center(tile(x, y)))
        .expect("spawn unit")
}

fn spawn_building(world: &mut World, key: &str, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key(key).expect("building key");
    world
        .spawn_building(def, PLAYER, tile(x, y))
        .expect("building")
}

fn water_world(reveal_radius: i32) -> World {
    let mut world = World::new(11);
    world.map = Map::new(48, 48, Terrain::Shallows);
    for y in 6..=20 {
        for x in 6..=20 {
            world.map.set_terrain(tile(x, y), Terrain::Grass);
        }
    }
    spawn_building(&mut world, "hall", 10, 10);
    world.reveal_owner_tiles(PLAYER, tile(12, 14), reveal_radius);
    world
}

#[test]
fn naval_think_on_resigned_state_emits_no_commands() {
    let mut world = water_world(30);
    spawn_building(&mut world, "harbor", 21, 10);
    spawn_unit(&mut world, "fishing_skiff", 26, 10);
    spawn_unit(&mut world, "war_galley", 26, 9);
    spawn_unit(&mut world, "war_galley", 27, 9);
    let mut st = AiState::new(PLAYER, AiDifficulty::Standard);
    let mut cmds = Vec::new();
    naval::think(&world, &mut st, &mut cmds);
    assert!(!cmds.is_empty(), "baseline must command: {cmds:?}");
    st.phase = AiPhase::Resigned;
    cmds.clear();
    naval::think(&world, &mut st, &mut cmds);
    assert!(cmds.is_empty(), "resigned AI must emit nothing: {cmds:?}");
}

#[test]
fn naval_does_not_reuse_claimed_settler() {
    let mut world = water_world(30);
    let settlers: Vec<EntityId> = vec![
        spawn_unit(&mut world, "settler", 12, 17),
        spawn_unit(&mut world, "settler", 14, 17),
        spawn_unit(&mut world, "settler", 16, 17),
    ];
    let mut cmds = vec![Command::Move {
        units: settlers,
        to: Pos::tile_center(tile(12, 14)),
        queue: false,
    }];
    let mut st = AiState::new(PLAYER, AiDifficulty::Standard);
    naval::think(&world, &mut st, &mut cmds);
    assert!(
        cmds.len() == 1,
        "no Build with all settlers claimed: {cmds:?}"
    );
}
