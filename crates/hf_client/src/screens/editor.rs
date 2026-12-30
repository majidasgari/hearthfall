//! Scenario editor screen (phase 22, M21 task 21.1 / 21.3).
//!
//! State, map painting, object/trigger editing and persistence live here; layout,
//! drawing and input widgets live in `editor_support.rs`.

use std::path::{Path, PathBuf};

use hf_core::Tile;
use hf_data::GameData;
use hf_data::scenario::{
    Scenario, ScenarioCondition, ScenarioEffect, ScenarioObject, ScenarioPaint, ScenarioPlayer,
    ScenarioTrigger, parse_scenario_str, scenario_to_toml, validate_scenario, write_scenario,
};
use hf_sim::{Map, Terrain};

use crate::camera::Camera;
use crate::render::minimap::Minimap;

#[path = "editor_support.rs"]
mod support;

pub const SCENARIO_DIR: &str = "assets/scenarios";
pub const EDITOR_SIZE: u16 = 64;
pub const ELEVATION_BRUSH: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum EditorMode { Terrain, Elevation, Objects, Players, Triggers }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum ObjectKind { Unit, Building, Node }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum TriggerKind { Message, Timer }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum TriggerField { None, Seconds, Text }

#[derive(Clone, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum EditorAction { None, Back, TestPlay(Scenario) }

#[rustfmt::skip]
pub struct EditorState {
    pub scenario: Scenario, pub map: Map, pub camera: Camera, pub data: GameData,
    pub mode: EditorMode, pub terrain: Terrain, pub elevation_raise: bool,
    pub object_kind: ObjectKind, pub object_index: usize, pub object_player: u8, pub player_id: u8,
    pub trigger_kind: TriggerKind, pub trigger_seconds: String, pub trigger_text: String,
    pub focus: TriggerField, pub selected: Option<Tile>, pub load_cursor: usize,
    pub drag_anchor: Option<(f32, f32)>,
    pub status: Option<String>,
    pub minimap: Option<Minimap>, pub minimap_dirty: bool,
}

#[rustfmt::skip]
pub fn terrain_name(terrain: Terrain) -> &'static str {
    match terrain {
        Terrain::Grass => "grass", Terrain::Dirt => "dirt", Terrain::Sand => "sand", Terrain::Snow => "snow",
        Terrain::Shallows => "shallows", Terrain::DeepWater => "deep_water", Terrain::Road => "road", Terrain::Cliff => "cliff",
    }
}

#[rustfmt::skip]
pub fn terrain_from_name(name: &str) -> Terrain {
    match name.to_ascii_lowercase().as_str() {
        "dirt" => Terrain::Dirt, "sand" => Terrain::Sand, "snow" => Terrain::Snow, "shallows" => Terrain::Shallows,
        "deep_water" | "deepwater" => Terrain::DeepWater, "road" => Terrain::Road, "cliff" => Terrain::Cliff,
        _ => Terrain::Grass,
    }
}

#[rustfmt::skip]
fn tile_xy(x: i32, y: i32) -> Option<Tile> {
    let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else { return None; };
    Some(Tile { x, y })
}

#[rustfmt::skip]
pub fn paint_brush(map: &mut Map, center: Tile, radius: u16, terrain: Terrain, elevation: Option<u8>) {
    let r = i32::from(radius);
    let (cx, cy) = (i32::from(center.x), i32::from(center.y));
    for dy in -r..=r {
        for dx in -r..=r {
            let Some(tile) = tile_xy(cx + dx, cy + dy) else { continue; };
            map.set_terrain(tile, terrain);
            if let Some(elevation) = elevation { map.set_elevation(tile, elevation.min(7)); }
        }
    }
}

#[rustfmt::skip]
pub fn elevation_brush(map: &mut Map, center: Tile, radius: u16, delta: i8) {
    let r = i32::from(radius);
    let (cx, cy) = (i32::from(center.x), i32::from(center.y));
    for dy in -r..=r {
        for dx in -r..=r {
            let Some(tile) = tile_xy(cx + dx, cy + dy) else { continue; };
            if let Some(current) = map.elevation(tile) {
                map.set_elevation(tile, (i16::from(current) + i16::from(delta)).clamp(0, 7) as u8);
            }
        }
    }
}

