//! Validation of raw technology tables and the shared validation report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use hf_core::Resource;

use crate::defs_node::RawNode;
use crate::defs_tech::{Op, RawEffect, RawTech, Stat, TechKind};
use crate::validate::{TAG_VOCABULARY, check_cost, fits_seconds};

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Unit,
    Building,
    Node,
    Tech,
    Faction,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Unit => "unit",
            Kind::Building => "building",
            Kind::Node => "node",
            Kind::Tech => "tech",
            Kind::Faction => "faction",
        }
    }
}

/// Validation messages grouped by the file that owns the offending entity.
#[derive(Debug, Default)]
pub(crate) struct Report {
    pub unit_messages: Vec<String>,
    pub building_messages: Vec<String>,
    pub node_messages: Vec<String>,
    pub tech_messages: Vec<String>,
    pub faction_messages: Vec<String>,
}

impl Report {
    pub(crate) fn is_empty(&self) -> bool {
        self.unit_messages.is_empty()
            && self.building_messages.is_empty()
            && self.node_messages.is_empty()
            && self.tech_messages.is_empty()
            && self.faction_messages.is_empty()
    }

    pub(crate) fn file_label(&self) -> String {
        let mut names = Vec::new();
        if !self.unit_messages.is_empty() {
            names.push("units.toml");
        }
        if !self.building_messages.is_empty() {
            names.push("buildings.toml");
        }
        if !self.node_messages.is_empty() {
            names.push("resources.toml");
        }
        if !self.tech_messages.is_empty() {
            names.push("techs.toml");
        }
        if !self.faction_messages.is_empty() {
            names.push("factions.toml");
        }
        if names.is_empty() {
            return "units.toml".to_owned();
        }
        names.join(", ")
    }

    pub(crate) fn messages(self) -> Vec<String> {
        let mut messages = self.unit_messages;
        messages.extend(self.building_messages);
        messages.extend(self.node_messages);
        messages.extend(self.tech_messages);
        messages.extend(self.faction_messages);
        messages
    }

    pub(crate) fn push(&mut self, kind: Kind, id: &str, detail: impl fmt::Display) {
        let messages = match kind {
            Kind::Unit => &mut self.unit_messages,
            Kind::Building => &mut self.building_messages,
            Kind::Node => &mut self.node_messages,
            Kind::Tech => &mut self.tech_messages,
            Kind::Faction => &mut self.faction_messages,
        };
        messages.push(format!("{} \"{id}\": {detail}", kind.label()));
    }
}

/// Validates `[[tech]]` tables.
pub(crate) fn validate_tech(
    techs: &[RawTech],
    nodes: &[RawNode],
    unit_map: &BTreeMap<&str, usize>,
    building_map: &BTreeMap<&str, usize>,
    tech_map: &BTreeMap<&str, usize>,
    report: &mut Report,
) {
    let node_ids: BTreeSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    for tech in techs {
        let id = tech.id.as_str();
        check_id(report, &mut seen, id, unit_map, building_map);
        if !(1..=4).contains(&tech.era) {
            issue(
                report,
                id,
                format_args!("era {} out of range 1..=4", tech.era),
            );
        }
        check_cost(report, Kind::Tech, id, &tech.cost);
        check_research_seconds(report, id, tech.research_s);
        if !building_map.contains_key(tech.building.as_str()) {
            issue(
                report,
                id,
                format_args!("building unknown \"{}\"", tech.building),
            );
        }
        check_requires(report, id, &tech.requires, tech_map);
        check_kind(report, tech, id);
        check_effects(
            report,
            Kind::Tech,
            id,
            &tech.effects,
            &node_ids,
            unit_map,
            building_map,
        );
        check_any(
            report,
            id,
            "requires_any",
            &tech.requires_any,
            tech.requires_any_n,
            building_map,
        );
        check_any(
            report,
            id,
            "requires_any_alt",
            &tech.requires_any_alt,
            tech.requires_any_alt_n,
            building_map,
        );
    }
}

fn check_id<'a>(
    report: &mut Report,
    seen: &mut BTreeSet<&'a str>,
    id: &'a str,
    unit_map: &BTreeMap<&str, usize>,
    building_map: &BTreeMap<&str, usize>,
) {
    if id.is_empty() {
        issue(report, id, "id must not be empty");
    } else if !id
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        issue(report, id, "id must match [a-z0-9_]+");
    }
    if !seen.insert(id) {
        issue(report, id, "duplicate id");
    }
    if unit_map.contains_key(id) {
        issue(report, id, "id already used by a unit");
    }
    if building_map.contains_key(id) {
        issue(report, id, "id already used by a building");
    }
}

