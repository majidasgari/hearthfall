//! Resource node definitions and the raw TOML shapes they are parsed from.

use hf_core::{DefId, RES_SCALE, Resource, TICKS_PER_SECOND};
use serde::{Deserialize, Serialize};

use crate::error::LoadError;
use crate::load::{Def, GameData, RESOURCES_FILE};

/// Node keys whose entities are live animals rather than static resources.
pub(crate) const ANIMAL_KEYS: [&str; 3] = ["goat", "elk", "tusker"];

/// One loaded resource node definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDef {
    pub def_id: DefId,
    pub key: String,
    pub name: String,
    pub yields: Resource,
    pub amount_milli: i64,
    pub rate_per_tick: u32,
    pub blocks: bool,
    pub speed: i32,
}

impl NodeDef {
    /// True exactly for the live animals (`goat`, `elk`, `tusker`).
    pub fn is_animal(&self) -> bool {
        ANIMAL_KEYS.contains(&self.key.as_str())
    }
}

impl GameData {
    pub fn node(&self, id: DefId) -> Option<&NodeDef> {
        match self.def(id)? {
            Def::Node(node) => Some(node),
            Def::Unit(_) | Def::Building(_) | Def::Tech(_) | Def::Faction(_) => None,
        }
    }

    pub fn node_key(&self, key: &str) -> Option<DefId> {
        self.node_ids.get(key).copied()
    }

    pub fn node_count(&self) -> usize {
        self.node_ids.len()
    }

    pub fn nodes(&self) -> impl Iterator<Item = &NodeDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Node(node) => Some(node),
            Def::Unit(_) | Def::Building(_) | Def::Tech(_) | Def::Faction(_) => None,
        })
    }
}

/// Top-level `resources.toml` wrapper.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResourcesFile {
    #[serde(default)]
    pub node: Vec<RawNode>,
}

/// Raw `[[node]]` table, validated before conversion.
///
/// `amount`, `rate` and `speed` are parsed as `i64` so that a value outside the
/// converted range is reported by validation instead of failing in serde.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawNode {
    pub id: String,
    pub name: String,
    pub yields: String,
    pub amount: i64,
    pub rate: i64,
    #[serde(default)]
    pub blocks: bool,
    #[serde(default)]
    pub speed: i64,
}

/// Converts a validated raw node into its loaded form.
///
/// Validation runs first and reports any bad field, so these checks only guard
/// against a caller that bypasses it.
pub(crate) fn convert_node(raw: RawNode, def_id: DefId) -> Result<NodeDef, LoadError> {
    let id = raw.id.as_str();
    let yields = Resource::from_key(&raw.yields).ok_or_else(|| {
        LoadError::new(
            RESOURCES_FILE,
            format!("node \"{id}\": yields unknown resource \"{}\"", raw.yields),
        )
    })?;
    let amount_milli = raw.amount.checked_mul(RES_SCALE).ok_or_else(|| {
        LoadError::new(
            RESOURCES_FILE,
            format!("node \"{id}\": amount {} is too large", raw.amount),
        )
    })?;
    let rate_per_tick = u32::try_from(raw.rate / i64::from(TICKS_PER_SECOND)).map_err(|_| {
        LoadError::new(
            RESOURCES_FILE,
            format!("node \"{id}\": rate {} is too large", raw.rate),
        )
    })?;
    let speed = i32::try_from(raw.speed).map_err(|_| {
        LoadError::new(
            RESOURCES_FILE,
            format!("node \"{id}\": speed {} is too large", raw.speed),
        )
    })?;
    Ok(NodeDef {
        def_id,
        key: raw.id,
        name: raw.name,
        yields,
        amount_milli,
        rate_per_tick,
        blocks: raw.blocks,
        speed,
    })
}

#[cfg(test)]
mod tests {
    use super::NodeDef;
    use hf_core::{DefId, Resource};

    fn node(key: &str) -> NodeDef {
        NodeDef {
            def_id: DefId(0),
            key: key.to_owned(),
            name: key.to_owned(),
            yields: Resource::Food,
            amount_milli: 1_000,
            rate_per_tick: 1,
            blocks: false,
            speed: 0,
        }
    }

    #[test]
    fn only_goat_elk_and_tusker_are_animals() {
        for key in ["goat", "elk", "tusker"] {
            assert!(node(key).is_animal(), "{key} must be an animal");
        }
        for key in ["berry_bush", "field", "tree", "gold", "stone", "fish_trap"] {
            assert!(!node(key).is_animal(), "{key} must not be an animal");
        }
    }
}
