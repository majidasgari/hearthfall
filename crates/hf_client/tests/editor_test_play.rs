//! Headless regression: editor Test Play scenarios include live map paint.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use hf_client::screens::editor::{EditorState, paint_brush};
use hf_core::Tile;
use hf_data::scenario::{Scenario, ScenarioPaint, ScenarioPlayer, write_scenario};
use hf_sim::Terrain;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("hf_editor_test_{}_{tag}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn loadable_scenario(id: &str) -> Scenario {
    Scenario {
        id: id.to_owned(),
        name: "Paint Load".to_owned(),
        briefing: String::new(),
        size: 16,
        seed: 42,
        player: vec![ScenarioPlayer {
            slot: 0,
            name: "You".into(),
            faction: "aldermere".into(),
            team: 0,
            ai: String::new(),
        }],
        object: Vec::new(),
        trigger: Vec::new(),
        paint: vec![
            ScenarioPaint {
                tile: [0, 0],
                terrain: "dirt".into(),
                elevation: Some(3),
            },
            ScenarioPaint {
                tile: [1, 1],
                terrain: "deep_water".into(),
                elevation: None,
            },
        ],
    }
}

#[rustfmt::skip]
#[test]
fn test_play_scenario_includes_paint_after_new_and_load() {
    let row = |paint: &[ScenarioPaint], tile: [u16; 2]| paint.iter().find(|p| p.tile == tile).cloned().expect("paint row");
    let mut state = EditorState::new();
    paint_brush(&mut state.map, Tile { x: 5, y: 6 }, 0, Terrain::Sand, Some(2));
    paint_brush(&mut state.map, Tile { x: 7, y: 8 }, 0, Terrain::Dirt, None);
    let scen = state.test_play_scenario();
    let sand = row(&scen.paint, [5, 6]);
    let dirt = row(&scen.paint, [7, 8]);
    assert_eq!((sand.terrain.as_str(), sand.elevation, dirt.terrain.as_str(), dirt.elevation), ("sand", Some(2), "dirt", None));
    let dir = temp_dir("paint_load");
    let path = dir.join("scenario.toml");
    write_scenario(&path, &loadable_scenario("paint_load")).expect("write scenario");
    let mut loaded = EditorState::load(&path).expect("load scenario");
    paint_brush(&mut loaded.map, Tile { x: 10, y: 11 }, 0, Terrain::Road, Some(1));
    let scen = loaded.test_play_scenario();
    let loaded_row = row(&scen.paint, [0, 0]);
    let road = row(&scen.paint, [10, 11]);
    assert_eq!((loaded_row.terrain.as_str(), loaded_row.elevation, road.terrain.as_str(), road.elevation), ("dirt", Some(3), "road", Some(1)));
    std::fs::remove_dir_all(&dir).expect("remove temp dir");
}
