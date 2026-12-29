//! Shared resource-gather eligibility rules (SPEC 5.2).
//!
//! Keeping the rules in one place ensures direct commands, construction
//! auto-gather, rally points and the gathering systems agree on who may gather
//! which node.

use hf_data::{NodeDef, UnitDef};

/// True for the water food nodes only a `fishing` ship may gather.
pub(crate) fn is_water_node(node: &NodeDef) -> bool {
    matches!(node.key.as_str(), "deep_fish" | "fish_trap")
}

/// True when `unit` carries the `ship` tag.
pub(crate) fn is_ship(unit: &UnitDef) -> bool {
    unit.tags.iter().any(|tag| tag == "ship")
}

/// True when `unit` is a ship with the `fishing` special.
pub(crate) fn is_fishing_ship(unit: &UnitDef) -> bool {
    is_ship(unit) && unit.special.iter().any(|special| special == "fishing")
}

/// True when `unit` may gather `node`.
///
/// Water nodes (`deep_fish`, `fish_trap`) accept only ships with `fishing`.
/// `shore_fish` and every other node accept only non-ship land units; ships
/// without `fishing` are rejected everywhere. Relics are never gather nodes:
/// only the `carry_relic` command branch and the relic system may consume them.
pub(crate) fn can_gather(unit: &UnitDef, node: &NodeDef) -> bool {
    if node.key == "relic" {
        false
    } else if is_water_node(node) {
        is_fishing_ship(unit)
    } else {
        !is_ship(unit)
    }
}

/// True when this gather pair belongs to the naval fishing system.
pub(crate) fn is_naval_gather(unit: &UnitDef, node: &NodeDef) -> bool {
    is_water_node(node) && is_fishing_ship(unit)
}
