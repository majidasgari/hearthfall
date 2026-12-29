//! Faction definitions and the raw TOML shapes they are parsed from.

use std::collections::{BTreeMap, BTreeSet};

use hf_core::DefId;
use serde::{Deserialize, Serialize};

use crate::defs_building::RawBuilding;
use crate::defs_node::RawNode;
use crate::defs_tech::{Effect, RawEffect, RawTech, convert_effects};
use crate::defs_unit::RawUnit;
use crate::error::LoadError;
use crate::load::{Def, FACTION_FILE, GameData, resolve};
use crate::validate_tech::{Kind, Report, check_effects};

/// One loaded faction definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionDef {
    pub def_id: DefId,
    pub key: String,
    pub name: String,
    pub unit: DefId,
    pub unit_upgrade: DefId,
    pub tech_3: DefId,
    pub tech_4: DefId,
    pub effects: Vec<Effect>,
    pub team_effects: Vec<Effect>,
}

impl GameData {
    pub fn faction(&self, id: DefId) -> Option<&FactionDef> {
        match self.def(id)? {
            Def::Faction(faction) => Some(faction),
            Def::Unit(_) | Def::Building(_) | Def::Node(_) | Def::Tech(_) => None,
        }
    }

    pub fn faction_key(&self, key: &str) -> Option<DefId> {
        self.faction_ids.get(key).copied()
    }

    pub fn factions(&self) -> impl Iterator<Item = &FactionDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Faction(faction) => Some(faction),
            Def::Unit(_) | Def::Building(_) | Def::Node(_) | Def::Tech(_) => None,
        })
    }

    pub fn faction_count(&self) -> usize {
        self.faction_ids.len()
    }
}

/// Top-level `factions.toml` wrapper.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactionsFile {
    #[serde(default)]
    pub faction: Vec<RawFaction>,
}

/// Raw `[[faction]]` table, validated before conversion.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawFaction {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub unit_upgrade: String,
    pub tech_3: String,
    pub tech_4: String,
    #[serde(default)]
    pub effects: Vec<RawEffect>,
    #[serde(default)]
    pub team_effects: Vec<RawEffect>,
}

/// Converts a validated raw faction into its loaded form.
pub(crate) fn convert_faction(
    raw: RawFaction,
    def_id: DefId,
    unit_ids: &BTreeMap<String, DefId>,
    tech_ids: &BTreeMap<String, DefId>,
) -> Result<FactionDef, LoadError> {
    let id = raw.id.as_str();
    let unit = resolve(unit_ids, &raw.unit, "unit", "faction", id, FACTION_FILE)?;
    let unit_upgrade = resolve(
        unit_ids,
        &raw.unit_upgrade,
        "unit_upgrade",
        "faction",
        id,
        FACTION_FILE,
    )?;
    let tech_3 = resolve(tech_ids, &raw.tech_3, "tech_3", "faction", id, FACTION_FILE)?;
    let tech_4 = resolve(tech_ids, &raw.tech_4, "tech_4", "faction", id, FACTION_FILE)?;
    let effects = convert_effects(raw.effects, "faction", id, FACTION_FILE)?;
    let team_effects = convert_effects(raw.team_effects, "faction", id, FACTION_FILE)?;
    Ok(FactionDef {
        def_id,
        key: raw.id,
        name: raw.name,
        unit,
        unit_upgrade,
        tech_3,
        tech_4,
        effects,
        team_effects,
    })
}

pub(crate) fn validate_factions(
    factions: &[RawFaction],
    units: &[RawUnit],
    buildings: &[RawBuilding],
    nodes: &[RawNode],
    techs: &[RawTech],
    report: &mut Report,
) {
    let kind = Kind::Faction;
    let mut unit_map: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, unit) in units.iter().enumerate() {
        unit_map.entry(unit.id.as_str()).or_insert(index);
    }
    let mut building_map: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, building) in buildings.iter().enumerate() {
        building_map.entry(building.id.as_str()).or_insert(index);
    }
    let mut tech_map: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, tech) in techs.iter().enumerate() {
        tech_map.entry(tech.id.as_str()).or_insert(index);
    }
    let node_ids: BTreeSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    for faction in factions {
        let id = faction.id.as_str();
        if id.is_empty() {
            report.push(kind, id, "id must not be empty");
        } else if !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            report.push(kind, id, "id must match [a-z0-9_]+");
        }
        if !seen.insert(id) {
            report.push(kind, id, "duplicate id");
        }
        if unit_map.contains_key(id)
            || building_map.contains_key(id)
            || tech_map.contains_key(id)
            || node_ids.contains(id)
        {
            report.push(kind, id, "id already used by another table");
        }
        if faction.name.trim().is_empty() {
            report.push(kind, id, "name must not be empty");
        }
        check_faction_unit(faction, units, &unit_map, report);
        check_faction_tech(report, id, "tech_3", &faction.tech_3, 3, techs, &tech_map);
        check_faction_tech(report, id, "tech_4", &faction.tech_4, 4, techs, &tech_map);
        check_effects(
            report,
            kind,
            id,
            &faction.effects,
            &node_ids,
            &unit_map,
            &building_map,
        );
        check_effects(
            report,
            kind,
            id,
            &faction.team_effects,
            &node_ids,
            &unit_map,
            &building_map,
        );
    }
}

fn check_faction_unit(
    faction: &RawFaction,
    units: &[RawUnit],
    unit_map: &BTreeMap<&str, usize>,
    report: &mut Report,
) {
    let kind = Kind::Faction;
    let id = faction.id.as_str();
    let base = unit_map.get(faction.unit.as_str()).copied();
    match base {
        None => report.push(
            kind,
            id,
            format_args!("unit unknown unit \"{}\"", faction.unit),
        ),
        Some(index) => {
            if units[index].from.as_deref() != Some("keep") {
                report.push(
                    kind,
                    id,
                    format_args!("unit \"{}\" must be trained at keep", faction.unit),
                );
            }
        }
    }
    match unit_map.get(faction.unit_upgrade.as_str()).copied() {
        None => report.push(
            kind,
            id,
            format_args!("unit_upgrade unknown unit \"{}\"", faction.unit_upgrade),
        ),
        Some(index) => {
            if let Some(base_index) = base
                && units[index].line != units[base_index].line
            {
                report.push(
                    kind,
                    id,
                    format_args!(
                        "unit_upgrade \"{}\" has a different line",
                        faction.unit_upgrade
                    ),
                );
            }
        }
    }
}

fn check_faction_tech(
    report: &mut Report,
    id: &str,
    field: &str,
    key: &str,
    era: i64,
    techs: &[RawTech],
    tech_map: &BTreeMap<&str, usize>,
) {
    let kind = Kind::Faction;
    match tech_map.get(key).copied() {
        None => report.push(kind, id, format_args!("{field} unknown tech \"{key}\"")),
        Some(index) => {
            let tech = &techs[index];
            if tech.building != "keep" {
                report.push(
                    kind,
                    id,
                    format_args!("{field} \"{key}\" must have building \"keep\""),
                );
            }
            if tech.era != era {
                report.push(
                    kind,
                    id,
                    format_args!("{field} \"{key}\" must be era {era}"),
                );
            }
        }
    }
}
