//! Validation of raw unit, building and resource-node tables.
//!
//! Every rule is checked for every entity; the report collects all messages
//! instead of stopping at the first error.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use hf_core::{RES_SCALE, TICK_MS, TICKS_PER_SECOND};

use crate::defs_building::RawBuilding;
use crate::defs_node::RawNode;
use crate::defs_unit::{RawCost, RawUnit};

const TAG_VOCABULARY: [&str; 11] = [
    "infantry", "archer", "cavalry", "siege", "ship", "cleric", "civilian", "spear", "mounted",
    "monarch", "building",
];

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Unit,
    Building,
    Node,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Unit => "unit",
            Kind::Building => "building",
            Kind::Node => "node",
        }
    }
}

macro_rules! unit_issue {
    ($report:expr, $id:expr, $($arg:tt)*) => {
        $report.push(Kind::Unit, $id, format_args!($($arg)*))
    };
}

macro_rules! building_issue {
    ($report:expr, $id:expr, $($arg:tt)*) => {
        $report.push(Kind::Building, $id, format_args!($($arg)*))
    };
}

/// Validation messages grouped by the file that owns the offending entity.
#[derive(Debug, Default)]
pub(crate) struct Report {
    pub unit_messages: Vec<String>,
    pub building_messages: Vec<String>,
    pub node_messages: Vec<String>,
}

impl Report {
    pub(crate) fn is_empty(&self) -> bool {
        self.unit_messages.is_empty()
            && self.building_messages.is_empty()
            && self.node_messages.is_empty()
    }

    pub(crate) fn file_label(&self) -> &'static str {
        match (
            self.unit_messages.is_empty(),
            self.building_messages.is_empty(),
            self.node_messages.is_empty(),
        ) {
            (false, true, true) => "units.toml",
            (true, false, true) => "buildings.toml",
            (true, true, false) => "resources.toml",
            (false, false, true) => "units.toml, buildings.toml",
            (false, true, false) => "units.toml, resources.toml",
            (true, false, false) => "buildings.toml, resources.toml",
            (false, false, false) => "units.toml, buildings.toml, resources.toml",
            (true, true, true) => "units.toml",
        }
    }

    pub(crate) fn messages(self) -> Vec<String> {
        let mut messages = self.unit_messages;
        messages.extend(self.building_messages);
        messages.extend(self.node_messages);
        messages
    }

    pub(crate) fn push(&mut self, kind: Kind, id: &str, detail: impl fmt::Display) {
        let messages = match kind {
            Kind::Unit => &mut self.unit_messages,
            Kind::Building => &mut self.building_messages,
            Kind::Node => &mut self.node_messages,
        };
        messages.push(format!("{} \"{id}\": {detail}", kind.label()));
    }
}

/// Validate raw tables. Keys are assumed to be normalized (`""` already `None`).
pub(crate) fn validate(units: &[RawUnit], buildings: &[RawBuilding], nodes: &[RawNode]) -> Report {
    let mut unit_map: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, unit) in units.iter().enumerate() {
        unit_map.entry(unit.id.as_str()).or_insert(index);
    }
    let mut building_map: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, building) in buildings.iter().enumerate() {
        building_map.entry(building.id.as_str()).or_insert(index);
    }

    let mut report = Report::default();
    validate_units(units, buildings, &unit_map, &building_map, &mut report);
    validate_buildings(units, buildings, &unit_map, &building_map, &mut report);
    crate::validate_nodes::validate_nodes(nodes, &mut report);
    report
}

