//! Loading, assembling and querying the unit and building tables.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use hf_core::{DefId, RES_SCALE, Resource, TICK_MS, TICKS_PER_SECOND};
use serde::{Deserialize, Serialize};

use crate::defs_building::{BuildingDef, BuildingsFile, RawBuilding};
use crate::defs_unit::{Bonus, Cost, RawCost, RawUnit, UnitDef, UnitsFile};
use crate::validate;

const UNITS_FILE: &str = "units.toml";
const BUILDINGS_FILE: &str = "buildings.toml";

macro_rules! load_error {
    ($file:expr, $($arg:tt)*) => {
        LoadError::new($file, format!($($arg)*))
    };
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Def {
    Unit(UnitDef),
    Building(BuildingDef),
}

/// All loaded definitions, addressed by [`DefId`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameData {
    pub defs: Vec<Def>,
    pub unit_ids: BTreeMap<String, DefId>,
    pub building_ids: BTreeMap<String, DefId>,
}

impl GameData {
    pub fn def(&self, id: DefId) -> Option<&Def> {
        self.defs.get(usize::from(id.0))
    }

    pub fn unit(&self, id: DefId) -> Option<&UnitDef> {
        match self.def(id)? {
            Def::Unit(unit) => Some(unit),
            Def::Building(_) => None,
        }
    }

    pub fn building(&self, id: DefId) -> Option<&BuildingDef> {
        match self.def(id)? {
            Def::Unit(_) => None,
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
            Def::Building(_) => None,
        })
    }

    pub fn buildings(&self) -> impl Iterator<Item = &BuildingDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Unit(_) => None,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub file: String,
    pub messages: Vec<String>,
}

impl LoadError {
    fn new(file: &str, message: String) -> Self {
        Self {
            file: file.to_owned(),
            messages: vec![message],
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.messages.join("; "))
    }
}

impl std::error::Error for LoadError {}

/// Loads the definitions embedded from `assets/data`.
pub fn load_default() -> Result<GameData, LoadError> {
    load_from_str(
        include_str!("../../../assets/data/units.toml"),
        include_str!("../../../assets/data/buildings.toml"),
    )
}

pub fn load_from_dir(dir: &Path) -> Result<GameData, LoadError> {
    let units = read_toml(dir, UNITS_FILE)?;
    let buildings = read_toml(dir, BUILDINGS_FILE)?;
    load_from_str(&units, &buildings)
}

fn read_toml(dir: &Path, file: &str) -> Result<String, LoadError> {
    let path = dir.join(file);
    fs::read_to_string(&path)
        .map_err(|error| load_error!(file, "failed to read {}: {error}", path.display()))
}

pub fn load_from_str(units_toml: &str, buildings_toml: &str) -> Result<GameData, LoadError> {
    let mut units: UnitsFile = parse_toml(units_toml, UNITS_FILE)?;
    let buildings: BuildingsFile = parse_toml(buildings_toml, BUILDINGS_FILE)?;
    for unit in &mut units.unit {
        if unit.from.as_deref() == Some("") {
            unit.from = None;
        }
        if unit.upgrades_to.as_deref() == Some("") {
            unit.upgrades_to = None;
        }
    }

    let report = validate::validate(&units.unit, &buildings.building);
    if !report.is_empty() {
        let file = report.file_label();
        let messages = report.messages();
        return Err(LoadError {
            file: file.to_owned(),
            messages,
        });
    }
    assemble(units.unit, buildings.building)
}

fn parse_toml<'de, T: Deserialize<'de>>(text: &'de str, file: &str) -> Result<T, LoadError> {
    toml::from_str(text).map_err(|error| LoadError::new(file, error.to_string()))
}

fn assemble(units: Vec<RawUnit>, buildings: Vec<RawBuilding>) -> Result<GameData, LoadError> {
    let unit_count = units.len();
    let mut unit_ids = BTreeMap::new();
    let mut building_ids = BTreeMap::new();
    for (index, unit) in units.iter().enumerate() {
        unit_ids.insert(unit.id.clone(), def_id(index, UNITS_FILE)?);
    }
    for (index, building) in buildings.iter().enumerate() {
        building_ids.insert(
            building.id.clone(),
            def_id(unit_count + index, BUILDINGS_FILE)?,
        );
    }

    let mut defs = Vec::with_capacity(units.len() + buildings.len());
    for (index, unit) in units.into_iter().enumerate() {
        let def = convert_unit(unit, def_id(index, UNITS_FILE)?, &unit_ids, &building_ids)?;
        defs.push(Def::Unit(def));
    }
    for (index, building) in buildings.into_iter().enumerate() {
        let def = convert_building(
            building,
            def_id(unit_count + index, BUILDINGS_FILE)?,
            &unit_ids,
            &building_ids,
        )?;
        defs.push(Def::Building(def));
    }
    Ok(GameData {
        defs,
        unit_ids,
        building_ids,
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
    })
}

fn convert_building(
    raw: RawBuilding,
    def_id: DefId,
    unit_ids: &BTreeMap<String, DefId>,
    building_ids: &BTreeMap<String, DefId>,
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
                load_error!(
                    BUILDINGS_FILE,
                    "building \"{id}\": dropoff unknown resource \"{key}\""
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let needs = raw
        .needs
        .iter()
        .map(|key| resolve(building_ids, key, "needs", "building", id, BUILDINGS_FILE))
        .collect::<Result<Vec<_>, _>>()?;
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
    })
}

fn scaled_cost(raw: &RawCost, owner: &str, id: &str, file: &str) -> Result<Cost, LoadError> {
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

fn secs_to_ticks(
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

fn to_reload_ticks(value: i64, owner: &str, id: &str, file: &str) -> Result<u32, LoadError> {
    u32::try_from(value / i64::from(TICK_MS))
        .map_err(|_| load_error!(file, "{owner} \"{id}\": reload_ms {value} is too large"))
}

fn resolve(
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
mod tests {
    use super::load_from_str;

    const UNITS: &str = "[[unit]]\nid = \"x\"\nname = \"X\"\nera = 1\ncost = { food = 1 }\nhp = 10\nattack = 0\narmor_melee = 0\narmor_pierce = 0\nrange = 0\nreload_ms = 0\nspeed = 100\nline = \"x\"\nsight = 1\n";
    const BUILDINGS: &str = "[[building]]\nid = \"b\"\nname = \"B\"\nera = 1\nbuild_s = 20\nhp = 100\nw = 1\nh = 1\nsight = 1\n";

    #[test]
    fn syntax_errors_include_file_and_line() {
        let error = load_from_str("[[unit]\n", BUILDINGS).unwrap_err();
        assert_eq!(error.file, "units.toml");
        assert!(error.to_string().contains("line"), "{error}");
        let error = load_from_str(UNITS, "[[building]\n").unwrap_err();
        assert_eq!(error.file, "buildings.toml");
        assert!(error.to_string().contains("line"), "{error}");
    }

    #[test]
    fn defaults_and_empty_strings() {
        let units = UNITS.replace("sight = 1", "from = \"\"\nupgrades_to = \"\"\nsight = 1");
        let data = load_from_str(&units, BUILDINGS).unwrap();
        let unit = data.unit(data.unit_key("x").unwrap()).unwrap();
        assert_eq!(
            (unit.accuracy_permille, unit.carry, unit.min_range),
            (1000, 10, 0)
        );
        assert_eq!((unit.from, unit.upgrades_to), (None, None));
    }
}
