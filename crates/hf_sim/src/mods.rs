//! Faction/team/technology stat and cost resolution (task 15.1).

use hf_core::{DefId, PlayerId, Resource, TICK_MS};
use hf_data::{BuildingDef, Cost, Effect, Op, Stat, TechKind, UnitDef};

use crate::entity::BuildingState;
use crate::player::Player;
use crate::world::World;

fn clamp_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn base_stat(def: &UnitDef, stat: Stat) -> i32 {
    match stat {
        Stat::Attack => def.attack,
        Stat::ArmorMelee => def.armor_melee,
        Stat::ArmorPierce => def.armor_pierce,
        Stat::RangeTiles => i32::from(def.range),
        Stat::ReloadPermille => clamp_i32(i64::from(def.reload_ticks) * i64::from(TICK_MS)),
        Stat::SpeedPermille => def.speed,
        Stat::Hp => def.hp,
        Stat::Carry => i32::from(def.carry),
        Stat::SightTiles => i32::from(def.sight),
        Stat::FreeFirstAbbeyTech | Stat::ArrowRangeTiles => 0,
        Stat::GatherPermille
        | Stat::BuildPermille
        | Stat::BuildingHpPermille
        | Stat::ConversionPermille
        | Stat::FaithRechargePermille
        | Stat::TrainPermille
        | Stat::CostPermille
        | Stat::RelicGoldPermille
        | Stat::HpPermille
        | Stat::TradeGoldPermille => 1000,
    }
}

fn base_building_stat(def: &BuildingDef, stat: Stat) -> i32 {
    match stat {
        Stat::Attack => def.attack,
        Stat::ArmorMelee | Stat::ArmorPierce | Stat::Carry | Stat::ArrowRangeTiles => 0,
        Stat::RangeTiles => i32::from(def.range),
        Stat::ReloadPermille => clamp_i32(i64::from(def.reload_ticks) * i64::from(TICK_MS)),
        Stat::SpeedPermille => 0,
        Stat::Hp => def.hp,
        Stat::SightTiles => i32::from(def.sight),
        Stat::FreeFirstAbbeyTech => 0,
        Stat::GatherPermille
        | Stat::BuildPermille
        | Stat::BuildingHpPermille
        | Stat::ConversionPermille
        | Stat::FaithRechargePermille
        | Stat::TrainPermille
        | Stat::CostPermille
        | Stat::RelicGoldPermille
        | Stat::HpPermille
        | Stat::TradeGoldPermille => 1000,
    }
}

/// `Add` saturates; `MulPermille` scales in `i64` and clamps back to `i32`.
fn apply_effect(cur: i32, effect: &Effect) -> i32 {
    match &effect.op {
        Op::Add => cur.saturating_add(effect.value),
        Op::MulPermille => clamp_i32(i64::from(cur) * i64::from(effect.value) / 1000),
    }
}

fn era_ok(effect: &Effect, era: u8) -> bool {
    effect.era == 0 || era >= effect.era
}

/// Empty tags match everything; otherwise any tag must match.
pub(crate) fn tagged(effect: &Effect, matches: impl Fn(&str) -> bool) -> bool {
    effect.tags.is_empty() || effect.tags.iter().any(|tag| matches(tag))
}

/// True when `owner` has a complete building of `def`.
fn owns_complete(world: &World, owner: PlayerId, def: DefId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == owner
            && entity.def == def
            && entity
                .building
                .as_ref()
                .is_some_and(BuildingState::is_complete)
    })
}

/// Counts distinct defs in `defs` for which `owner` has a complete building.
fn count_complete(world: &World, owner: PlayerId, defs: &[DefId]) -> usize {
    let mut seen: Vec<DefId> = Vec::new();
    let mut count = 0;
    for &def in defs {
        if seen.contains(&def) {
            continue;
        }
        seen.push(def);
        if owns_complete(world, owner, def) {
            count += 1;
        }
    }
    count
}

fn affordable(player: &Player, cost: &Cost) -> bool {
    [
        Resource::Food,
        Resource::Timber,
        Resource::Gold,
        Resource::Stone,
    ]
    .into_iter()
    .all(|resource| player.resources[resource.index()] >= cost.get(resource))
}

