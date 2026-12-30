//! Integration tests for the economy balancer and build orders.

use hf_ai::build_order::{BuildPlan, StepAction};
use hf_ai::difficulty::AiDifficulty;
use hf_ai::economy;
use hf_ai::state::{AiPhase, AiState};
use hf_sim::{Command, EntityId, PlayerId, Pos, Tile, World, apply_command};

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

fn has_field_at(plan: &BuildPlan, at: u16) -> bool {
    plan.steps
        .iter()
        .any(|s| s.action == StepAction::Build && s.key == "field" && s.at == at)
}

#[test]
fn embedded_plans_parse_and_select_by_difficulty() {
    let text = include_str!("../../../assets/data/build_orders.toml");
    assert_eq!(
        BuildPlan::parse_toml(text)
            .expect("embedded plans parse")
            .len(),
        5
    );
    let standard = BuildPlan::for_difficulty(AiDifficulty::Standard);
    assert_eq!(standard.id, "standard_fast_iii");
    assert_eq!(standard.settler_target, 20);
    let steps: Vec<_> = standard
        .steps
        .iter()
        .map(|s| (s.action, s.key.as_str(), s.at))
        .collect();
    assert_eq!(
        steps,
        vec![
            (StepAction::Build, "cottage", 2),
            (StepAction::Build, "granary", 3),
            (StepAction::Build, "sawpit", 4),
            (StepAction::Build, "barracks", 5),
            (StepAction::Research, "era_2", 12),
            (StepAction::Build, "archery_yard", 8),
            (StepAction::Build, "stables", 10),
            (StepAction::Build, "forge", 14),
            (StepAction::Build, "market", 16),
            (StepAction::Research, "era_3", 20),
        ]
    );
    assert!(!standard.steps.iter().any(|s| s.key == "field"));
    let easy = BuildPlan::for_difficulty(AiDifficulty::Easy);
    assert_eq!((easy.id.as_str(), easy.settler_target), ("easy_expand", 10));
    assert!(has_field_at(&easy, 4));
    let novice = BuildPlan::for_difficulty(AiDifficulty::Novice);
    assert_eq!(
        (novice.id.as_str(), novice.settler_target),
        ("novice_turtle", 10)
    );
    assert!(has_field_at(&novice, 4));
    let hard = BuildPlan::for_difficulty(AiDifficulty::Hard);
    assert_eq!(
        (hard.id.as_str(), hard.settler_target),
        ("hard_pressure", 14)
    );
    assert!(has_field_at(&hard, 6));
    let brutal = BuildPlan::for_difficulty(AiDifficulty::Brutal);
    assert_eq!(
        (brutal.id.as_str(), brutal.settler_target),
        ("brutal_rush", 16)
    );
    assert!(has_field_at(&brutal, 6));
    let bad = "[[plan]]\nid = \"\"\ndifficulty = \"any\"\nsettler_target = 5\n";
    assert!(BuildPlan::parse_toml(bad).is_err());
    assert!(BuildPlan::parse_toml("this is not toml").is_err());
}

#[test]
fn contract_snippet_without_settler_target_uses_default() {
    let snippet = r#"[[plan]]
id = "standard_fast_iii"
difficulty = "standard"
steps = [
  { build = "cottage", at = 2 },
  { build = "granary", at = 3 },
  { build = "sawpit", at = 4 },
  { build = "barracks", at = 5 },
  { build = "archery_yard", at = 8 },
  { build = "stables", at = 10 },
  { research = "era_2", at = 12 },
  { build = "forge", at = 14 },
  { build = "market", at = 16 },
  { research = "era_3", at = 20 },
]"#;
    let parsed = BuildPlan::parse_toml(snippet).expect("contract snippet parses");
    assert_eq!(parsed.len(), 1);
    assert_eq!(
        (parsed[0].0.as_str(), parsed[0].1.as_str()),
        ("standard_fast_iii", "standard")
    );
    assert_eq!(parsed[0].2, 20);
    assert_eq!(parsed[0].3.len(), 10);
}

#[test]
fn state_new_sets_defaults_and_plan() {
    let state = AiState::new(PlayerId(1), AiDifficulty::Hard);
    assert_eq!(state.player, PlayerId(1));
    assert_eq!(state.difficulty, AiDifficulty::Hard);
    assert_eq!(state.last_think_tick, 0);
    assert_eq!(state.attacked_at, None);
    assert!(!state.scout_done);
    assert!(state.enemy_seen.is_empty());
    assert_eq!(state.phase, AiPhase::Opening);
    assert_eq!(state.resign_since, None);
    assert_eq!(state.plan.id, "hard_pressure");
}

