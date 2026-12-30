//! Combat queries on `World`: the damage formula, hostility and per-tick positions.

use hf_core::{EntityId, PlayerId};
use hf_data::Stat;

use crate::world::World;

impl World {
    /// Current diplomatic relation between `a` and `b` (task 14.5).
    ///
    /// Players outside the eight slots (including nature) are hostile to every
    /// other owner and allied only with themselves.
    pub fn relation(&self, a: PlayerId, b: PlayerId) -> crate::command::Relation {
        use crate::command::Relation;
        if a == b {
            return Relation::Ally;
        }
        let (Some(pa), Some(pb)) = (self.player(a), self.player(b)) else {
            return Relation::Enemy;
        };
        if !pa.active || !pb.active {
            return Relation::Enemy;
        }
        self.diplomacy[usize::from(a.0)][usize::from(b.0)]
    }

    /// True when `a` and `b` are enemies (task 14.5).
    ///
    /// Nature and other non-player owners are hostile to different owners so
    /// explicit attack commands can reach animals and nodes. Players on the
    /// same team are always allied for compatibility with team setup.
    pub fn hostile(&self, a: PlayerId, b: PlayerId) -> bool {
        if a == b || self.treaty_ticks_left > 0 {
            return false;
        }
        if self.allied(a, b) {
            return false;
        }
        if self.player(a).is_none() || self.player(b).is_none() {
            return true;
        }
        self.relation(a, b) == crate::command::Relation::Enemy
    }

    /// True when `a` and `b` are allied (same owner, `Ally` relation or team).
    pub fn allied(&self, a: PlayerId, b: PlayerId) -> bool {
        if a == b {
            return true;
        }
        match (self.player(a), self.player(b)) {
            (Some(pa), Some(pb)) => {
                if !pa.active || !pb.active {
                    return false;
                }
                self.diplomacy[usize::from(a.0)][usize::from(b.0)] == crate::command::Relation::Ally
                    || pa.team == pb.team
            }
            _ => false,
        }
    }

    /// Final damage of `attacker`'s hit on `target` with base attack `base_attack`.
    ///
    /// `armor` is the target's melee or pierce armor (0 for buildings and resource
    /// nodes); `bonus` sums the attacker bonuses whose `against` tag is in the
    /// target's tag set (unit tags, `building`, or `resource`). The body is then
    /// scaled by 125/100 from higher ground and 75/100 from lower ground, and the
    /// result is at least 1.
    pub fn compute_damage(
        &self,
        attacker: EntityId,
        target: EntityId,
        base_attack: i32,
        ranged: bool,
    ) -> i32 {
        match self.entities.get(attacker) {
            Some(entity) => {
                self.damage_from_def(entity.def, entity.pos, target, base_attack, ranged)
            }
            None => self.damage_inner(None, None, target, base_attack, ranged),
        }
    }

    /// Projectile form of [`World::compute_damage`]: the shooter may already be gone
    /// and only its definition, launch position and owner survive in the projectile.
    pub fn damage_from_def(
        &self,
        attacker_def: hf_core::DefId,
        attacker_pos: hf_core::Pos,
        target: EntityId,
        base_attack: i32,
        ranged: bool,
    ) -> i32 {
        self.damage_inner(
            Some(attacker_def),
            Some(attacker_pos),
            target,
            base_attack,
            ranged,
        )
    }

    fn damage_inner(
        &self,
        attacker_def: Option<hf_core::DefId>,
        attacker_pos: Option<hf_core::Pos>,
        target: EntityId,
        base_attack: i32,
        ranged: bool,
    ) -> i32 {
        let Some(target_entity) = self.entities.get(target) else {
            return base_attack.max(1);
        };
        let armor = match self.data.unit(target_entity.def) {
            Some(def) => self.unit_stat(
                target_entity.owner,
                def,
                if ranged {
                    Stat::ArmorPierce
                } else {
                    Stat::ArmorMelee
                },
            ),
            None => 0,
        };
        let target_unit = self.data.unit(target_entity.def);
        let target_building = self.data.building(target_entity.def);
        let target_node = self.data.node(target_entity.def);
        let mut bonus = 0i32;
        if let Some(def) = attacker_def.and_then(|def| self.data.unit(def)) {
            for entry in &def.bonuses {
                let matches = if let Some(unit) = target_unit {
                    unit.tags.iter().any(|tag| tag == &entry.against)
                } else if target_building.is_some() {
                    entry.against == "building"
                } else if target_node.is_some() {
                    entry.against == "resource"
                } else {
                    false
                };
                if matches {
                    bonus = bonus.saturating_add(entry.amount);
                }
            }
        }
        let body = base_attack.saturating_sub(armor).saturating_add(bonus);
        let scaled = match attacker_pos {
            Some(pos) => {
                let mine = i32::from(self.map.elevation(pos.tile()).unwrap_or(0));
                let theirs = i32::from(self.map.elevation(target_entity.pos.tile()).unwrap_or(0));
                if mine > theirs {
                    (i64::from(body) * 125 / 100) as i32
                } else if mine < theirs {
                    (i64::from(body) * 75 / 100) as i32
                } else {
                    body
                }
            }
            None => body,
        };
        scaled.max(1)
    }