fn validate_units(
    units: &[RawUnit],
    buildings: &[RawBuilding],
    unit_map: &BTreeMap<&str, usize>,
    building_map: &BTreeMap<&str, usize>,
    report: &mut Report,
) {
    let kind = Kind::Unit;
    let mut seen = BTreeSet::new();
    for unit in units {
        let id = unit.id.as_str();
        check_identity(report, kind, &mut seen, building_map, id);

        if !(1..=4).contains(&unit.era) {
            unit_issue!(report, id, "era {} out of range 1..=4", unit.era);
        }
        check_cost(report, kind, id, &unit.cost);
        if unit.hp <= 0 {
            unit_issue!(report, id, "hp {} must be > 0", unit.hp);
        }
        if unit.attack < 0 {
            unit_issue!(report, id, "attack {} must be >= 0", unit.attack);
        }
        if unit.speed <= 0 {
            unit_issue!(report, id, "speed {} must be > 0", unit.speed);
        }
        if unit.speed % 20 != 0 {
            unit_issue!(report, id, "speed {} is not a multiple of 20", unit.speed);
        }
        check_range(report, kind, id, unit.range);
        if unit.min_range < 0 {
            unit_issue!(report, id, "min_range {} must be >= 0", unit.min_range);
        }
        if unit.min_range > unit.range {
            report.push(
                kind,
                id,
                format_args!(
                    "min_range {} must be <= range {}",
                    unit.min_range, unit.range
                ),
            );
        }
        check_train_fields(report, id, unit.from.as_deref(), unit.train_s);
        check_reload(
            report,
            kind,
            id,
            unit.attack,
            unit.reload_ms,
            unit.special
                .iter()
                .any(|special| special == "self_destruct"),
        );
        if unit.line.trim().is_empty() {
            unit_issue!(report, id, "line must not be empty");
        }

        let mut seen_tags: BTreeSet<&str> = BTreeSet::new();
        for tag in &unit.tags {
            let tag = tag.as_str();
            if !TAG_VOCABULARY.contains(&tag) {
                unit_issue!(report, id, "unknown tag \"{tag}\"");
            }
            if !seen_tags.insert(tag) {
                unit_issue!(report, id, "duplicate tag \"{tag}\"");
            }
        }
        for bonus in &unit.bonuses {
            let target = bonus.against.as_str();
            if !TAG_VOCABULARY.contains(&target) {
                unit_issue!(report, id, "unknown bonus target \"{target}\"");
            }
            if bonus.amount == 0 {
                unit_issue!(report, id, "bonus against \"{target}\" has amount 0");
            }
        }

        if let Some(from) = &unit.from {
            match building_map.get(from.as_str()) {
                None => unit_issue!(report, id, "from unknown building \"{from}\""),
                Some(index) => {
                    let trained = buildings[*index].trains.iter().any(|name| name == id);
                    if !trained {
                        unit_issue!(report, id, "building \"{from}\" does not train it");
                    }
                }
            }
        }
        if let Some(target) = &unit.upgrades_to {
            match unit_map.get(target.as_str()) {
                None => unit_issue!(report, id, "upgrades_to unknown unit \"{target}\""),
                Some(index) => {
                    if units[*index].line != unit.line {
                        unit_issue!(report, id, "upgrades_to \"{target}\" has a different line");
                    }
                }
            }
        }
    }
}

fn validate_buildings(
    units: &[RawUnit],
    buildings: &[RawBuilding],
    unit_map: &BTreeMap<&str, usize>,
    building_map: &BTreeMap<&str, usize>,
    report: &mut Report,
) {
    let kind = Kind::Building;
    let mut seen = BTreeSet::new();
    for building in buildings {
        let id = building.id.as_str();
        check_identity(report, kind, &mut seen, unit_map, id);

        if !(1..=4).contains(&building.era) {
            building_issue!(report, id, "era {} out of range 1..=4", building.era);
        }
        check_cost(report, kind, id, &building.cost);
        if building.hp <= 0 {
            building_issue!(report, id, "hp {} must be > 0", building.hp);
        }
        if building.attack < 0 {
            building_issue!(report, id, "attack {} must be >= 0", building.attack);
        }
        if building.build_s < 0 {
            building_issue!(report, id, "build_s {} must be >= 0", building.build_s);
        } else if !fits_seconds(building.build_s) {
            building_issue!(report, id, "build_s {} is too large", building.build_s);
        }
        check_range(report, kind, id, building.range);
        check_reload(report, kind, id, building.attack, building.reload_ms, false);
        if !(1..=8).contains(&building.w) {
            building_issue!(report, id, "w {} out of range 1..=8", building.w);
        }
        if !(1..=8).contains(&building.h) {
            building_issue!(report, id, "h {} out of range 1..=8", building.h);
        }
        for need in &building.needs {
            if !building_map.contains_key(need.as_str()) {
                building_issue!(report, id, "needs unknown building \"{need}\"");
            }
        }
        for resource in &building.dropoff {
            if hf_core::Resource::from_key(resource).is_none() {
                building_issue!(report, id, "dropoff unknown resource \"{resource}\"");
            }
        }
        for trained in &building.trains {
            match unit_map.get(trained.as_str()) {
                None => building_issue!(report, id, "trains unknown unit \"{trained}\""),
                Some(index) => {
                    if units[*index].from.as_deref() != Some(id) {
                        building_issue!(
                            report,
                            id,
                            "trains unit \"{trained}\" whose from is not this building"
                        );
                    }
                }
            }
        }
    }
}