#[test]
fn gathers_nearest_visible_food_node() {
    let mut world = setup(1);
    let near = add_node(&mut world, "berry_bush", Tile { x: 24, y: 23 });
    let _far = add_node(&mut world, "berry_bush", Tile { x: 29, y: 23 });
    let _tree = add_node(&mut world, "tree", Tile { x: 23, y: 25 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    assert_eq!(gather_targets(&cmds), vec![near]);
}

#[test]
fn cottage_is_built_when_pop_headroom_is_low() {
    let mut world = setup(3);
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    assert_eq!(count_builds(&cmds, "cottage", &world), 1);
    let mut roomy = setup(2);
    roomy.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut cmds = Vec::new();
    economy::think(&roomy, &mut state, &mut cmds);
    assert_eq!(count_builds(&cmds, "cottage", &roomy), 0);
}

#[test]
fn fog_blocks_unseen_resources_unless_disabled() {
    let mut world = setup(1);
    let far = add_node(&mut world, "berry_bush", Tile { x: 55, y: 55 });
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    assert!(state.difficulty.use_fog());
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    assert!(gather_targets(&cmds).is_empty());
    let mut brutal = AiState::new(PlayerId(0), AiDifficulty::Brutal);
    assert!(!brutal.difficulty.use_fog());
    let mut cmds = Vec::new();
    economy::think(&world, &mut brutal, &mut cmds);
    assert_eq!(gather_targets(&cmds), vec![far]);
}

#[test]
fn easy_and_novice_assign_fewer_settlers_per_think() {
    let mut world = setup(4);
    add_building(&mut world, "cottage", Tile { x: 15, y: 15 });
    let _bush = add_node(&mut world, "berry_bush", Tile { x: 24, y: 23 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut standard = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut standard, &mut cmds);
    assert_eq!(gather_targets(&cmds).len(), 4);
    let mut easy = AiState::new(PlayerId(0), AiDifficulty::Easy);
    let mut cmds = Vec::new();
    economy::think(&world, &mut easy, &mut cmds);
    assert_eq!(gather_targets(&cmds).len(), 2);
    let mut novice = AiState::new(PlayerId(0), AiDifficulty::Novice);
    let mut cmds = Vec::new();
    economy::think(&world, &mut novice, &mut cmds);
    assert_eq!(gather_targets(&cmds).len(), 1);
}

#[test]
fn plan_advances_only_when_step_done_and_threshold_met() {
    let mut world = setup(3);
    add_building(&mut world, "cottage", Tile { x: 15, y: 15 });
    add_building(&mut world, "granary", Tile { x: 15, y: 20 });
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "sawpit");
    assert_eq!(state.plan.current().unwrap().at, 4);
    add_building(&mut world, "sawpit", Tile { x: 18, y: 15 });
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "sawpit");
    let settler = world.data.unit_key("settler").unwrap();
    for x in 30..32 {
        world
            .spawn_unit(settler, PlayerId(0), Pos::tile_center(Tile { x, y: 30 }))
            .unwrap();
    }
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "barracks");
    assert_eq!(state.plan.current().unwrap().at, 5);
    add_building(&mut world, "barracks", Tile { x: 18, y: 20 });
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "era_2");
    assert_eq!(state.plan.current().unwrap().at, 12);
    for x in 32..39 {
        world
            .spawn_unit(settler, PlayerId(0), Pos::tile_center(Tile { x, y: 30 }))
            .unwrap();
    }
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "era_2");
    world.players[0].era = 2;
    state.plan.advance(&world, PlayerId(0));
    assert_eq!(state.plan.current().unwrap().key, "archery_yard");
    assert_eq!(state.plan.current().unwrap().at, 8);
}