impl World {
    /// Calls `apply` for every effect of `stat` from the owner's faction, then
    /// same-team factions (in player order), then researched technologies.
    pub(crate) fn for_each_effect(
        &self,
        owner: PlayerId,
        stat: Stat,
        apply: &mut impl FnMut(&Effect),
    ) {
        let Some(player) = self.player(owner) else {
            return;
        };
        let era = player.era;
        if let Some(faction) = player.faction.and_then(|id| self.data.faction(id)) {
            for effect in &faction.effects {
                if effect.stat == stat && era_ok(effect, era) {
                    apply(effect);
                }
            }
        }
        let team = self.team_of(owner);
        for source in &self.players {
            if !source.active || self.team_of(source.id) != team {
                continue;
            }
            if let Some(faction) = source.faction.and_then(|id| self.data.faction(id)) {
                for effect in &faction.team_effects {
                    if effect.stat == stat && era_ok(effect, era) {
                        apply(effect);
                    }
                }
            }
        }
        for &tech_id in &player.techs {
            if let Some(tech) = self.data.tech(tech_id) {
                for effect in &tech.effects {
                    if effect.stat == stat && era_ok(effect, era) {
                        apply(effect);
                    }
                }
            }
        }
    }

    pub(crate) fn resolve_stat(
        &self,
        owner: PlayerId,
        stat: Stat,
        base: i32,
        matches: impl Fn(&Effect) -> bool,
    ) -> i32 {
        let mut cur = base;
        self.for_each_effect(owner, stat, &mut |effect| {
            if matches(effect) {
                cur = apply_effect(cur, effect);
            }
        });
        cur
    }