#[rustfmt::skip]
pub fn scenario_roundtrip(scen: &Scenario) -> Scenario {
    let text = scenario_to_toml(scen).expect("serialize scenario to TOML");
    parse_scenario_str(&text).expect("parse scenario TOML")
}

#[rustfmt::skip]
pub fn blank_scenario() -> Scenario {
    Scenario {
        id: "editor_1".to_owned(), name: "Untitled Scenario".to_owned(), briefing: String::new(),
        size: EDITOR_SIZE, seed: 7,
        player: vec![ScenarioPlayer { slot: 0, name: "You".to_owned(), faction: "aldermere".to_owned(), team: 0, ai: String::new() }],
        object: Vec::new(), trigger: Vec::new(), paint: Vec::new(),
    }
}

#[rustfmt::skip]
fn empty_data() -> GameData {
    GameData {
        defs: Vec::new(), unit_ids: Default::default(), building_ids: Default::default(),
        node_ids: Default::default(), tech_ids: Default::default(), faction_ids: Default::default(),
    }
}

#[rustfmt::skip]
pub fn make_trigger(kind: TriggerKind, seconds_text: &str, text: &str) -> ScenarioTrigger {
    let seconds = seconds_text.trim().parse::<u32>().unwrap_or(20);
    let condition = vec![ScenarioCondition::Timer { seconds }];
    let effect = match kind {
        TriggerKind::Message => {
            let trimmed = text.trim();
            let text = if trimmed.is_empty() { "Message from the editor." } else { trimmed };
            ScenarioEffect::Message { text: text.to_owned() }
        }
        TriggerKind::Timer => ScenarioEffect::Win { player: None },
    };
    ScenarioTrigger { once: true, condition, effect: vec![effect] }
}

#[rustfmt::skip]
pub fn trigger_summary(trigger: &ScenarioTrigger) -> String {
    let condition = match trigger.condition.first() {
        Some(ScenarioCondition::Timer { seconds }) => format!("timer {seconds}s"),
        Some(_) => "condition".to_owned(),
        None => "manual".to_owned(),
    };
    let effect = match trigger.effect.first() {
        Some(ScenarioEffect::Message { text }) => {
            let short: String = text.chars().take(22).collect();
            if text.chars().count() > 22 { format!("message \"{short}...\"") } else { format!("message \"{short}\"") }
        }
        Some(ScenarioEffect::Win { .. }) => "win".to_owned(),
        Some(_) => "effect".to_owned(),
        None => "no effect".to_owned(),
    };
    format!("{condition} -> {effect}")
}

#[rustfmt::skip]
pub fn scenario_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(read_dir) = std::fs::read_dir(dir) else { return Vec::new(); };
    let mut files: Vec<PathBuf> = read_dir.flatten().map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("toml")).collect();
    files.sort();
    files
}

impl EditorState {
    /// Creates a blank 64x64 grass editor with the default game data.
    #[rustfmt::skip]
    pub fn new() -> Self {
        let data = hf_data::load_default().unwrap_or_else(|_| empty_data());
        Self::from_parts(data, blank_scenario())
    }

    #[rustfmt::skip]
    fn from_parts(data: GameData, scenario: Scenario) -> Self {
        let size = scenario.size.max(1);
        let mut map = Map::new(size, size, Terrain::Grass);
        for paint in &scenario.paint {
            let tile = Tile { x: paint.tile[0], y: paint.tile[1] };
            map.set_terrain(tile, terrain_from_name(&paint.terrain));
            if let Some(elevation) = paint.elevation { map.set_elevation(tile, elevation.min(7)); }
        }
        let mut camera = Camera::new(0.0, 0.0);
        camera.focus_tile(Tile { x: size / 2, y: size / 2 });
        let mut state = Self {
            scenario, map, camera, data, mode: EditorMode::Terrain, terrain: Terrain::Grass,
            elevation_raise: true, object_kind: ObjectKind::Unit, object_index: 0, object_player: 0,
            player_id: 0, trigger_kind: TriggerKind::Message, trigger_seconds: "20".to_owned(),
            trigger_text: String::new(), focus: TriggerField::None, selected: None, load_cursor: 0,
            drag_anchor: None, status: None, minimap: None, minimap_dirty: true,
        };
        state.clamp_object_index();
        state
    }