#[test]
fn build_order_emits_build_and_train_without_duplicates() {
    let mut world = setup(3);
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    hf_ai::build_order::think(&world, &mut state, &mut cmds);
    assert_eq!(count_builds(&cmds, "cottage", &world), 1);
    assert!(
        cmds.iter()
            .any(|cmd| matches!(cmd, Command::Train { count: 1, .. }))
    );
    let build = cmds.iter().find(|c| matches!(c, Command::Build { .. }));
    if let Some(Command::Build { tile, def, .. }) = build {
        assert_eq!(*def, world.data.building_key("cottage").unwrap());
        assert!(world.can_place(*def, *tile));
    } else {
        panic!("no build command");
    }
    hf_ai::build_order::think(&world, &mut state, &mut cmds);
    assert_eq!(count_builds(&cmds, "cottage", &world), 1);
    assert_eq!(
        cmds.iter()
            .filter(|cmd| matches!(cmd, Command::Train { .. }))
            .count(),
        1
    );
}

#[test]
fn research_era_waits_for_empty_hall_queue() {
    let mut world = setup(12);
    add_building(&mut world, "granary", Tile { x: 15, y: 20 });
    add_building(&mut world, "sawpit", Tile { x: 18, y: 15 });
    world.players[0].resources[0] = 500_000;
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let idx = state
        .plan
        .steps
        .iter()
        .position(|s| s.key == "era_2")
        .unwrap();
    state.plan.cursor = idx as u32;
    let mut cmds = Vec::new();
    hf_ai::build_order::think(&world, &mut state, &mut cmds);
    let era_2 = world.data.tech_key("era_2").unwrap();
    assert!(
        cmds.iter()
            .any(|cmd| matches!(cmd, Command::Research { def, .. } if *def == era_2))
    );
    let hall = world.entities.iter().next().unwrap().id;
    let settler = world.data.unit_key("settler").unwrap();
    let queue = &mut world
        .entities
        .get_mut(hall)
        .unwrap()
        .building
        .as_mut()
        .unwrap()
        .queue;
    queue.push(hf_sim::QueueItem {
        def: settler,
        ticks_left: 50,
        paid: Default::default(),
    });
    let mut cmds = Vec::new();
    hf_ai::build_order::think(&world, &mut state, &mut cmds);
    assert!(
        !cmds
            .iter()
            .any(|cmd| matches!(cmd, Command::Research { .. }))
    );
}

#[test]
fn economy_repairs_damaged_building_and_replaces_dropoff() {
    let mut world = setup(5);
    add_building(&mut world, "cottage", Tile { x: 15, y: 15 });
    let granary = add_building(&mut world, "granary", Tile { x: 15, y: 20 });
    let sawpit = add_building(&mut world, "sawpit", Tile { x: 18, y: 15 });
    world.entities.get_mut(granary).unwrap().hp = 100;
    let food = add_node(&mut world, "berry_bush", Tile { x: 24, y: 23 });
    let timber = add_node(&mut world, "tree", Tile { x: 24, y: 24 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);
    let hall_key = world.data.building_key("hall").unwrap();
    let hall = world
        .entities
        .iter()
        .find(|e| e.owner == PlayerId(0) && e.def == hall_key);
    let hall = hall.map(|e| e.id).unwrap();
    let mut settlers: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|e| e.owner == PlayerId(0) && e.unit.is_some())
        .map(|e| e.id)
        .collect();
    settlers.sort();
    for (i, id) in settlers.iter().enumerate().take(4) {
        let target = if i < 2 { food } else { timber };
        let cmd = Command::Gather {
            units: vec![*id],
            target,
            queue: false,
        };
        apply_command(&mut world, PlayerId(0), &cmd, &mut Vec::new());
    }
    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    let repaired = cmds
        .iter()
        .any(|cmd| matches!(cmd, Command::Repair { target, .. } if *target == granary));
    assert!(repaired);
    assert_eq!(count_builds(&cmds, "granary", &world), 0);
    assert_eq!(count_builds(&cmds, "sawpit", &world), 0);

    let _ = world.entities.remove(granary);
    let _ = world.entities.remove(sawpit);
    assert!(world.entities.get(hall).is_some());
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    assert_eq!(count_builds(&cmds, "granary", &world), 1);
    assert_eq!(count_builds(&cmds, "sawpit", &world), 1);
    let mut used: Vec<EntityId> = Vec::new();
    for cmd in &cmds {
        if let Command::Build { units, .. } = cmd {
            assert!(!units.is_empty());
            for &id in units {
                assert!(!used.contains(&id), "builder claimed twice");
                used.push(id);
            }
        }
    }
    assert!(world.entities.get(hall).is_some());
}
