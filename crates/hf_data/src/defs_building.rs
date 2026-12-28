//! Building definitions and the raw TOML shapes they are parsed from.

use hf_core::{DefId, Resource};
use serde::{Deserialize, Serialize};

use crate::defs_unit::{Cost, RawCost};

/// One loaded building definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingDef {
    pub def_id: DefId,
    pub key: String,
    pub name: String,
    pub era: u8,
    pub cost: Cost,
    pub build_ticks: u32,
    pub hp: i32,
    pub w: u8,
    pub h: u8,
    pub trains: Vec<DefId>,
    pub dropoff: Vec<Resource>,
    pub pop: u16,
    pub garrison: u16,
    pub attack: i32,
    pub range: u8,
    pub reload_ticks: u32,
    pub sight: u8,
    pub needs: Vec<DefId>,
    pub special: Vec<String>,
}

/// Top-level `buildings.toml` wrapper.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BuildingsFile {
    #[serde(default)]
    pub building: Vec<RawBuilding>,
}

/// Raw `[[building]]` table, validated before conversion.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBuilding {
    pub id: String,
    pub name: String,
    pub era: i64,
    #[serde(default)]
    pub cost: RawCost,
    pub build_s: i64,
    pub hp: i32,
    pub w: i64,
    pub h: i64,
    #[serde(default)]
    pub trains: Vec<String>,
    #[serde(default)]
    pub dropoff: Vec<String>,
    #[serde(default)]
    pub pop: u16,
    #[serde(default)]
    pub garrison: u16,
    #[serde(default)]
    pub attack: i32,
    #[serde(default)]
    pub range: i64,
    #[serde(default)]
    pub reload_ms: i64,
    pub sight: u8,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub special: Vec<String>,
}
