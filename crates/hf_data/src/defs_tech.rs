//! Technology definitions and the raw TOML shapes they are parsed from.

use std::collections::BTreeMap;

use hf_core::DefId;
use serde::{Deserialize, Serialize};

use crate::defs_unit::{Cost, RawCost};
use crate::error::LoadError;
use crate::load::{Def, GameData, TECHS_FILE, resolve, scaled_cost, secs_to_ticks};

/// Technology category: a normal research or an era advancement.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TechKind {
    Normal,
    Era,
}

impl TechKind {
    /// Parses the TOML spelling (`"normal"` or `"era"`).
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "normal" => Some(Self::Normal),
            "era" => Some(Self::Era),
            _ => None,
        }
    }

    /// TOML spelling of this kind.
    pub fn key(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Era => "era",
        }
    }
}

/// Stat a technology effect changes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Attack,
    ArmorMelee,
    ArmorPierce,
    RangeTiles,
    ReloadPermille,
    SpeedPermille,
    Hp,
    Carry,
    GatherPermille,
    BuildPermille,
    BuildingHpPermille,
    SightTiles,
    ConversionPermille,
    FaithRechargePermille,
    ArrowRangeTiles,
    TrainPermille,
    CostPermille,
    RelicGoldPermille,
    HpPermille,
    FreeFirstAbbeyTech,
    TradeGoldPermille,
}

/// Every stat accepted in `techs.toml`, used by the validator and the loader.
pub const STAT_KEYS: [(&str, Stat); 21] = [
    ("attack", Stat::Attack),
    ("armor_melee", Stat::ArmorMelee),
    ("armor_pierce", Stat::ArmorPierce),
    ("range_tiles", Stat::RangeTiles),
    ("reload_permille", Stat::ReloadPermille),
    ("speed_permille", Stat::SpeedPermille),
    ("hp", Stat::Hp),
    ("carry", Stat::Carry),
    ("gather_permille", Stat::GatherPermille),
    ("build_permille", Stat::BuildPermille),
    ("building_hp_permille", Stat::BuildingHpPermille),
    ("sight_tiles", Stat::SightTiles),
    ("conversion_permille", Stat::ConversionPermille),
    ("faith_recharge_permille", Stat::FaithRechargePermille),
    ("arrow_range_tiles", Stat::ArrowRangeTiles),
    ("train_permille", Stat::TrainPermille),
    ("cost_permille", Stat::CostPermille),
    ("relic_gold_permille", Stat::RelicGoldPermille),
    ("hp_permille", Stat::HpPermille),
    ("free_first_abbey_tech", Stat::FreeFirstAbbeyTech),
    ("trade_gold_permille", Stat::TradeGoldPermille),
];

impl Stat {
    /// Parses the TOML spelling of a stat.
    pub fn parse(value: &str) -> Option<Self> {
        STAT_KEYS
            .iter()
            .find(|(key, _)| *key == value)
            .map(|(_, stat)| *stat)
    }

    /// TOML spelling of this stat.
    pub fn as_str(self) -> &'static str {
        STAT_KEYS
            .iter()
            .find(|(_, stat)| *stat == self)
            .map(|(key, _)| *key)
            .unwrap_or("attack")
    }
}

/// How an effect changes its stat.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Add,
    MulPermille,
}

/// Every operation accepted in `techs.toml`.
pub const OP_KEYS: [(&str, Op); 2] = [("add", Op::Add), ("mul_permille", Op::MulPermille)];

impl Op {
    /// Parses the TOML spelling of an operation.
    pub fn parse(value: &str) -> Option<Self> {
        OP_KEYS
            .iter()
            .find(|(key, _)| *key == value)
            .map(|(_, op)| *op)
    }

    /// TOML spelling of this operation.
    pub fn as_str(self) -> &'static str {
        OP_KEYS
            .iter()
            .find(|(_, op)| *op == self)
            .map(|(key, _)| *key)
            .unwrap_or("add")
    }
}

/// One stat change applied while the technology is researched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    pub stat: Stat,
    pub op: Op,
    pub value: i32,
    pub tags: Vec<String>,
    #[serde(default)]
    pub era: u8,
    #[serde(default)]
    pub res: String,
}

/// One loaded technology definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechDef {
    pub def_id: DefId,
    pub key: String,
    pub name: String,
    pub era: u8,
    pub building: DefId,
    pub cost: Cost,
    pub research_ticks: u32,
    pub requires: Vec<DefId>,
    pub kind: TechKind,
    pub effects: Vec<Effect>,
    pub requires_any: Vec<DefId>,
    pub requires_any_n: u8,
    pub requires_any_alt: Vec<DefId>,
    pub requires_any_alt_n: u8,
}

