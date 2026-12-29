//! Building definitions and the raw TOML shapes they are parsed from.

use std::collections::BTreeMap;

use hf_core::{DefId, Resource};
use serde::{Deserialize, Serialize};

use crate::defs_unit::{Cost, RawCost};
use crate::error::LoadError;
use crate::load::{BUILDINGS_FILE, resolve, scaled_cost, secs_to_ticks, to_reload_ticks};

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
    pub requires_tech: Option<DefId>,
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
    #[serde(default)]
    pub requires_tech: Option<String>,
}

/// Converts a validated raw building into its loaded form.
pub(crate) fn convert_building(
    raw: RawBuilding,
    def_id: DefId,
    unit_ids: &BTreeMap<String, DefId>,
    building_ids: &BTreeMap<String, DefId>,
    tech_ids: &BTreeMap<String, DefId>,
) -> Result<BuildingDef, LoadError> {
    let id = raw.id.as_str();
    let cost = scaled_cost(&raw.cost, "building", id, BUILDINGS_FILE)?;
    let build_ticks = secs_to_ticks(raw.build_s, "build_s", "building", id, BUILDINGS_FILE)?;
    let reload_ticks = to_reload_ticks(raw.reload_ms, "building", id, BUILDINGS_FILE)?;
    let trains = raw
        .trains
        .iter()
        .map(|key| resolve(unit_ids, key, "trains", "building", id, BUILDINGS_FILE))
        .collect::<Result<Vec<_>, _>>()?;
    let dropoff = raw
        .dropoff
        .iter()
        .map(|key| {
            Resource::from_key(key).ok_or_else(|| {
                LoadError::new(
                    BUILDINGS_FILE,
                    format!("building \"{id}\": dropoff unknown resource \"{key}\""),
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let needs = raw
        .needs
        .iter()
        .map(|key| resolve(building_ids, key, "needs", "building", id, BUILDINGS_FILE))
        .collect::<Result<Vec<_>, _>>()?;
    let requires_tech = match raw.requires_tech.as_deref() {
        Some(key) if !key.is_empty() => Some(resolve(
            tech_ids,
            key,
            "requires_tech",
            "building",
            id,
            BUILDINGS_FILE,
        )?),
        _ => None,
    };
    Ok(BuildingDef {
        def_id,
        key: raw.id,
        name: raw.name,
        era: raw.era as u8,
        cost,
        build_ticks,
        hp: raw.hp,
        w: raw.w as u8,
        h: raw.h as u8,
        trains,
        dropoff,
        pop: raw.pop,
        garrison: raw.garrison,
        attack: raw.attack,
        range: raw.range as u8,
        reload_ticks,
        sight: raw.sight,
        needs,
        special: raw.special,
        requires_tech,
    })
}
