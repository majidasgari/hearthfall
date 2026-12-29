//! Faction and stealth queries on `World`.

use hf_core::{DefId, EntityId, PlayerId, Tile};

use crate::world::World;

impl World {
    /// Team number of `player`; defaults to the player slot index.
    pub fn team_of(&self, player: PlayerId) -> u8 {
        self.player(player).map_or(player.0, |p| p.team)
    }

    /// Assigns faction `faction_key` to `player`, returning false when the
    /// player or faction key is unknown.
    pub fn set_faction(&mut self, player: PlayerId, faction_key: &str) -> bool {
        if self.player(player).is_none() {
            return false;
        }
        let Some(faction) = self.data.faction_key(faction_key) else {
            return false;
        };
        if let Some(entry) = self.players.get_mut(player.index()) {
            entry.faction = Some(faction);
            true
        } else {
            false
        }
    }

    /// Faction that uniquely owns `def`, if any.
    pub fn faction_for_def(&self, def: DefId) -> Option<DefId> {
        self.data.factions().find_map(|faction| {
            (def == faction.unit
                || def == faction.unit_upgrade
                || def == faction.tech_3
                || def == faction.tech_4)
                .then_some(faction.def_id)
        })
    }

    /// True when `owner` may use `def`: faction-owned defs require membership,
    /// all other defs are allowed.
    pub fn faction_allows_def(&self, owner: PlayerId, def: DefId) -> bool {
        match self.faction_for_def(def) {
            Some(faction) => self
                .player(owner)
                .is_some_and(|player| player.faction == Some(faction)),
            None => true,
        }
    }

    /// True when `entity` is a stationary Briar Stalker on a tree-adjacent tile.
    pub fn is_stationary_stealthed(&self, entity: EntityId) -> bool {
        let Some(entity) = self.entities.get(entity) else {
            return false;
        };
        let Some(unit) = entity.unit.as_ref() else {
            return false;
        };
        if unit.moving {
            return false;
        }
        let Some(def) = self.data.unit(entity.def) else {
            return false;
        };
        if !def
            .special
            .iter()
            .any(|special| special == "stealth_forest")
        {
            return false;
        }
        let tile = entity.pos.tile();
        let mut found = false;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (Ok(x), Ok(y)) = (
                    u16::try_from(i32::from(tile.x) + dx),
                    u16::try_from(i32::from(tile.y) + dy),
                ) else {
                    continue;
                };
                let neighbor = Tile { x, y };
                for other in self.entities.iter() {
                    if other.pos.tile() != neighbor {
                        continue;
                    }
                    if let Some(resource) = other.resource.as_ref()
                        && self
                            .data
                            .node(resource.node)
                            .is_some_and(|node| node.key == "tree")
                    {
                        found = true;
                        break;
                    }
                }
                if found {
                    break;
                }
            }
            if found {
                break;
            }
        }
        found
    }
}
