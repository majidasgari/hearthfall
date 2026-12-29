//! Unit definitions and the raw TOML shapes they are parsed from.

use hf_core::{DefId, Resource};
use serde::{Deserialize, Serialize};

/// Resource cost in thousandths after loading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cost {
    pub food: i64,
    pub timber: i64,
    pub gold: i64,
    pub stone: i64,
}

impl Cost {
    /// Cost of one resource, in thousandths.
    pub fn get(&self, resource: Resource) -> i64 {
        match resource {
            Resource::Food => self.food,
            Resource::Timber => self.timber,
            Resource::Gold => self.gold,
            Resource::Stone => self.stone,
        }
    }

    /// True when every component is zero.
    pub fn is_zero(&self) -> bool {
        self.food == 0 && self.timber == 0 && self.gold == 0 && self.stone == 0
    }
}

/// Damage bonus against a tag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bonus {
    pub against: String,
    pub amount: i32,
}

/// One loaded unit definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitDef {
    pub def_id: DefId,
    pub key: String,
    pub name: String,
    pub era: u8,
    pub from: Option<DefId>,
    pub cost: Cost,
    pub train_ticks: u32,
    pub hp: i32,
    pub attack: i32,
    pub armor_melee: i32,
    pub armor_pierce: i32,
    pub range: u8,
    pub min_range: u8,
    pub reload_ticks: u32,
    pub speed: i32,
    pub line: String,
    pub upgrades_to: Option<DefId>,
    pub tags: Vec<String>,
    pub bonuses: Vec<Bonus>,
    pub special: Vec<String>,
    pub sight: u8,
    pub accuracy_permille: u16,
    pub carry: u16,
    pub requires_tech: Option<DefId>,
}

/// Top-level `units.toml` wrapper.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnitsFile {
    #[serde(default)]
    pub unit: Vec<RawUnit>,
}

/// Raw `cost` table; components are whole resource units.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawCost {
    #[serde(default)]
    pub food: i64,
    #[serde(default)]
    pub timber: i64,
    #[serde(default)]
    pub gold: i64,
    #[serde(default)]
    pub stone: i64,
}

/// Raw `bonuses` entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBonus {
    pub against: String,
    pub amount: i32,
}

fn default_accuracy() -> u16 {
    1000
}

fn default_carry() -> u16 {
    10
}

/// Raw `[[unit]]` table, validated before conversion.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawUnit {
    pub id: String,
    pub name: String,
    pub era: i64,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub cost: RawCost,
    #[serde(default)]
    pub train_s: Option<i64>,
    pub hp: i32,
    pub attack: i32,
    pub armor_melee: i32,
    pub armor_pierce: i32,
    pub range: i64,
    #[serde(default)]
    pub min_range: i64,
    pub reload_ms: i64,
    pub speed: i32,
    #[serde(default)]
    pub line: String,
    #[serde(default)]
    pub upgrades_to: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub bonuses: Vec<RawBonus>,
    #[serde(default)]
    pub special: Vec<String>,
    pub sight: u8,
    #[serde(default = "default_accuracy")]
    pub accuracy: u16,
    #[serde(default = "default_carry")]
    pub carry: u16,
    #[serde(default)]
    pub requires_tech: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::Cost;
    use hf_core::Resource;

    #[test]
    fn cost_get_reads_each_component() {
        let cost = Cost {
            food: 50_000,
            timber: 300_000,
            gold: 7,
            stone: 120_000,
        };
        assert_eq!(cost.get(Resource::Food), 50_000);
        assert_eq!(cost.get(Resource::Timber), 300_000);
        assert_eq!(cost.get(Resource::Gold), 7);
        assert_eq!(cost.get(Resource::Stone), 120_000);
    }

    #[test]
    fn cost_is_zero_only_when_all_components_are_zero() {
        assert!(Cost::default().is_zero());
        assert!(
            !Cost {
                food: 1,
                ..Cost::default()
            }
            .is_zero()
        );
        assert!(
            !Cost {
                timber: -1,
                ..Cost::default()
            }
            .is_zero()
        );
        assert!(
            !Cost {
                gold: 1,
                ..Cost::default()
            }
            .is_zero()
        );
        assert!(
            !Cost {
                stone: 1,
                ..Cost::default()
            }
            .is_zero()
        );
    }
}
