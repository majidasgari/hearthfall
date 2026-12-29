//! Placement, footprint and population queries on [`World`].

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};

use crate::path::MoveLayer;
use crate::world::{World, building_footprint, building_origin};

impl World {
    /// True when a building of `def` may be placed with its top-left tile at `tile`.
    ///
    /// `def` must be a building. The whole footprint must lie on the map, every
    /// footprint tile must be passable on the land grid (terrain, no blocking
    /// resource and no building footprint) and no tile may overlap an existing
    /// building (including walkable fields, whose footprints the land grid does
    /// not block).
    pub fn can_place(&self, def: DefId, tile: Tile) -> bool {
        let Some(building) = self.data.building(def) else {
            return false;
        };
        let (top_left, bottom_right) = building_footprint(building, tile);
        if !self.map.in_bounds(top_left) || !self.map.in_bounds(bottom_right) {
            return false;
        }
        let grid = self.pass_grid(MoveLayer::Land);
        for y in top_left.y..=bottom_right.y {
            for x in top_left.x..=bottom_right.x {
                let current = Tile { x, y };
                if !grid.get(current) || self.building_at(current).is_some() {
                    return false;
                }
            }
        }
        true
    }

    /// The building whose footprint covers `tile`, in entity slot order.
    pub fn building_at(&self, tile: Tile) -> Option<EntityId> {
        for entity in self.entities.iter() {
            if entity.building.is_none() {
                continue;
            }
            let Some(def) = self.data.building(entity.def) else {
                continue;
            };
            let Some(origin) = building_origin(def, entity.pos) else {
                continue;
            };
            let (top_left, bottom_right) = building_footprint(def, origin);
            if tile.x >= top_left.x
                && tile.x <= bottom_right.x
                && tile.y >= top_left.y
                && tile.y <= bottom_right.y
            {
                return Some(entity.id);
            }
        }
        None
    }

    /// Centre of the tile directly below a building's footprint, clamped into
    /// the map. Used for trained units and rally points.
    pub fn spawn_point_for(&self, id: EntityId) -> Option<Pos> {
        let entity = self.entities.get(id)?;
        let def = self.data.building(entity.def)?;
        let origin = building_origin(def, entity.pos)?;
        let x = i32::from(origin.x) + i32::from(def.w) / 2;
        let y = i32::from(origin.y) + i32::from(def.h);
        let max_x = i32::from(self.map.width().saturating_sub(1));
        let max_y = i32::from(self.map.height().saturating_sub(1));
        Some(Pos::tile_center(Tile {
            x: x.clamp(0, max_x) as u16,
            y: y.clamp(0, max_y) as u16,
        }))
    }

    /// Population used by `player`: own entities with unit state and no resource.
    ///
    /// Resource animals and carcasses carry both unit and resource state and are
    /// therefore excluded.
    pub fn pop_used(&self, player: PlayerId) -> u16 {
        let mut used = 0u16;
        for entity in self.entities.iter() {
            if entity.owner == player && entity.unit.is_some() && entity.resource.is_none() {
                used = used.saturating_add(1);
            }
        }
        used
    }

    /// Population cap of `player`: the lower of `pop_limit` and the sum of the
    /// `pop` values of the player's complete buildings.
    pub fn pop_cap(&self, player: PlayerId) -> u16 {
        let limit = self.player(player).map_or(0, |player| player.pop_limit);
        let mut total = 0u16;
        for entity in self.entities.iter() {
            if entity.owner != player {
                continue;
            }
            let Some(building) = entity.building.as_ref() else {
                continue;
            };
            if !building.is_complete() {
                continue;
            }
            if let Some(def) = self.data.building(entity.def) {
                total = total.saturating_add(def.pop);
            }
        }
        total.min(limit)
    }
}
