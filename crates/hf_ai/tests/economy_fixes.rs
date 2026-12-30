//! Regression tests for drop-off scoring, fog-aware tuskers and plan-gated fields.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::economy;
use hf_ai::state::AiState;
use hf_sim::{Command, EntityId, PlayerId, Pos, Tile, World};

const HOME: Tile = Tile { x: 20, y: 20 };

fn setup(settlers: usize) -> World {
    let mut world = World::new(7);
    let hall = world.data.building_key("hall").unwrap();
    let settler = world.data.unit_key("settler").unwrap();
    world.spawn_building(hall, PlayerId(0), HOME).unwrap();
    for i in 0..settlers {
        let tile = Tile {
            x: 25 + (i % 4) as u16,
            y: 24 + (i / 4) as u16,
        };
        world
            .spawn_unit(settler, PlayerId(0), Pos::tile_center(tile))
            .unwrap();
    }
    world
}

fn add_building(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).unwrap();
    world.spawn_building(def, PlayerId(0), tile).unwrap()
}

fn add_node(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).unwrap();
    world.spawn_resource(def, tile).unwrap()
}

fn gather_targets(cmds: &[Command]) -> Vec<EntityId> {
    let mut out = Vec::new();
    for cmd in cmds {
        if let Command::Gather { target, .. } = cmd {
            out.push(*target);
        }
    }
    out
}

fn count_builds(cmds: &[Command], key: &str, world: &World) -> usize {
    let def = world.data.building_key(key).unwrap();
    cmds.iter()
        .filter(|cmd| matches!(cmd, Command::Build { def: d, .. } if *d == def))
        .count()
}

fn reveal_except(world: &mut World, hidden: &[Tile]) {
    let w = usize::from(world.map.width());
    let h = usize::from(world.map.height());
    world.players[0].vision = vec![2; w * h];
    for t in hidden {
        world.players[0].vision[usize::from(t.y) * w + usize::from(t.x)] = 0;
    }
}

#[test]
fn gathers_node_with_best_dropoff_round_trip() {
    let mut world = World::new(7);
    let hall = world.data.building_key("hall").unwrap();
    let settler = world.data.unit_key("settler").unwrap();
    world.spawn_building(hall, PlayerId(0), HOME).unwrap();
    let tile = Tile { x: 30, y: 24 };
    world
        .spawn_unit(settler, PlayerId(0), Pos::tile_center(tile))
        .unwrap();
    let near_settler = add_node(&mut world, "berry_bush", Tile { x: 29, y: 24 });
    let near_hall = add_node(&mut world, "berry_bush", Tile { x: 27, y: 24 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 32);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    let targets = gather_targets(&cmds);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0], near_hall);
    assert_ne!(targets[0], near_settler);
}

#[test]
fn hidden_tusker_does_not_scare_standard_but_brutal_avoids_it() {
    let mut world = setup(1);
    let near = add_node(&mut world, "berry_bush", Tile { x: 24, y: 23 });
    let far = add_node(&mut world, "berry_bush", Tile { x: 32, y: 24 });
    let tusker_tile = Tile { x: 22, y: 24 };
    add_node(&mut world, "tusker", tusker_tile);
    reveal_except(&mut world, &[tusker_tile]);
    let mut standard = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut standard, &mut cmds);
    assert_eq!(gather_targets(&cmds), vec![near]);
    let mut brutal = AiState::new(PlayerId(0), AiDifficulty::Brutal);
    let mut cmds = Vec::new();
    economy::think(&world, &mut brutal, &mut cmds);
    assert_eq!(gather_targets(&cmds), vec![far]);
    assert_ne!(near, far);
}

#[test]
fn cottage_ignores_current_plan_step_reserve() {
    let mut world = setup(3);
    world.players[0].resources = [0, 180_000, 0, 0];
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let market = state
        .plan
        .steps
        .iter()
        .position(|s| s.key == "market")
        .expect("standard plan has market");
    state.plan.cursor = market as u32;
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    assert_eq!(
        count_builds(&cmds, "cottage", &world),
        1,
        "housing must not reserve the plan step's timber: {cmds:?}"
    );
}

#[test]
fn fields_only_build_when_plan_lists_a_field_step() {
    let mut world = setup(2);
    add_building(&mut world, "granary", Tile { x: 15, y: 20 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut standard = AiState::new(PlayerId(0), AiDifficulty::Standard);
    assert!(!standard.plan.steps.iter().any(|s| s.key == "field"));
    let mut cmds = Vec::new();
    economy::think(&world, &mut standard, &mut cmds);
    assert_eq!(count_builds(&cmds, "field", &world), 0);
    let mut novice = AiState::new(PlayerId(0), AiDifficulty::Novice);
    assert!(novice.plan.steps.iter().any(|s| s.key == "field"));
    let mut cmds = Vec::new();
    economy::think(&world, &mut novice, &mut cmds);
    assert_eq!(count_builds(&cmds, "field", &world), 1);
}