    /// Demo state for `--demo editor`: painted terrain, objects, triggers and a palette.
    #[rustfmt::skip]
    pub fn demo() -> Self {
        let mut state = Self::new();
        for x in 6..=57u16 { for y in [29u16, 30u16] { paint_brush(&mut state.map, Tile { x, y }, 0, Terrain::Dirt, None); } }
        let (pond, hill) = (Tile { x: 44, y: 24 }, Tile { x: 18, y: 20 });
        paint_brush(&mut state.map, pond, 4, Terrain::Sand, None); paint_brush(&mut state.map, pond, 3, Terrain::Shallows, None);
        paint_brush(&mut state.map, pond, 2, Terrain::DeepWater, None);
        paint_brush(&mut state.map, hill, 4, Terrain::Snow, Some(3)); paint_brush(&mut state.map, hill, 2, Terrain::Cliff, Some(6));
        paint_brush(&mut state.map, Tile { x: 28, y: 36 }, 2, Terrain::Sand, Some(1));
        paint_brush(&mut state.map, Tile { x: 23, y: 29 }, 2, Terrain::Dirt, None);
        let objects: [(&str, &str, u8, [u16; 2]); 9] = [
            ("building", "hall", 0, [23, 27]), ("building", "cottage", 0, [28, 31]), ("unit", "settler", 0, [22, 32]),
            ("unit", "levy", 1, [50, 26]), ("unit", "bowman", 1, [52, 28]), ("node", "tree", 255, [38, 34]),
            ("node", "gold", 255, [14, 24]), ("node", "berry_bush", 255, [33, 37]), ("unit", "settler", 0, [25, 33]),
        ];
        for (kind, def, player, tile) in objects {
            state.scenario.object.push(ScenarioObject { kind: kind.to_owned(), def: def.to_owned(), player, tile });
        }
        state.scenario.trigger.push(make_trigger(TriggerKind::Message, "5", "Welcome to the Aldermere frontier. Raise a hall and gather timber before dusk."));
        state.scenario.trigger.push(make_trigger(TriggerKind::Timer, "120", ""));
        state.terrain = Terrain::Dirt;
        state.trigger_text = "Hold the ford until reinforcements arrive.".to_owned();
        state.camera.focus_tile(Tile { x: 33, y: 30 });
        state.camera.zoom = 0.85;
        state.rebuild_paint();
        state.status = Some("Demo scenario: paint, place objects, then Test Play.".to_owned());
        state
    }

    /// Rebuilds the editor from a scenario, applying its paint rows to a fresh map.
    pub fn from_scenario(scenario: Scenario) -> Self {
        let data = hf_data::load_default().unwrap_or_else(|_| empty_data());
        Self::from_parts(data, scenario)
    }

    /// Loads and validates an editor scenario from disk.
    pub fn load(path: &Path) -> Result<Self, String> {
        let data = hf_data::load_default().map_err(|error| error.to_string())?;
        let scenario = hf_data::scenario::load_scenario_file(path, &data)
            .map_err(|error| error.to_string())?;
        Ok(Self::from_parts(data, scenario))
    }

    /// Replaces `scenario.paint` with one row per non-grass or raised tile of the map.
    #[rustfmt::skip]
    pub fn rebuild_paint(&mut self) {
        let mut paint = Vec::new();
        for y in 0..self.map.height() {
            for x in 0..self.map.width() {
                let tile = Tile { x, y };
                let Some(terrain) = self.map.terrain(tile) else { continue; };
                let elevation = self.map.elevation(tile).unwrap_or(0);
                if terrain != Terrain::Grass || elevation > 0 {
                    paint.push(ScenarioPaint { tile: [x, y], terrain: terrain_name(terrain).to_owned(), elevation: (elevation > 0).then_some(elevation) });
                }
            }
        }
        self.scenario.size = self.map.width();
        self.scenario.paint = paint;
    }

    /// Builds the scenario passed to Test Play, syncing live map paint edits first.
    pub fn test_play_scenario(&mut self) -> Scenario {
        self.rebuild_paint();
        self.scenario.clone()
    }