impl GameData {
    pub fn tech(&self, id: DefId) -> Option<&TechDef> {
        match self.def(id)? {
            Def::Tech(tech) => Some(tech),
            Def::Unit(_) | Def::Building(_) | Def::Node(_) | Def::Faction(_) => None,
        }
    }

    pub fn tech_key(&self, key: &str) -> Option<DefId> {
        self.tech_ids.get(key).copied()
    }

    pub fn techs(&self) -> impl Iterator<Item = &TechDef> {
        self.defs.iter().filter_map(|def| match def {
            Def::Tech(tech) => Some(tech),
            Def::Unit(_) | Def::Building(_) | Def::Node(_) | Def::Faction(_) => None,
        })
    }

    pub fn tech_count(&self) -> usize {
        self.tech_ids.len()
    }
}

/// Top-level `techs.toml` wrapper.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TechsFile {
    #[serde(default)]
    pub tech: Vec<RawTech>,
}

/// Raw `[[tech.effects]]` entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawEffect {
    pub stat: String,
    pub op: String,
    pub value: i32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub era: i64,
    #[serde(default)]
    pub res: String,
}

fn default_kind() -> String {
    "normal".to_owned()
}

/// Raw `[[tech]]` table, validated before conversion.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTech {
    pub id: String,
    pub name: String,
    pub era: i64,
    pub building: String,
    pub cost: RawCost,
    pub research_s: i64,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub effects: Vec<RawEffect>,
    #[serde(default)]
    pub requires_any: Vec<String>,
    #[serde(default)]
    pub requires_any_n: i64,
    #[serde(default)]
    pub requires_any_alt: Vec<String>,
    #[serde(default)]
    pub requires_any_alt_n: i64,
}

/// Converts a validated raw technology into its loaded form.
pub(crate) fn convert_tech(
    raw: RawTech,
    def_id: DefId,
    building_ids: &BTreeMap<String, DefId>,
    tech_ids: &BTreeMap<String, DefId>,
) -> Result<TechDef, LoadError> {
    let id = raw.id.as_str();
    let cost = scaled_cost(&raw.cost, "tech", id, TECHS_FILE)?;
    let research_ticks = secs_to_ticks(raw.research_s, "research_s", "tech", id, TECHS_FILE)?;
    let building = resolve(
        building_ids,
        &raw.building,
        "building",
        "tech",
        id,
        TECHS_FILE,
    )?;
    let kind = TechKind::parse(&raw.kind)
        .ok_or_else(|| load_error!(TECHS_FILE, "tech \"{id}\": kind unknown \"{}\"", raw.kind))?;
    let requires = raw
        .requires
        .iter()
        .map(|key| resolve(tech_ids, key, "requires", "tech", id, TECHS_FILE))
        .collect::<Result<Vec<_>, _>>()?;
    let requires_any = raw
        .requires_any
        .iter()
        .map(|key| resolve(building_ids, key, "requires_any", "tech", id, TECHS_FILE))
        .collect::<Result<Vec<_>, _>>()?;
    let requires_any_alt = raw
        .requires_any_alt
        .iter()
        .map(|key| {
            resolve(
                building_ids,
                key,
                "requires_any_alt",
                "tech",
                id,
                TECHS_FILE,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let requires_any_n = u8::try_from(raw.requires_any_n).map_err(|_| {
        load_error!(
            TECHS_FILE,
            "tech \"{id}\": requires_any_n {} is too large",
            raw.requires_any_n
        )
    })?;
    let requires_any_alt_n = u8::try_from(raw.requires_any_alt_n).map_err(|_| {
        load_error!(
            TECHS_FILE,
            "tech \"{id}\": requires_any_alt_n {} is too large",
            raw.requires_any_alt_n
        )
    })?;
    let effects = convert_effects(raw.effects, "tech", id, TECHS_FILE)?;
    Ok(TechDef {
        def_id,
        key: raw.id,
        name: raw.name,
        era: raw.era as u8,
        building,
        cost,
        research_ticks,
        requires,
        kind,
        effects,
        requires_any,
        requires_any_n,
        requires_any_alt,
        requires_any_alt_n,
    })
}

/// Converts a list of validated raw effects into their loaded form.
pub(crate) fn convert_effects(
    effects: Vec<RawEffect>,
    owner: &str,
    id: &str,
    file: &str,
) -> Result<Vec<Effect>, LoadError> {
    effects
        .into_iter()
        .map(|effect| {
            let stat = Stat::parse(&effect.stat).ok_or_else(|| {
                load_error!(file, "{owner} \"{id}\": unknown stat \"{}\"", effect.stat)
            })?;
            let op = Op::parse(&effect.op).ok_or_else(|| {
                load_error!(file, "{owner} \"{id}\": unknown op \"{}\"", effect.op)
            })?;
            Ok(Effect {
                stat,
                op,
                value: effect.value,
                tags: effect.tags,
                era: effect.era as u8,
                res: effect.res,
            })
        })
        .collect()
}
