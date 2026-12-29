//! Faction/team/technology cost resolution.

use hf_core::PlayerId;
use hf_data::{BuildingDef, Cost, Op, Stat, UnitDef};

use crate::mods::tagged;
use crate::world::World;

fn resource_component(cost: &mut Cost, res: &str, value: i64) {
    match res {
        "food" => cost.food = cost.food / 1000 * value + cost.food % 1000 * value / 1000,
        "timber" => cost.timber = cost.timber / 1000 * value + cost.timber % 1000 * value / 1000,
        "gold" => cost.gold = cost.gold / 1000 * value + cost.gold % 1000 * value / 1000,
        "stone" => cost.stone = cost.stone / 1000 * value + cost.stone % 1000 * value / 1000,
        _ => {}
    }
}

impl World {
    fn cost_for(&self, owner: PlayerId, base: Cost, matches_key: impl Fn(&str) -> bool) -> Cost {
        let mut cost = base;
        self.for_each_effect(owner, Stat::CostPermille, &mut |effect| {
            if effect.op != Op::MulPermille {
                return;
            }
            if !tagged(effect, &matches_key) {
                return;
            }
            let value = i64::from(effect.value.max(0));
            if effect.res.is_empty() {
                for key in ["food", "timber", "gold", "stone"] {
                    resource_component(&mut cost, key, value);
                }
            } else {
                resource_component(&mut cost, &effect.res, value);
            }
        });
        cost
    }

    /// Effective cost of training a unit of `def` for `owner`.
    pub fn unit_cost(&self, owner: PlayerId, def: &UnitDef) -> Cost {
        self.cost_for(owner, def.cost, |tag| {
            tag == def.key
                || tag == def.line
                || def.tags.iter().any(|unit_tag| unit_tag == tag)
                || self.unit_building_key(def) == Some(tag)
        })
    }

    /// Effective cost of constructing a building of `def` for `owner`.
    pub fn building_cost(&self, owner: PlayerId, def: &BuildingDef) -> Cost {
        self.cost_for(owner, def.cost, |tag| tag == def.key)
    }

    /// Effective cost of researching `tech` for `owner`.
    pub fn tech_cost(&self, owner: PlayerId, tech: &hf_data::TechDef) -> Cost {
        let building_key = self
            .data
            .building(tech.building)
            .map(|building| building.key.clone())
            .unwrap_or_default();
        let player = self.player(owner);
        let free_first = building_key == "abbey"
            && player.is_some_and(|p| !p.free_abbey_tech_used)
            && self.resolve_stat(owner, Stat::FreeFirstAbbeyTech, 0, |_| true) > 0;
        if free_first {
            return Cost::default();
        }
        self.cost_for(owner, tech.cost, |tag| tag == building_key)
    }
}
