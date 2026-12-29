//! Validation of raw resource-node tables.

use std::collections::BTreeSet;
use std::fmt;

use hf_core::{RES_SCALE, Resource, TICKS_PER_SECOND};

use crate::defs_node::{ANIMAL_KEYS, RawNode};
use crate::validate::{Kind, Report};

/// Validates `[[node]]` tables; node ids are unique among nodes only.
pub(crate) fn validate_nodes(nodes: &[RawNode], report: &mut Report) {
    let mut seen = BTreeSet::new();
    for node in nodes {
        let id = node.id.as_str();
        check_id(report, &mut seen, id);
        check_yields(report, id, &node.yields);
        check_amount(report, id, node.amount);
        check_rate(report, id, node.rate);
        check_speed(report, id, node.speed);
        if ANIMAL_KEYS.contains(&id) {
            if node.speed <= 0 {
                issue(
                    report,
                    id,
                    format_args!("animal speed {} must be > 0", node.speed),
                );
            }
            if node.blocks {
                issue(report, id, "animal blocks must be false");
            }
        }
    }
}

fn check_id<'a>(report: &mut Report, seen: &mut BTreeSet<&'a str>, id: &'a str) {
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
}

fn check_yields(report: &mut Report, id: &str, yields: &str) {
    if Resource::from_key(yields).is_none() {
        issue(
            report,
            id,
            format_args!("yields unknown resource \"{yields}\""),
        );
    }
}

fn check_amount(report: &mut Report, id: &str, amount: i64) {
    // The relic marker node has no harvestable amount (`amount = 0`).
    let minimum = if id == "relic" { 0 } else { 1 };
    if amount < minimum {
        issue(report, id, format_args!("amount {amount} must be > 0"));
    } else if amount.checked_mul(RES_SCALE).is_none() {
        issue(report, id, format_args!("amount {amount} is too large"));
    }
}

fn check_rate(report: &mut Report, id: &str, rate: i64) {
    if rate <= 0 {
        issue(report, id, format_args!("rate {rate} must be > 0"));
    } else if rate % i64::from(TICKS_PER_SECOND) != 0 {
        issue(
            report,
            id,
            format_args!("rate {rate} is not a multiple of 20"),
        );
    } else if u32::try_from(rate / i64::from(TICKS_PER_SECOND)).is_err() {
        issue(report, id, format_args!("rate {rate} is too large"));
    }
}

fn check_speed(report: &mut Report, id: &str, speed: i64) {
    if speed < 0 {
        issue(report, id, format_args!("speed {speed} must be >= 0"));
    } else if speed % i64::from(TICKS_PER_SECOND) != 0 {
        issue(
            report,
            id,
            format_args!("speed {speed} is not a multiple of 20"),
        );
    } else if i32::try_from(speed).is_err() {
        issue(report, id, format_args!("speed {speed} is too large"));
    }
}

fn issue(report: &mut Report, id: &str, detail: impl fmt::Display) {
    report.push(Kind::Node, id, detail);
}
