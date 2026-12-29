//! Loading and assembling the unit, building, node and technology tables.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use hf_core::{DefId, RES_SCALE, TICK_MS, TICKS_PER_SECOND};
use serde::{Deserialize, Serialize};

use crate::defs_building::{BuildingDef, BuildingsFile, RawBuilding, convert_building};
use crate::defs_faction::{FactionDef, FactionsFile, RawFaction, convert_faction};
use crate::defs_node::{NodeDef, RawNode, ResourcesFile, convert_node};
use crate::defs_tech::{RawTech, TechDef, TechsFile, convert_tech};
use crate::defs_unit::{Bonus, Cost, RawCost, RawUnit, UnitDef, UnitsFile};
use crate::error::LoadError;
use crate::validate;

pub(crate) const UNITS_FILE: &str = "units.toml";
pub(crate) const BUILDINGS_FILE: &str = "buildings.toml";
pub(crate) const RESOURCES_FILE: &str = "resources.toml";
pub(crate) const TECHS_FILE: &str = "techs.toml";
pub(crate) const FACTION_FILE: &str = "factions.toml";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Def {
    Unit(UnitDef),
    Building(BuildingDef),
    Node(NodeDef),
    Tech(TechDef),
    Faction(FactionDef),
}
/// All loaded definitions, addressed by [`DefId`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameData {
    pub defs: Vec<Def>,
    pub unit_ids: BTreeMap<String, DefId>,
    pub building_ids: BTreeMap<String, DefId>,
    pub node_ids: BTreeMap<String, DefId>,
    pub tech_ids: BTreeMap<String, DefId>,
    pub faction_ids: BTreeMap<String, DefId>,
}
impl GameData {
    pub fn def(&self, id: DefId) -> Option<&Def> {
        self.defs.get(usize::from(id.0))
    }

    pub fn unit(&self, id: DefId) -> Option<&UnitDef> {
        match self.def(id)? {
            Def::Unit(unit) => Some(unit),
            Def::Building(_) | Def::Node(_) | Def::Tech(_) | Def::Faction(_) => None,
        }
    }

    pub fn building(&self, id: DefId) -> Option<&BuildingDef> {
        match self.def(id)? {
            Def::Unit(_) | Def::Node(_) | Def::Tech(_) | Def::Faction(_) => None,
            Def::Building(building) => Some(building),
        }
    }

    pub fn unit_key(&self, key: &str) -> Option<DefId> {
        self.unit_ids.get(key).copied()
    }

    pub fn building_key(&self, key: &str) -> Option<DefId> {
        self.building_ids.get(key).copied()
    }