fn check_research_seconds(report: &mut Report, id: &str, research_s: i64) {
    if research_s <= 0 {
        issue(
            report,
            id,
            format_args!("research_s {research_s} must be > 0"),
        );
    } else if !fits_seconds(research_s) {
        issue(
            report,
            id,
            format_args!("research_s {research_s} is too large"),
        );
    }
}

fn check_requires(
    report: &mut Report,
    id: &str,
    requires: &[String],
    tech_map: &BTreeMap<&str, usize>,
) {
    let mut seen = BTreeSet::new();
    for key in requires {
        if !tech_map.contains_key(key.as_str()) {
            issue(report, id, format_args!("requires unknown tech \"{key}\""));
        }
        if !seen.insert(key.as_str()) {
            issue(
                report,
                id,
                format_args!("duplicate requires tech \"{key}\""),
            );
        }
    }
}

fn check_kind(report: &mut Report, tech: &RawTech, id: &str) {
    match TechKind::parse(&tech.kind) {
        None => issue(report, id, format_args!("kind unknown \"{}\"", tech.kind)),
        Some(TechKind::Era) if !tech.effects.is_empty() => {
            issue(report, id, "kind \"era\" must have no effects");
        }
        Some(_) => {}
    }
}

pub(crate) fn check_effects(
    report: &mut Report,
    kind: Kind,
    id: &str,
    effects: &[RawEffect],
    node_ids: &BTreeSet<&str>,
    unit_map: &BTreeMap<&str, usize>,
    building_map: &BTreeMap<&str, usize>,
) {
    for effect in effects {
        let stat = Stat::parse(&effect.stat);
        let op = Op::parse(&effect.op);
        if stat.is_none() {
            report.push(
                kind,
                id,
                format_args!("effect stat unknown \"{}\"", effect.stat),
            );
        }
        if op.is_none() {
            report.push(
                kind,
                id,
                format_args!("effect op unknown \"{}\"", effect.op),
            );
        }
        if op == Some(Op::MulPermille) {
            if effect.value < 0 {
                report.push(
                    kind,
                    id,
                    format_args!("effect mul_permille value {} must be >= 0", effect.value),
                );
            } else if effect.value == 0 && stat != Some(Stat::CostPermille) {
                report.push(
                    kind,
                    id,
                    format_args!("effect mul_permille value 0 must be > 0"),
                );
            }
        }
        if !(0..=4).contains(&effect.era) {
            report.push(
                kind,
                id,
                format_args!("effect era {} out of range 0..=4", effect.era),
            );
        }
        if !effect.res.is_empty() && Resource::from_key(&effect.res).is_none() {
            report.push(
                kind,
                id,
                format_args!("effect res unknown resource \"{}\"", effect.res),
            );
        }
        let Some(stat) = stat else {
            continue;
        };
        for tag in &effect.tags {
            if stat == Stat::GatherPermille {
                if !node_ids.contains(tag.as_str()) {
                    report.push(
                        kind,
                        id,
                        format_args!("effect gather_permille tag unknown node \"{tag}\""),
                    );
                }
            } else if !TAG_VOCABULARY.contains(&tag.as_str())
                && !unit_map.contains_key(tag.as_str())
                && !building_map.contains_key(tag.as_str())
            {
                report.push(
                    kind,
                    id,
                    format_args!("effect tag unknown unit tag or unit \"{tag}\""),
                );
            }
        }
    }
}

fn check_any(
    report: &mut Report,
    id: &str,
    field: &str,
    list: &[String],
    n: i64,
    building_map: &BTreeMap<&str, usize>,
) {
    let mut seen = BTreeSet::new();
    for key in list {
        if !building_map.contains_key(key.as_str()) {
            issue(
                report,
                id,
                format_args!("{field} unknown building \"{key}\""),
            );
        }
        if !seen.insert(key.as_str()) {
            issue(
                report,
                id,
                format_args!("duplicate {field} building \"{key}\""),
            );
        }
    }
    if n < 0 {
        issue(report, id, format_args!("{field}_n {n} must be >= 0"));
    } else if n > i64::from(u8::MAX) {
        issue(report, id, format_args!("{field}_n {n} is too large"));
    } else if usize::try_from(n).is_ok_and(|value| value > list.len()) {
        issue(
            report,
            id,
            format_args!("{field}_n {n} exceeds {} entries", list.len()),
        );
    }
    if n == 0 && !list.is_empty() {
        issue(
            report,
            id,
            format_args!("{field}_n is 0 but {field} is not empty"),
        );
    } else if n != 0 && list.is_empty() {
        issue(
            report,
            id,
            format_args!("{field}_n is {n} but {field} is empty"),
        );
    }
}

fn issue(report: &mut Report, id: &str, detail: impl fmt::Display) {
    report.push(Kind::Tech, id, detail);
}