    /// Building key of the line `def` belongs to: its own `from`, or the
    /// base unit's `from` for upgrade rows without one.
    pub(crate) fn unit_building_key<'a>(&'a self, def: &UnitDef) -> Option<&'a str> {
        let from = def.from.or_else(|| {
            let base = self.data.unit_key(&def.line)?;
            self.data.unit(base)?.from
        })?;
        self.data
            .building(from)
            .map(|building| building.key.as_str())
    }

    fn unit_tags(&self, def: &UnitDef, effect: &Effect) -> bool {
        let from_key = self.unit_building_key(def);
        tagged(effect, |tag| {
            tag == def.key
                || tag == def.line
                || def.tags.iter().any(|unit_tag| unit_tag == tag)
                || from_key == Some(tag)
        })
    }

    fn building_tags(def: &BuildingDef, effect: &Effect) -> bool {
        tagged(effect, |tag| tag == "building" || tag == def.key)
    }

    /// Effective value of `stat` for a unit of `def` owned by `owner`.
    pub fn unit_stat(&self, owner: PlayerId, def: &UnitDef, stat: Stat) -> i32 {
        if self.player(owner).is_none() {
            return base_stat(def, stat);
        }
        if stat == Stat::Hp {
            let base = self.resolve_stat(owner, Stat::HpPermille, def.hp, |effect| {
                self.unit_tags(def, effect)
            });
            return self.resolve_stat(owner, stat, base, |effect| self.unit_tags(def, effect));
        }
        let base = base_stat(def, stat);
        self.resolve_stat(owner, stat, base, |effect| self.unit_tags(def, effect))
    }

    /// Maximum HP of a building of `def` owned by `owner`.
    pub fn building_hp_max(&self, owner: PlayerId, def: &BuildingDef) -> i32 {
        if self.player(owner).is_none() {
            return def.hp;
        }
        let base = self
            .resolve_stat(owner, Stat::BuildingHpPermille, 1000, |effect| {
                Self::building_tags(def, effect)
            })
            .max(0);
        clamp_i32(i64::from(def.hp) * i64::from(base) / 1000)
    }

    /// Effective value of `stat` for a building of `def` owned by `owner`.
    pub fn building_stat(&self, owner: PlayerId, def: &BuildingDef, stat: Stat) -> i32 {
        if self.player(owner).is_none() {
            return base_building_stat(def, stat);
        }
        let matcher = |effect: &Effect| Self::building_tags(def, effect);
        let base = base_building_stat(def, stat);
        let value = self.resolve_stat(owner, stat, base, matcher);
        if stat == Stat::RangeTiles {
            self.resolve_stat(owner, Stat::ArrowRangeTiles, value, matcher)
        } else {
            value
        }
    }

    /// Constructor progress multiplier (permille) for a building of `def`.
    ///
    /// Empty-tag build-speed effects are unit (builder) effects handled by
    /// `construct` through the builder's `unit_stat`; building-keyed effects
    /// (faction and team bonuses) multiply the site's progress rate here.
    pub fn build_permille(&self, owner: PlayerId, def: &BuildingDef) -> i32 {
        self.resolve_stat(owner, Stat::BuildPermille, 1000, |effect| {
            !effect.tags.is_empty() && Self::building_tags(def, effect)
        })
    }

    /// Relic gold income multiplier (permille) for `owner`.
    pub fn relic_gold_permille(&self, owner: PlayerId) -> i32 {
        self.resolve_stat(owner, Stat::RelicGoldPermille, 1000, |_| true)
    }

    /// Trade gold income multiplier (permille) for `owner`.
    pub fn trade_gold_permille(&self, owner: PlayerId) -> i32 {
        self.resolve_stat(owner, Stat::TradeGoldPermille, 1000, |_| true)
    }

    /// True when `owner` still has the free first Abbey technology available.
    pub fn free_first_abbey_tech(&self, owner: PlayerId) -> bool {
        self.player(owner).is_some_and(|p| !p.free_abbey_tech_used)
            && self.resolve_stat(owner, Stat::FreeFirstAbbeyTech, 0, |_| true) > 0
    }

    /// True when `owner` may start researching `tech` right now.
    pub fn tech_available(&self, owner: PlayerId, tech: DefId) -> bool {
        let Some(player) = self.player(owner) else {
            return false;
        };
        let Some(def) = self.data.tech(tech) else {
            return false;
        };
        if !self.faction_allows_def(owner, tech) {
            return false;
        }
        let active: Vec<DefId> = self
            .entities
            .iter()
            .filter(|entity| entity.owner == owner)
            .filter_map(|entity| entity.building.as_ref()?.research.map(|(def, _)| def))
            .collect();
        if active.contains(&tech) {
            return false;
        }
        match &def.kind {
            TechKind::Normal if def.era > player.era || player.techs.contains(&tech) => {
                return false;
            }
            TechKind::Era
                if def.era != player.era
                    || active
                        .iter()
                        .any(|&id| self.data.tech(id).is_some_and(|t| t.kind == TechKind::Era)) =>
            {
                return false;
            }
            _ => {}
        }
        if !def
            .requires
            .iter()
            .all(|required| player.techs.contains(required))
        {
            return false;
        }
        if !owns_complete(self, owner, def.building) {
            return false;
        }
        let primary = def.requires_any_n > 0;
        let alt = def.requires_any_alt_n > 0;
        let primary_ok = !primary
            || count_complete(self, owner, &def.requires_any) >= usize::from(def.requires_any_n);
        let alt_ok = !alt
            || count_complete(self, owner, &def.requires_any_alt)
                >= usize::from(def.requires_any_alt_n);
        let requirements_ok = match (primary, alt) {
            (true, true) => primary_ok || alt_ok,
            (true, false) => primary_ok,
            (false, true) => alt_ok,
            (false, false) => true,
        };
        requirements_ok && affordable(player, &self.tech_cost(owner, def))
    }

    /// Gather-speed multiplier in permille for a unit working a node of `node_key`.
    pub fn gather_permille(&self, owner: PlayerId, _def: &UnitDef, node_key: &str) -> i32 {
        self.resolve_stat(owner, Stat::GatherPermille, 1000, |effect| {
            tagged(effect, |tag| tag == node_key)
        })
    }

    /// True when `owner` has finished researching `tech`.
    pub fn has_tech(&self, owner: PlayerId, tech: DefId) -> bool {
        self.player(owner)
            .is_some_and(|player| player.techs.contains(&tech))
    }
}

#[cfg(test)]
#[path = "mods_tests.rs"]
mod tests;