    pub fn units(&self) -> impl Iterator<Item = &UnitDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Unit(unit) => Some(unit),
            Def::Building(_) | Def::Node(_) | Def::Tech(_) | Def::Faction(_) => None,
        })
    }

    pub fn buildings(&self) -> impl Iterator<Item = &BuildingDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Unit(_) | Def::Node(_) | Def::Tech(_) | Def::Faction(_) => None,
            Def::Building(building) => Some(building),
        })
    }

    pub fn unit_count(&self) -> usize {
        self.unit_ids.len()
    }

    pub fn building_count(&self) -> usize {
        self.building_ids.len()
    }
}
/// Loads the definitions embedded from `assets/data`.
pub fn load_default() -> Result<GameData, LoadError> {
    load_from_str(
        include_str!("../../../assets/data/units.toml"),
        include_str!("../../../assets/data/buildings.toml"),
        include_str!("../../../assets/data/resources.toml"),
        include_str!("../../../assets/data/techs.toml"),
        include_str!("../../../assets/data/factions.toml"),
    )
}
pub fn load_from_dir(dir: &Path) -> Result<GameData, LoadError> {
    let units = read_toml(dir, UNITS_FILE)?;
    let buildings = read_toml(dir, BUILDINGS_FILE)?;
    let resources = read_toml(dir, RESOURCES_FILE)?;
    let techs = read_toml(dir, TECHS_FILE)?;
    let factions = read_toml(dir, FACTION_FILE)?;
    load_from_str(&units, &buildings, &resources, &techs, &factions)
}
fn read_toml(dir: &Path, file: &str) -> Result<String, LoadError> {
    let path = dir.join(file);
    fs::read_to_string(&path)
        .map_err(|error| load_error!(file, "failed to read {}: {error}", path.display()))
}
pub fn load_from_str(
    units_toml: &str,
    buildings_toml: &str,
    resources_toml: &str,
    techs_toml: &str,
    factions_toml: &str,
) -> Result<GameData, LoadError> {
    let mut units: UnitsFile = parse_toml(units_toml, UNITS_FILE)?;
    let mut buildings: BuildingsFile = parse_toml(buildings_toml, BUILDINGS_FILE)?;
    let resources: ResourcesFile = parse_toml(resources_toml, RESOURCES_FILE)?;
    let techs: TechsFile = parse_toml(techs_toml, TECHS_FILE)?;
    let factions: FactionsFile = parse_toml(factions_toml, FACTION_FILE)?;
    for unit in &mut units.unit {
        if unit.from.as_deref() == Some("") {
            unit.from = None;
        }
        if unit.upgrades_to.as_deref() == Some("") {
            unit.upgrades_to = None;
        }
        if unit.requires_tech.as_deref() == Some("") {
            unit.requires_tech = None;
        }
    }
    for building in &mut buildings.building {
        if building.requires_tech.as_deref() == Some("") {
            building.requires_tech = None;
        }
    }

    let report = validate::validate(
        &units.unit,
        &buildings.building,
        &resources.node,
        &techs.tech,
        &factions.faction,
    );
    if !report.is_empty() {
        let file = report.file_label();
        let messages = report.messages();
        return Err(LoadError { file, messages });
    }
    assemble(
        units.unit,
        buildings.building,
        resources.node,
        techs.tech,
        factions.faction,
    )
}
fn parse_toml<'de, T: Deserialize<'de>>(text: &'de str, file: &str) -> Result<T, LoadError> {
    toml::from_str(text).map_err(|error| LoadError::new(file, error.to_string()))
}
fn assemble(
    units: Vec<RawUnit>,
    buildings: Vec<RawBuilding>,
    nodes: Vec<RawNode>,
    techs: Vec<RawTech>,
    factions: Vec<RawFaction>,
) -> Result<GameData, LoadError> {
    let unit_count = units.len();
    let building_count = buildings.len();
    let node_offset = unit_count + building_count;
    let tech_offset = node_offset + nodes.len();
    let faction_offset = tech_offset + techs.len();
    let mut unit_ids = BTreeMap::new();
    let mut building_ids = BTreeMap::new();
    let mut node_ids = BTreeMap::new();
    let mut tech_ids = BTreeMap::new();
    let mut faction_ids = BTreeMap::new();
    for (index, unit) in units.iter().enumerate() {
        unit_ids.insert(unit.id.clone(), def_id(index, UNITS_FILE)?);
    }
    for (index, building) in buildings.iter().enumerate() {
        building_ids.insert(
            building.id.clone(),
            def_id(unit_count + index, BUILDINGS_FILE)?,
        );
    }
    for (index, node) in nodes.iter().enumerate() {
        node_ids.insert(
            node.id.clone(),
            def_id(node_offset + index, RESOURCES_FILE)?,
        );
    }
    for (index, tech) in techs.iter().enumerate() {
        tech_ids.insert(tech.id.clone(), def_id(tech_offset + index, TECHS_FILE)?);
    }
    for (index, faction) in factions.iter().enumerate() {
        faction_ids.insert(
            faction.id.clone(),
            def_id(faction_offset + index, FACTION_FILE)?,
        );
    }

    let mut defs = Vec::with_capacity(
        units.len() + buildings.len() + nodes.len() + techs.len() + factions.len(),
    );
    for (index, unit) in units.into_iter().enumerate() {
        let def = convert_unit(
            unit,
            def_id(index, UNITS_FILE)?,
            &unit_ids,
            &building_ids,
            &tech_ids,
        )?;
        defs.push(Def::Unit(def));
    }
    for (index, building) in buildings.into_iter().enumerate() {
        let def = convert_building(
            building,
            def_id(unit_count + index, BUILDINGS_FILE)?,
            &unit_ids,
            &building_ids,
            &tech_ids,
        )?;
        defs.push(Def::Building(def));
    }
    for (index, node) in nodes.into_iter().enumerate() {
        let def = convert_node(node, def_id(node_offset + index, RESOURCES_FILE)?)?;
        defs.push(Def::Node(def));
    }
    for (index, tech) in techs.into_iter().enumerate() {
        let def = convert_tech(
            tech,
            def_id(tech_offset + index, TECHS_FILE)?,
            &building_ids,
            &tech_ids,
        )?;
        defs.push(Def::Tech(def));
    }
    for (index, faction) in factions.into_iter().enumerate() {
        let def = convert_faction(
            faction,
            def_id(faction_offset + index, FACTION_FILE)?,
            &unit_ids,
            &tech_ids,
        )?;
        defs.push(Def::Faction(def));
    }
    Ok(GameData {
        defs,
        unit_ids,
        building_ids,
        node_ids,
        tech_ids,
        faction_ids,
    })
}
fn def_id(index: usize, file: &str) -> Result<DefId, LoadError> {
    u16::try_from(index)
        .map(DefId)
        .map_err(|_| load_error!(file, "too many definitions (index {index})"))
}
fn convert_unit(
    raw: RawUnit,
    def_id: DefId,
    unit_ids: &BTreeMap<String, DefId>,
    building_ids: &BTreeMap<String, DefId>,
    tech_ids: &BTreeMap<String, DefId>,
) -> Result<UnitDef, LoadError> {
    let id = raw.id.as_str();
    let cost = scaled_cost(&raw.cost, "unit", id, UNITS_FILE)?;
    let train_ticks = match raw.train_s {
        Some(seconds) => secs_to_ticks(seconds, "train_s", "unit", id, UNITS_FILE)?,
        None => 0,
    };
    let from = match raw.from.as_deref() {
        Some(key) => Some(resolve(building_ids, key, "from", "unit", id, UNITS_FILE)?),
        None => None,
    };
    let upgrades_to = match raw.upgrades_to.as_deref() {
        Some(key) => Some(resolve(
            unit_ids,
            key,
            "upgrades_to",
            "unit",
            id,
            UNITS_FILE,
        )?),
        None => None,
    };
    let reload_ticks = to_reload_ticks(raw.reload_ms, "unit", id, UNITS_FILE)?;
    let requires_tech = match raw.requires_tech.as_deref() {
        Some(key) if !key.is_empty() => Some(resolve(
            tech_ids,
            key,
            "requires_tech",
            "unit",
            id,
            UNITS_FILE,
        )?),
        _ => None,
    };
    Ok(UnitDef {
        def_id,
        key: raw.id,
        name: raw.name,
        era: raw.era as u8,
        from,
        cost,
        train_ticks,
        hp: raw.hp,
        attack: raw.attack,
        armor_melee: raw.armor_melee,
        armor_pierce: raw.armor_pierce,
        range: raw.range as u8,
        min_range: raw.min_range as u8,
        reload_ticks,
        speed: raw.speed,
        line: raw.line,
        upgrades_to,
        tags: raw.tags,
        bonuses: raw
            .bonuses
            .into_iter()
            .map(|bonus| Bonus {
                against: bonus.against,
                amount: bonus.amount,
            })
            .collect(),
        special: raw.special,
        sight: raw.sight,
        accuracy_permille: raw.accuracy,
        carry: raw.carry,
        requires_tech,
    })
}
pub(crate) fn scaled_cost(
    raw: &RawCost,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<Cost, LoadError> {
    Ok(Cost {
        food: scale_cost(raw.food, "cost.food", owner, id, file)?,
        timber: scale_cost(raw.timber, "cost.timber", owner, id, file)?,
        gold: scale_cost(raw.gold, "cost.gold", owner, id, file)?,
        stone: scale_cost(raw.stone, "cost.stone", owner, id, file)?,
    })
}
fn scale_cost(
    value: i64,
    field: &str,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<i64, LoadError> {
    value
        .checked_mul(RES_SCALE)
        .ok_or_else(|| load_error!(file, "{owner} \"{id}\": {field} {value} is too large"))
}
pub(crate) fn secs_to_ticks(
    value: i64,
    field: &str,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<u32, LoadError> {
    let ticks = value
        .checked_mul(i64::from(TICKS_PER_SECOND))
        .and_then(|ticks| u32::try_from(ticks).ok());
    ticks.ok_or_else(|| load_error!(file, "{owner} \"{id}\": {field} {value} is too large"))
}
pub(crate) fn to_reload_ticks(
    value: i64,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<u32, LoadError> {
    u32::try_from(value / i64::from(TICK_MS))
        .map_err(|_| load_error!(file, "{owner} \"{id}\": reload_ms {value} is too large"))
}
pub(crate) fn resolve(
    map: &BTreeMap<String, DefId>,
    key: &str,
    field: &str,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<DefId, LoadError> {
    map.get(key)
        .copied()
        .ok_or_else(|| load_error!(file, "{owner} \"{id}\": {field} unknown \"{key}\""))
}
#[cfg(test)]
#[path = "load_tests.rs"]
mod tests;
