//! Headless tests for the scenario editor and campaign screens: painting,
//! scenario round trips, state persistence and pure layout. No window calls.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hf_client::screens::campaign::{
    Campaign, CampaignMission, CampaignProgress, CampaignState, campaign_layout, progress_path,
};
use hf_client::screens::common::Rect;
use hf_client::screens::editor::{
    ELEVATION_BRUSH, EditorState, ObjectKind, TriggerKind, elevation_brush, make_trigger,
    paint_brush, scenario_roundtrip, trigger_summary,
};
use hf_core::Tile;
use hf_data::load_default;
use hf_data::scenario::{
    Scenario, ScenarioCondition, ScenarioEffect, ScenarioObject, ScenarioPaint, ScenarioPlayer,
    ScenarioTrigger, parse_scenario_str, read_scenario, scenario_to_toml, validate_scenario,
    write_scenario,
};
use hf_sim::{Map, Terrain};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

#[rustfmt::skip]
fn temp_dir(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("hf_editor_test_{}_{tag}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[rustfmt::skip]
fn count_terrain(map: &Map, terrain: Terrain) -> usize {
    let mut total = 0;
    for y in 0..map.height() { for x in 0..map.width() { if map.terrain(Tile { x, y }) == Some(terrain) { total += 1; } } }
    total
}

#[rustfmt::skip]
fn sample_scenario(id: &str) -> Scenario {
    Scenario {
        id: id.to_owned(), name: "Sample Scenario".to_owned(), briefing: "A short briefing.".to_owned(), size: 16, seed: 42,
        player: vec![
            ScenarioPlayer { slot: 0, name: "You".into(), faction: "aldermere".into(), team: 0, ai: String::new() },
            ScenarioPlayer { slot: 1, name: "Rival".into(), faction: "korvash".into(), team: 1, ai: "standard".into() },
        ],
        object: vec![
            ScenarioObject { kind: "unit".into(), def: "settler".into(), player: 0, tile: [3, 4] },
            ScenarioObject { kind: "building".into(), def: "hall".into(), player: 0, tile: [5, 6] },
            ScenarioObject { kind: "node".into(), def: "tree".into(), player: 255, tile: [7, 8] },
            ScenarioObject { kind: "relic".into(), def: "relic".into(), player: 255, tile: [9, 10] },
        ],
        trigger: vec![
            ScenarioTrigger {
                once: true,
                condition: vec![ScenarioCondition::Timer { seconds: 20 }, ScenarioCondition::UnitsInArea { player: 0, tile: [8, 8], radius: 3, count: 2 }],
                effect: vec![ScenarioEffect::Message { text: "Hold the ford.".to_owned() }, ScenarioEffect::Win { player: None }],
            },
            ScenarioTrigger {
                once: false,
                condition: vec![ScenarioCondition::Flag { id: 2 }],
                effect: vec![
                    ScenarioEffect::Spawn { def: "levy".into(), player: 1, tile: [10, 10], count: 3 },
                    ScenarioEffect::GiveResources { player: 0, res: "timber".into(), amount: 200 },
                    ScenarioEffect::ChangeDiplomacy { a: 0, b: 1, relation: "ally".into() },
                    ScenarioEffect::MoveCamera { tile: [2, 2] }, ScenarioEffect::Lose { player: 0 }, ScenarioEffect::SetFlag { id: 3 },
                ],
            },
        ],
        paint: vec![
            ScenarioPaint { tile: [0, 0], terrain: "dirt".into(), elevation: Some(3) },
            ScenarioPaint { tile: [1, 1], terrain: "deep_water".into(), elevation: None },
            ScenarioPaint { tile: [2, 2], terrain: "snow".into(), elevation: Some(7) },
        ],
    }
}

#[rustfmt::skip]
#[test]
fn paint_brush_covers_square_radii_and_clips_at_borders() {
    let mut map = Map::new(16, 16, Terrain::Grass);
    paint_brush(&mut map, Tile { x: 8, y: 8 }, 0, Terrain::Dirt, Some(2));
    assert_eq!(count_terrain(&map, Terrain::Dirt), 1);
    assert_eq!(map.terrain(Tile { x: 8, y: 8 }), Some(Terrain::Dirt));
    assert_eq!(map.elevation(Tile { x: 8, y: 8 }), Some(2));
    assert_eq!(map.terrain(Tile { x: 7, y: 8 }), Some(Terrain::Grass));
    paint_brush(&mut map, Tile { x: 4, y: 4 }, 1, Terrain::Sand, None);
    assert_eq!(count_terrain(&map, Terrain::Sand), 9);
    for y in 3..=5 { for x in 3..=5 { assert_eq!(map.terrain(Tile { x, y }), Some(Terrain::Sand), "tile {x},{y}"); } }
    assert_eq!(map.terrain(Tile { x: 2, y: 4 }), Some(Terrain::Grass));
    assert_eq!(map.terrain(Tile { x: 6, y: 4 }), Some(Terrain::Grass));
    assert_eq!(map.elevation(Tile { x: 4, y: 4 }), Some(0));
    paint_brush(&mut map, Tile { x: 8, y: 8 }, 3, Terrain::Cliff, Some(5));
    assert_eq!(count_terrain(&map, Terrain::Cliff), 49);
    for (x, y) in [(5, 5), (11, 5), (5, 11), (11, 11)] { assert_eq!(map.terrain(Tile { x, y }), Some(Terrain::Cliff)); }
    assert_eq!(map.terrain(Tile { x: 4, y: 8 }), Some(Terrain::Grass));
    assert_eq!(map.terrain(Tile { x: 12, y: 8 }), Some(Terrain::Grass));
    let mut edge = Map::new(16, 16, Terrain::Grass);
    paint_brush(&mut edge, Tile { x: 0, y: 0 }, 3, Terrain::Snow, None);
    assert_eq!(count_terrain(&edge, Terrain::Snow), 16);
    assert_eq!(edge.terrain(Tile { x: 3, y: 3 }), Some(Terrain::Snow));
    assert_eq!(edge.terrain(Tile { x: 4, y: 0 }), Some(Terrain::Grass));
    assert_eq!(edge.terrain(Tile { x: 0, y: 4 }), Some(Terrain::Grass));
    paint_brush(&mut edge, Tile { x: 15, y: 15 }, 3, Terrain::Road, None);
    assert_eq!(count_terrain(&edge, Terrain::Road), 16);
    paint_brush(&mut edge, Tile { x: 1, y: 1 }, 3, Terrain::Dirt, None);
    assert_eq!(count_terrain(&edge, Terrain::Dirt), 25);
    let mut corner = Map::new(8, 8, Terrain::Grass);
    paint_brush(&mut corner, Tile { x: 0, y: 0 }, 1, Terrain::Dirt, Some(1));
    assert_eq!(count_terrain(&corner, Terrain::Dirt), 4);
}

#[rustfmt::skip]
#[test]
fn paint_brush_clamps_elevation_and_none_leaves_it_unchanged() {
    let mut map = Map::new(8, 8, Terrain::Grass);
    paint_brush(&mut map, Tile { x: 2, y: 2 }, 0, Terrain::Dirt, Some(9));
    assert_eq!(map.elevation(Tile { x: 2, y: 2 }), Some(7));
    paint_brush(&mut map, Tile { x: 2, y: 2 }, 0, Terrain::Sand, None);
    assert_eq!(map.terrain(Tile { x: 2, y: 2 }), Some(Terrain::Sand));
    assert_eq!(map.elevation(Tile { x: 2, y: 2 }), Some(7));
    paint_brush(&mut map, Tile { x: 2, y: 2 }, 0, Terrain::Sand, Some(0));
    assert_eq!(map.elevation(Tile { x: 2, y: 2 }), Some(0));
    paint_brush(&mut map, Tile { x: 2, y: 2 }, 0, Terrain::Sand, Some(4));
    assert_eq!(map.elevation(Tile { x: 2, y: 2 }), Some(4));
    assert_eq!(ELEVATION_BRUSH, 1, "elevation brush is radius 1 = 3x3");
    elevation_brush(&mut map, Tile { x: 4, y: 4 }, ELEVATION_BRUSH, 5);
    for y in 3..=5 { for x in 3..=5 { assert_eq!(map.elevation(Tile { x, y }), Some(5), "tile {x},{y}"); } }
    for (x, y) in [(2, 2), (2, 4), (6, 4)] { assert_eq!(map.elevation(Tile { x, y }), Some(if (x, y) == (2, 2) { 4 } else { 0 }), "outside 3x3 {x},{y}"); }
    assert_eq!(map.terrain(Tile { x: 4, y: 4 }), Some(Terrain::Grass));
    elevation_brush(&mut map, Tile { x: 4, y: 4 }, ELEVATION_BRUSH, -9);
    for (x, y) in [(3, 3), (4, 4), (5, 5)] { assert_eq!(map.elevation(Tile { x, y }), Some(0), "clamped at 0 {x},{y}"); }
    assert_eq!(map.elevation(Tile { x: 2, y: 2 }), Some(4), "outside 3x3 unaffected");
    elevation_brush(&mut map, Tile { x: 0, y: 0 }, ELEVATION_BRUSH, 2);
    for (x, y) in [(0, 0), (1, 1)] { assert_eq!(map.elevation(Tile { x, y }), Some(2), "edge tile {x},{y}"); }
    for (x, y) in [(2, 0), (0, 2)] { assert_eq!(map.elevation(Tile { x, y }), Some(0), "outside 3x3 {x},{y}"); }
}

#[rustfmt::skip]
#[test]
fn scenario_roundtrip_preserves_every_table() {
    let scen = sample_scenario("roundtrip");
    let data = load_default().expect("default data loads");
    validate_scenario(&scen, &data).expect("sample scenario is valid");
    assert_eq!(scenario_roundtrip(&scen), scen);
    let text = scenario_to_toml(&scen).expect("serialize scenario");
    assert_eq!(parse_scenario_str(&text).expect("parse scenario"), scen);
    let dir = temp_dir("roundtrip");
    let path = dir.join("scenario.toml");
    write_scenario(&path, &scen).expect("write scenario");
    assert_eq!(read_scenario(&path).expect("read scenario"), scen);
    let _ = std::fs::remove_dir_all(&dir);
}

#[rustfmt::skip]
#[test]
fn editor_state_rebuilds_map_paint_and_loads_files() {
    let scen = sample_scenario("map");
    let mut state = EditorState::from_scenario(scen.clone());
    assert_eq!(state.scenario, scen);
    assert_eq!((state.map.width(), state.map.height()), (16, 16));
    assert_eq!(state.map.terrain(Tile { x: 0, y: 0 }), Some(Terrain::Dirt));
    assert_eq!(state.map.elevation(Tile { x: 0, y: 0 }), Some(3));
    assert_eq!(state.map.terrain(Tile { x: 1, y: 1 }), Some(Terrain::DeepWater));
    assert_eq!(state.map.elevation(Tile { x: 1, y: 1 }), Some(0));
    assert_eq!(state.map.terrain(Tile { x: 2, y: 2 }), Some(Terrain::Snow));
    assert_eq!(state.map.elevation(Tile { x: 2, y: 2 }), Some(7));
    assert_eq!(state.map.terrain(Tile { x: 3, y: 3 }), Some(Terrain::Grass));
    assert_eq!(state.map.elevation(Tile { x: 3, y: 3 }), Some(0));
    state.rebuild_paint();
    assert_eq!(state.scenario.paint, scen.paint);
    let dir = temp_dir("editor_load");
    let path = dir.join("map.toml");
    write_scenario(&path, &scen).expect("write scenario");
    let loaded = EditorState::load(&path).expect("load scenario");
    assert_eq!(loaded.scenario, scen);
    assert_eq!(loaded.map, state.map);
    assert!(EditorState::load(&dir.join("missing.toml")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[rustfmt::skip]
#[test]
fn editor_new_is_blank_and_demo_is_populated() {
    let blank = EditorState::new();
    assert_eq!(blank.scenario.id, "editor_1");
    assert_eq!(blank.scenario.size, 64);
    assert_eq!((blank.map.width(), blank.map.height()), (64, 64));
    assert_eq!(blank.scenario.player.len(), 1);
    assert_eq!(blank.scenario.player[0].slot, 0);
    assert!(blank.scenario.object.is_empty() && blank.scenario.trigger.is_empty() && blank.scenario.paint.is_empty());
    assert_eq!(count_terrain(&blank.map, Terrain::Grass), 64 * 64);
    let demo = EditorState::demo();
    let data = load_default().expect("default data loads");
    validate_scenario(&demo.scenario, &data).expect("demo scenario validates");
    assert!(demo.scenario.object.len() >= 5 && demo.scenario.trigger.len() >= 2);
    assert!(demo.scenario.trigger.iter().any(|t| t.effect.iter().any(|e| matches!(e, ScenarioEffect::Message { .. }))));
    assert!(demo.scenario.trigger.iter().any(|t| t.condition.iter().any(|c| matches!(c, ScenarioCondition::Timer { .. }))));
    assert!(!demo.trigger_text.trim().is_empty());
    assert!(count_terrain(&demo.map, Terrain::Grass) < 64 * 64);
    assert!(demo.scenario.paint.len() > 10 && demo.scenario.paint.iter().any(|p| p.elevation.is_some()));
    let reloaded = EditorState::from_scenario(scenario_roundtrip(&demo.scenario));
    assert_eq!(reloaded.scenario, demo.scenario);
    assert_eq!(reloaded.map, demo.map);
}

#[rustfmt::skip]
#[test]
fn editor_places_and_clears_objects_with_node_owner_255() {
    let mut state = EditorState::new();
    state.object_player = 3;
    let unit_key = state.current_object_key().expect("unit key");
    state.place_object(Tile { x: 10, y: 11 });
    let placed = state.scenario.object.last().expect("placed unit");
    assert_eq!((placed.kind.as_str(), placed.def.as_str(), placed.player, placed.tile), ("unit", unit_key.as_str(), 3, [10, 11]));
    state.object_kind = ObjectKind::Node;
    state.object_index = 0;
    state.place_object(Tile { x: 12, y: 13 });
    let node = state.scenario.object.last().expect("placed node");
    assert_eq!((node.kind.as_str(), node.player), ("node", 255));
    assert_eq!(node.def, state.current_object_key().expect("node key"));
    let before = state.scenario.object.len();
    state.place_object(Tile { x: 64, y: 0 });
    assert_eq!(state.scenario.object.len(), before, "out-of-bounds placement ignored");
    state.object_kind = ObjectKind::Building;
    state.object_index = 0;
    state.place_object(Tile { x: 20, y: 20 });
    state.place_object(Tile { x: 20, y: 20 });
    assert_eq!(state.scenario.object.len(), before + 2);
    assert!(state.clear_object_at(Tile { x: 20, y: 20 }));
    assert_eq!(state.scenario.object.len(), before + 1);
    assert!(state.clear_object_at(Tile { x: 20, y: 20 }));
    assert!(!state.clear_object_at(Tile { x: 20, y: 20 }));
    assert!(state.clear_object_at(Tile { x: 12, y: 13 }));
    assert_eq!(state.scenario.object.len(), before - 1);
}

#[rustfmt::skip]
#[test]
fn trigger_form_builds_message_and_timer_triggers() {
    let message = make_trigger(TriggerKind::Message, "12", "Hold the ford.");
    assert!(message.once);
    assert_eq!(message.condition, vec![ScenarioCondition::Timer { seconds: 12 }]);
    assert_eq!(message.effect, vec![ScenarioEffect::Message { text: "Hold the ford.".to_owned() }]);
    assert_eq!(trigger_summary(&message), "timer 12s -> message \"Hold the ford.\"");
    let timer = make_trigger(TriggerKind::Timer, "90", "ignored");
    assert_eq!(timer.condition, vec![ScenarioCondition::Timer { seconds: 90 }]);
    assert_eq!(timer.effect, vec![ScenarioEffect::Win { player: None }]);
    assert_eq!(trigger_summary(&timer), "timer 90s -> win");
    let fallback = make_trigger(TriggerKind::Message, "", "   ");
    assert_eq!(fallback.condition, vec![ScenarioCondition::Timer { seconds: 20 }]);
    assert!(matches!(fallback.effect.as_slice(), [ScenarioEffect::Message { text }] if !text.is_empty()));
}

#[rustfmt::skip]
fn campaign_fixture(dir: &Path, scenario: &Scenario, missing_second: bool) -> (PathBuf, PathBuf, PathBuf) {
    let scenarios = dir.join("scenarios");
    std::fs::create_dir_all(&scenarios).expect("create scenarios dir");
    write_scenario(&scenarios.join("m1.toml"), scenario).expect("write m1");
    if !missing_second { write_scenario(&scenarios.join("m2.toml"), scenario).expect("write m2"); }
    let second = if missing_second { "missing" } else { "m2" };
    let campaign = Campaign {
        id: "test_campaign".into(), name: "Test Campaign".into(),
        mission: vec![
            CampaignMission { id: "m1".into(), name: "First Mission".into(), scenario: "m1".into(), briefing: "Build a hall and gather timber.".into(), next: "m2".into() },
            CampaignMission { id: "m2".into(), name: "Second Mission".into(), scenario: second.into(), briefing: "Defend the ford.".into(), next: String::new() },
        ],
    };
    let campaign_path = dir.join("campaign.toml");
    std::fs::write(&campaign_path, toml::to_string(&campaign).expect("encode campaign")).expect("write campaign");
    (campaign_path, scenarios, dir.join("progress").join("campaign.toml"))
}

#[rustfmt::skip]
#[test]
fn campaign_loads_missions_scenarios_and_persists_progress() {
    let dir = temp_dir("campaign_load");
    let scen = sample_scenario("m1_scenario");
    let (campaign_path, scenarios, progress) = campaign_fixture(&dir, &scen, false);
    let mut state = CampaignState::load(&campaign_path, &scenarios, &progress).expect("load campaign");
    assert_eq!((state.campaign.id.as_str(), state.campaign.name.as_str()), ("test_campaign", "Test Campaign"));
    assert_eq!(state.campaign.mission.len(), 2);
    assert!(state.error.is_none() && state.completed.is_empty());
    assert_eq!(state.mission(0).map(|m| m.name.as_str()), Some("First Mission"));
    assert!(state.mission(2).is_none());
    assert_eq!(state.load_mission_scenario(0).expect("mission 0 scenario"), scen);
    assert!(state.load_mission_scenario(9).is_err());
    state.mark_completed("m1");
    assert!(state.completed.contains("m1"));
    assert!(state.error.is_none(), "{:?}", state.error);
    let parsed: CampaignProgress = toml::from_str(&std::fs::read_to_string(&progress).expect("progress written")).expect("progress parses");
    assert_eq!(parsed.completed, vec!["m1".to_owned()]);
    let mut again = CampaignState::load(&campaign_path, &scenarios, &progress).expect("reload campaign");
    assert!(again.completed.contains("m1") && !again.completed.contains("m2"));
    again.mark_completed("m2");
    let parsed: CampaignProgress = toml::from_str(&std::fs::read_to_string(&progress).expect("read progress")).expect("parse progress");
    assert_eq!(parsed.completed, vec!["m1".to_owned(), "m2".to_owned()]);
    std::fs::write(&progress, "completed = [\"m2\"]\n").expect("write progress");
    again.reload_progress();
    assert_eq!(again.completed, BTreeSet::from(["m2".to_owned()]));
    assert!(again.error.is_none());
    std::fs::write(&progress, "completed = [unterminated").expect("write corrupt progress");
    let corrupt = CampaignState::load(&campaign_path, &scenarios, &progress).expect("corrupt progress still loads");
    assert!(corrupt.completed.is_empty() && corrupt.error.is_some());
    std::fs::remove_file(&progress).expect("remove progress");
    let fresh = CampaignState::load(&campaign_path, &scenarios, &progress).expect("fresh load");
    assert!(fresh.completed.is_empty() && fresh.error.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[rustfmt::skip]
#[test]
fn campaign_reports_missing_scenarios_and_bad_files() {
    let dir = temp_dir("campaign_errors");
    let scen = sample_scenario("m1_scenario");
    let (campaign_path, scenarios, progress) = campaign_fixture(&dir, &scen, true);
    let state = CampaignState::load(&campaign_path, &scenarios, &progress).expect("campaign loads");
    assert!(state.load_mission_scenario(0).is_ok());
    let error = state.load_mission_scenario(1).expect_err("missing scenario file");
    assert!(error.contains("missing"), "{error}");
    let bad = dir.join("bad.toml");
    std::fs::write(&bad, "id = \"x\"\nname = \"Bad\"\nextra = 1\n").expect("write bad campaign");
    assert!(CampaignState::load(&bad, &scenarios, &progress).is_err());
    assert!(CampaignState::load(&dir.join("nope.toml"), &scenarios, &progress).is_err());
    let mut invalid = scen.clone();
    invalid.object.push(ScenarioObject { kind: "unit".into(), def: "no_such_unit".into(), player: 0, tile: [1, 1] });
    write_scenario(&scenarios.join("m1.toml"), &invalid).expect("write invalid scenario");
    let state = CampaignState::load(&campaign_path, &scenarios, &progress).expect("campaign loads");
    let error = state.load_mission_scenario(0).expect_err("unknown def rejected");
    assert!(error.contains("no_such_unit"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[rustfmt::skip]
#[test]
fn campaign_new_without_assets_is_graceful() {
    let state = CampaignState::new();
    assert!(state.error.is_some() || !state.campaign.mission.is_empty());
    if state.campaign.mission.is_empty() { assert!(state.error.is_some()); }
}

#[rustfmt::skip]
#[test]
fn campaign_layout_fits_viewports_and_keeps_selection_visible() {
    let inside = |rect: Rect, vp: (f32, f32)| rect.0 >= -0.001 && rect.1 >= -0.001 && rect.0 + rect.2 <= vp.0 + 0.001 && rect.1 + rect.3 <= vp.1 + 0.001;
    for vp in [(1280.0, 720.0), (800.0, 600.0)] {
        for count in [0usize, 1, 6] {
            let layout = campaign_layout(vp, count, 0);
            assert!(inside(layout.list, vp) && inside(layout.briefing, vp));
            assert!(inside(layout.start, vp) && inside(layout.back, vp), "{vp:?} count {count}");
            assert!(layout.start.0 >= layout.back.0 + layout.back.2);
            assert_eq!(layout.rows.len(), count);
            assert_eq!((layout.first_mission, layout.hidden_before, layout.hidden_after), (0, 0, 0));
            for row in &layout.rows { assert!(inside(*row, vp) && row.1 + row.3 <= layout.list.1 + layout.list.3 + 0.001); }
            assert!(layout.rows.windows(2).all(|pair| pair[0].1 + pair[0].3 <= pair[1].1));
        }
        let layout = campaign_layout(vp, 40, 30);
        assert!(layout.rows.len() < 40);
        assert!(layout.rows.iter().all(|row| inside(*row, vp)));
        assert_eq!(layout.first_mission, layout.hidden_before);
        assert_eq!(layout.hidden_before + layout.rows.len() + layout.hidden_after, 40);
    }
    for selected in 0..40 {
        let layout = campaign_layout((800.0, 600.0), 40, selected);
        assert!(layout.first_mission <= selected && selected < layout.first_mission + layout.rows.len(), "selected {selected} hidden");
    }
}

#[rustfmt::skip]
#[test]
fn progress_path_lives_under_config() {
    let path = progress_path();
    assert!(path.ends_with(".config/hearthfall/campaign.toml"), "{}", path.display());
}

#[rustfmt::skip]
#[test]
fn default_campaign_assets_load_when_present() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let campaign = root.join("assets/campaigns/aldermere_campaign.toml");
    assert!(campaign.is_file(), "missing default campaign: {}", campaign.display());
    let dir = temp_dir("real_campaign");
    let state = CampaignState::load(&campaign, &root.join("assets/scenarios"), &dir.join("campaign.toml")).expect("default campaign loads");
    assert_eq!(state.campaign.mission.len(), 6, "expected tutorial plus five missions");
    for index in 0..state.campaign.mission.len() {
        let loaded = state.load_mission_scenario(index);
        assert!(loaded.is_ok(), "mission {index}: {:?}", loaded.err());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