    /// Saves to `assets/scenarios/editor_<n>.toml` (lowest free `n >= 1`).
    #[rustfmt::skip]
    pub fn save(&mut self) -> Option<String> {
        self.rebuild_paint();
        let dir = Path::new(SCENARIO_DIR);
        if let Err(error) = std::fs::create_dir_all(dir) { self.status = Some(format!("Save failed: {error}")); return None; }
        let mut n = 1u32;
        while dir.join(format!("editor_{n}.toml")).exists() { n += 1; }
        self.scenario.id = format!("editor_{n}");
        if let Err(error) = validate_scenario(&self.scenario, &self.data) { self.status = Some(format!("Invalid scenario: {error}")); return None; }
        let path = dir.join(format!("{}.toml", self.scenario.id));
        if let Err(error) = write_scenario(&path, &self.scenario) { self.status = Some(format!("Save failed: {error}")); return None; }
        let shown = path.display().to_string();
        self.status = Some(format!("Saved {shown}"));
        Some(shown)
    }

    /// Loads the next `*.toml` file in `assets/scenarios`, cycling through the list.
    #[rustfmt::skip]
    pub fn load_next(&mut self) {
        let files = scenario_files(Path::new(SCENARIO_DIR));
        if files.is_empty() { self.status = Some("No scenario files in assets/scenarios".to_owned()); return; }
        let index = self.load_cursor % files.len();
        self.load_cursor = index + 1;
        let path = &files[index];
        match Self::load(path) {
            Ok(loaded) => { let cursor = self.load_cursor; *self = loaded; self.load_cursor = cursor; self.status = Some(format!("Loaded {}", path.display())); }
            Err(error) => self.status = Some(format!("Load failed: {error}")),
        }
    }

    /// Object definition keys available for the current [`ObjectKind`].
    #[rustfmt::skip]
    pub fn object_keys(&self) -> Vec<String> {
        match self.object_kind {
            ObjectKind::Unit => self.data.unit_ids.keys().cloned().collect(),
            ObjectKind::Building => self.data.building_ids.keys().cloned().collect(),
            ObjectKind::Node => self.data.node_ids.keys().cloned().collect(),
        }
    }

    /// Scenario object kind string of the current Objects mode selection.
    pub fn object_kind_name(&self) -> &'static str {
        match self.object_kind {
            ObjectKind::Unit => "unit",
            ObjectKind::Building => "building",
            ObjectKind::Node => "node",
        }
    }

    /// Currently selected object definition key, if the data has any.
    pub fn current_object_key(&self) -> Option<String> {
        let keys = self.object_keys();
        if keys.is_empty() {
            None
        } else {
            keys.get(self.object_index % keys.len()).cloned()
        }
    }

    /// Wraps `object_index` into the available keys (or 0 when there are none).
    pub fn clamp_object_index(&mut self) {
        let count = self.object_keys().len();
        self.object_index = if count == 0 {
            0
        } else {
            self.object_index % count
        };
    }

    /// Places the selected object at `tile`; nodes always use player 255.
    #[rustfmt::skip]
    pub fn place_object(&mut self, tile: Tile) {
        if !self.map.in_bounds(tile) { return; }
        let Some(def) = self.current_object_key() else { self.status = Some("No object definitions in game data".to_owned()); return; };
        let kind = self.object_kind_name();
        let player = if self.object_kind == ObjectKind::Node { 255 } else { self.object_player };
        self.scenario.object.push(ScenarioObject { kind: kind.to_owned(), def: def.clone(), player, tile: [tile.x, tile.y] });
        self.status = Some(format!("Placed {kind} '{def}' at {},{}", tile.x, tile.y));
    }

    /// Removes the last placed object on `tile`; returns whether one was removed.
    #[rustfmt::skip]
    pub fn clear_object_at(&mut self, tile: Tile) -> bool {
        let Some(index) = self.scenario.object.iter().rposition(|object| object.tile == [tile.x, tile.y]) else { return false; };
        let removed = self.scenario.object.remove(index);
        self.status = Some(format!("Removed {} '{}' at {},{}", removed.kind, removed.def, tile.x, tile.y));
        true
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn draw_and_input(state: &mut EditorState, vp: (f32, f32)) -> EditorAction {
    support::draw_and_input(state, vp)
}
