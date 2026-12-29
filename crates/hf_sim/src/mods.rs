//! Technology lookups: effective unit and building stats, gather bonuses and
//! research availability.

use hf_core::{DefId, PlayerId, Resource, TICK_MS};
use hf_data::{BuildingDef, Cost, Effect, GameData, Op, Stat, TechKind, UnitDef};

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
        Stat::ArrowRangeTiles => 0,
        Stat::GatherPermille
        | Stat::BuildPermille
        | Stat::BuildingHpPermille
        | Stat::ConversionPermille
        | Stat::FaithRechargePermille
        | Stat::TrainPermille => 1000,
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
        Stat::GatherPermille
        | Stat::BuildPermille
        | Stat::BuildingHpPermille
        | Stat::ConversionPermille
        | Stat::FaithRechargePermille
        | Stat::TrainPermille => 1000,
    }
}

/// `Add` saturates; `MulPermille` scales in `i64` and clamps back to `i32`.
fn apply_effect(cur: i32, effect: &Effect) -> i32 {
    match &effect.op {
        Op::Add => cur.saturating_add(effect.value),
        Op::MulPermille => clamp_i32(i64::from(cur) * i64::from(effect.value) / 1000),
    }
}

/// Applies every matching effect of `stat` from `player.techs`, in tech order
/// and then definition order.
fn apply_effects(
    data: &GameData,
    player: &Player,
    stat: Stat,
    mut cur: i32,
    matches: impl Fn(&Effect) -> bool,
) -> i32 {
    for &tech_id in &player.techs {
        let Some(tech) = data.tech(tech_id) else {
            continue;
        };
        for effect in &tech.effects {
            if effect.stat == stat && matches(effect) {
                cur = apply_effect(cur, effect);
            }
        }
    }
    cur
}

/// Empty tags match everything; otherwise any tag must match.
fn tagged(effect: &Effect, matches: impl Fn(&str) -> bool) -> bool {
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
    /// Effective value of `stat` for a unit of `def` owned by `owner`.
    pub fn unit_stat(&self, owner: PlayerId, def: &UnitDef, stat: Stat) -> i32 {
        let base = base_stat(def, stat);
        let Some(player) = self.player(owner) else {
            return base;
        };
        apply_effects(&self.data, player, stat, base, |effect| {
            tagged(effect, |tag| {
                tag == def.key || def.tags.iter().any(|unit_tag| unit_tag == tag)
            })
        })
    }

    /// Maximum HP of a building of `def` owned by `owner`.
    pub fn building_hp_max(&self, owner: PlayerId, def: &BuildingDef) -> i32 {
        let Some(player) = self.player(owner) else {
            return def.hp;
        };
        apply_effects(
            &self.data,
            player,
            Stat::BuildingHpPermille,
            def.hp,
            |effect| tagged(effect, |tag| tag == "building"),
        )
    }

    /// Effective value of `stat` for a building of `def` owned by `owner`.
    ///
    /// Building-tagged technology effects are applied in research order, exactly
    /// like [`World::unit_stat`]. `Stat::RangeTiles` additionally adds the
    /// `ArrowRangeTiles` effects tagged `building` (the loaded `arrow_slits`
    /// effect), so tower range checks see "+1 range towers" through the data.
    pub fn building_stat(&self, owner: PlayerId, def: &BuildingDef, stat: Stat) -> i32 {
        let base = base_building_stat(def, stat);
        let Some(player) = self.player(owner) else {
            return base;
        };
        let building_tags = |effect: &Effect| tagged(effect, |tag| tag == "building");
        let value = apply_effects(&self.data, player, stat, base, building_tags);
        if stat == Stat::RangeTiles {
            apply_effects(
                &self.data,
                player,
                Stat::ArrowRangeTiles,
                value,
                building_tags,
            )
        } else {
            value
        }
    }

    /// True when `owner` may start researching `tech` right now.
    pub fn tech_available(&self, owner: PlayerId, tech: DefId) -> bool {
        let Some(player) = self.player(owner) else {
            return false;
        };
        let Some(def) = self.data.tech(tech) else {
            return false;
        };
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
        requirements_ok && affordable(player, &def.cost)
    }

    /// Gather-speed multiplier in permille for a unit working a node of
    /// `node_key`. Effect tags name node keys; empty tags match every node.
    pub fn gather_permille(&self, owner: PlayerId, _def: &UnitDef, node_key: &str) -> i32 {
        let Some(player) = self.player(owner) else {
            return 1000;
        };
        apply_effects(&self.data, player, Stat::GatherPermille, 1000, |effect| {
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
