//! Scenario data format (phase 22, M21): TOML structs, loading and validation.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::LoadError;
use crate::load::GameData;

fn default_once() -> bool {
    true
}

/// One playable scenario.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub briefing: String,
    pub size: u16,
    pub seed: u64,
    #[serde(default)]
    pub player: Vec<ScenarioPlayer>,
    #[serde(default)]
    pub object: Vec<ScenarioObject>,
    #[serde(default)]
    pub trigger: Vec<ScenarioTrigger>,
    #[serde(default)]
    pub paint: Vec<ScenarioPaint>,
}

/// A player slot row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioPlayer {
    pub slot: u8,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub team: u8,
    #[serde(default)]
    pub ai: String,
}

/// A placed unit, building, node or relic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioObject {
    pub kind: String,
    #[serde(default)]
    pub def: String,
    #[serde(default)]
    pub player: u8,
    pub tile: [u16; 2],
}

/// A terrain/elevation paint row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioPaint {
    pub tile: [u16; 2],
    pub terrain: String,
    #[serde(default)]
    pub elevation: Option<u8>,
}

/// One trigger with AND conditions and ordered effects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioTrigger {
    #[serde(default = "default_once")]
    pub once: bool,
    #[serde(default)]
    pub condition: Vec<ScenarioCondition>,
    #[serde(default)]
    pub effect: Vec<ScenarioEffect>,
}

/// Trigger conditions in scenario TOML.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScenarioCondition {
    Timer {
        seconds: u32,
    },
    ObjectDestroyed {
        def: String,
        player: Option<u8>,
    },
    UnitsInArea {
        player: u8,
        tile: [u16; 2],
        radius: u16,
        count: u16,
    },
    Resources {
        player: u8,
        res: String,
        amount: i64,
    },
    Research {
        player: u8,
        tech: String,
    },
    Flag {
        id: u16,
    },
    BuildingComplete {
        def: String,
        player: u8,
    },
    Relics {
        player: u8,
        count: u8,
    },
}

/// Trigger effects in scenario TOML.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScenarioEffect {
    Message {
        text: String,
    },
    Spawn {
        def: String,
        player: u8,
        tile: [u16; 2],
        count: u16,
    },
    GiveResources {
        player: u8,
        res: String,
        amount: i64,
    },
    ChangeDiplomacy {
        a: u8,
        b: u8,
        relation: String,
    },
    MoveCamera {
        tile: [u16; 2],
    },
    Win {
        player: Option<u8>,
    },
    Lose {
        player: u8,
    },
    SetFlag {
        id: u16,
    },
}

/// Parses a scenario without key validation.
pub fn parse_scenario_str(text: &str) -> Result<Scenario, LoadError> {
    toml::from_str(text).map_err(|error| LoadError {
        file: "scenario".to_owned(),
        messages: vec![error.to_string()],
    })
}

/// Serializes a scenario to TOML.
pub fn scenario_to_toml(scenario: &Scenario) -> Result<String, LoadError> {
    toml::to_string(scenario).map_err(|error| LoadError {
        file: "scenario".to_owned(),
        messages: vec![error.to_string()],
    })
}

/// Reads a scenario file without key validation.
pub fn read_scenario(path: &Path) -> Result<Scenario, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|error| LoadError {
        file: path.display().to_string(),
        messages: vec![format!("failed to read scenario: {error}")],
    })?;
    parse_scenario_str(&text)
}

/// Writes a scenario file as TOML.
pub fn write_scenario(path: &Path, scenario: &Scenario) -> Result<(), LoadError> {
    let text = scenario_to_toml(scenario)?;
    std::fs::write(path, text).map_err(|error| LoadError {
        file: path.display().to_string(),
        messages: vec![format!("failed to write scenario: {error}")],
    })
}

pub(crate) const PLAYER_SLOTS: u8 = 8;

#[path = "scenario_validate.rs"]
mod validate_impl;

pub use validate_impl::validate_scenario;

/// Reads, parses and validates a scenario against `data`.
pub fn load_scenario_file(path: &Path, data: &GameData) -> Result<Scenario, LoadError> {
    let scenario = read_scenario(path)?;
    validate_scenario(&scenario, data)?;
    Ok(scenario)
}