fn check_identity<'a>(
    report: &mut Report,
    kind: Kind,
    seen: &mut BTreeSet<&'a str>,
    other_kind: &BTreeMap<&str, usize>,
    id: &'a str,
) {
    if id.is_empty() {
        report.push(kind, id, "id must not be empty");
    } else if !id
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        report.push(kind, id, "id must match [a-z0-9_]+");
    }
    if !seen.insert(id) {
        report.push(kind, id, "duplicate id");
    }
    if other_kind.contains_key(id) {
        let detail = match kind {
            Kind::Unit => "id already used by a building",
            Kind::Building => "id already used by a unit",
            Kind::Node => "id already used by another table",
        };
        report.push(kind, id, detail);
    }
}

fn check_cost(report: &mut Report, kind: Kind, id: &str, cost: &RawCost) {
    for (field, value) in [
        ("cost.food", cost.food),
        ("cost.timber", cost.timber),
        ("cost.gold", cost.gold),
        ("cost.stone", cost.stone),
    ] {
        if value < 0 {
            report.push(kind, id, format_args!("{field} is negative"));
        } else if value.checked_mul(RES_SCALE).is_none() {
            report.push(kind, id, format_args!("{field} {value} is too large"));
        }
    }
}

fn check_range(report: &mut Report, kind: Kind, id: &str, range: i64) {
    if range < 0 {
        report.push(kind, id, format_args!("range {range} must be >= 0"));
    }
    if range > 24 {
        report.push(kind, id, format_args!("range {range} must be <= 24"));
    }
}

fn check_train_fields(report: &mut Report, id: &str, from: Option<&str>, train_s: Option<i64>) {
    let kind = Kind::Unit;
    match (from, train_s) {
        (Some(_), None) => report.push(kind, id, "train_s is required when from is set"),
        (None, Some(_)) => report.push(kind, id, "from is required when train_s is set"),
        (Some(_), Some(seconds)) => {
            if seconds <= 0 {
                report.push(kind, id, "train_s must be > 0");
            } else if !fits_seconds(seconds) {
                report.push(kind, id, format_args!("train_s {seconds} is too large"));
            }
        }
        (None, None) => {}
    }
}

fn check_reload(
    report: &mut Report,
    kind: Kind,
    id: &str,
    attack: i32,
    reload_ms: i64,
    self_destruct: bool,
) {
    if reload_ms < 0 {
        report.push(kind, id, format_args!("reload_ms {reload_ms} must be >= 0"));
    }
    if attack > 0 && reload_ms <= 0 && !self_destruct {
        report.push(kind, id, "reload_ms must be > 0 when attack > 0");
    }
    if reload_ms >= 0 && !fits_reload(reload_ms) {
        report.push(kind, id, format_args!("reload_ms {reload_ms} is too large"));
    }
}

fn fits_seconds(seconds: i64) -> bool {
    seconds
        .checked_mul(i64::from(TICKS_PER_SECOND))
        .and_then(|ticks| u32::try_from(ticks).ok())
        .is_some()
}

fn fits_reload(milliseconds: i64) -> bool {
    u32::try_from(milliseconds / i64::from(TICK_MS)).is_ok()
}