    /// Stores every entity's current position as the previous-tick position used by
    /// the Trajectory lead. Called at the end of every `step`.
    pub fn snapshot_positions(&mut self) {
        let mut next = Vec::with_capacity(self.entities.len());
        for entity in self.entities.iter() {
            next.push((entity.id, entity.pos));
        }
        self.last_pos = next;
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{PlayerId, Pos, Tile};

    use crate::world::World;

    fn spawn(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> hf_core::EntityId {
        let def = world.data.unit_key(key).expect("unit key");
        world.spawn_unit(def, owner, pos).expect("spawn")
    }

    #[test]
    fn hostile_is_any_different_player() {
        let world = World::new(1);
        assert!(!world.hostile(PlayerId(0), PlayerId(0)));
        assert!(world.hostile(PlayerId(0), PlayerId(1)));
        assert!(world.hostile(PlayerId(1), PlayerId(0)));
        assert!(world.hostile(PlayerId(0), PlayerId::NATURE));
    }

    #[test]
    fn armor_and_bonus_against_tags() {
        let mut world = World::new(2);
        let levy = spawn(&mut world, "levy", PlayerId(0), Pos::new(0, 0));
        let target = spawn(&mut world, "levy", PlayerId(1), Pos::new(1000, 0));
        assert_eq!(world.compute_damage(levy, target, 5, false), 5);
        assert_eq!(world.compute_damage(levy, target, 5, true), 5);

        // Footman has 1 pierce armor: melee is unarmoured, ranged loses 1.
        world.entities.get_mut(target).expect("target").def =
            world.data.unit_key("footman").expect("footman");
        assert_eq!(world.compute_damage(levy, target, 5, false), 5);
        assert_eq!(world.compute_damage(levy, target, 5, true), 4);

        // Spear Levy deals +12 against mounted targets.
        let spear = spawn(&mut world, "spear_levy", PlayerId(0), Pos::new(0, 0));
        let knight = spawn(&mut world, "knight", PlayerId(1), Pos::new(2000, 0));
        assert_eq!(world.compute_damage(spear, knight, 3, false), 13);
        // Knight melee armor 2, no bonus against infantry: 3 - 2 = 1.
        assert_eq!(world.compute_damage(spear, target, 3, false), 3);
    }

    #[test]
    fn elevation_scales_damage_and_never_drops_below_one() {
        let mut world = World::new(3);
        for y in 0..2u16 {
            for x in 0..2u16 {
                world.map.set_elevation(Tile { x, y }, 0);
            }
        }
        for x in 10..12u16 {
            world.map.set_elevation(Tile { x, y: 10 }, 2);
        }
        let low = spawn(&mut world, "levy", PlayerId(0), Pos::new(500, 500));
        let high = spawn(&mut world, "levy", PlayerId(1), Pos::new(10_500, 10_500));
        assert_eq!(world.compute_damage(low, high, 8, false), 6);
        assert_eq!(world.compute_damage(high, low, 8, false), 10);
        // Armor larger than attack still leaves at least 1 on lower ground.
        assert_eq!(world.compute_damage(low, high, 1, false), 1);
    }

    #[test]
    fn buildings_and_nodes_use_zero_armor_and_own_tags() {
        let mut world = World::new(4);
        let ram = spawn(&mut world, "ram", PlayerId(0), Pos::new(0, 0));
        let wall = world
            .data
            .building_key("palisade")
            .and_then(|def| world.spawn_building(def, PlayerId(1), Tile { x: 5, y: 5 }))
            .expect("palisade");
        // Ram: attack 3, +120 against buildings.
        assert_eq!(world.compute_damage(ram, wall, 3, false), 123);
        let tree = world
            .data
            .node_key("tree")
            .and_then(|def| world.spawn_resource(def, Tile { x: 8, y: 8 }))
            .expect("tree");
        assert_eq!(world.compute_damage(ram, tree, 3, false), 3);
    }
}
