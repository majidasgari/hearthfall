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
        let shore_only = building
            .special
            .iter()
            .any(|special| special == "shore_only");
        if shore_only {
            return self.can_place_shore(building, top_left, bottom_right);
        }
        if crate::apply_naval::is_water_building(building) {
            let grid = self.pass_grid(MoveLayer::Water);
            return footprint_free(self, &grid, top_left, bottom_right);
        }
        let grid = self.pass_grid(MoveLayer::Land);
        footprint_free(self, &grid, top_left, bottom_right)
    }

    /// True when any live, ungarrisoned unit stands on the footprint of
    /// `building` placed with its top-left tile at `tile`.
    pub(crate) fn footprint_has_unit(&self, building: &hf_data::BuildingDef, tile: Tile) -> bool {
        let (top_left, bottom_right) = building_footprint(building, tile);
        self.entities.iter().any(|entity| {
            let Some(unit) = entity.unit.as_ref() else {
                return false;
            };
            if unit.garrisoned.is_some() || self.data.unit(entity.def).is_none() {
                return false;
            }
            let at = entity.pos.tile();
            at.x >= top_left.x
                && at.x <= bottom_right.x
                && at.y >= top_left.y
                && at.y <= bottom_right.y
        })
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
        if def.special.iter().any(|special| special == "shore_only") {
            return self.shore_spawn_tile(def, origin).map(Pos::tile_center);
        }
        let x = i32::from(origin.x) + i32::from(def.w) / 2;
        let y = i32::from(origin.y) + i32::from(def.h);
        let max_x = i32::from(self.map.width().saturating_sub(1));
        let max_y = i32::from(self.map.height().saturating_sub(1));
        Some(Pos::tile_center(Tile {
            x: x.clamp(0, max_x) as u16,
            y: y.clamp(0, max_y) as u16,
        }))
    }

    /// True when the footprint is made only of water tiles and the ring touches land.
    fn can_place_shore(
        &self,
        building: &hf_data::BuildingDef,
        top_left: Tile,
        bottom_right: Tile,
    ) -> bool {
        let water = self.pass_grid(MoveLayer::Water);
        for y in top_left.y..=bottom_right.y {
            for x in top_left.x..=bottom_right.x {
                let current = Tile { x, y };
                if !self
                    .map
                    .terrain(current)
                    .is_some_and(crate::map::Terrain::is_water)
                    || !water.get(current)
                    || self.building_at(current).is_some()
                {
                    return false;
                }
            }
        }
        let _ = building;
        let land = self.pass_grid(MoveLayer::Land);
        let min_x = i32::from(top_left.x) - 1;
        let min_y = i32::from(top_left.y) - 1;
        let max_x = i32::from(bottom_right.x) + 1;
        let max_y = i32::from(bottom_right.y) + 1;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if x >= i32::from(top_left.x)
                    && x <= i32::from(bottom_right.x)
                    && y >= i32::from(top_left.y)
                    && y <= i32::from(bottom_right.y)
                {
                    continue;
                }
                if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y))
                    && land.get(Tile { x, y })
                {
                    return true;
                }
            }
        }
        false
    }

    /// First passable-water tile on the footprint ring, NE clockwise.
    fn shore_spawn_tile(&self, building: &hf_data::BuildingDef, origin: Tile) -> Option<Tile> {
        let (top_left, bottom_right) = building_footprint(building, origin);
        let water = self.pass_grid(MoveLayer::Water);
        let mut candidates: Vec<(i32, i32)> = Vec::new();
        let (x0, y0) = (i32::from(top_left.x), i32::from(top_left.y));
        let (x1, y1) = (i32::from(bottom_right.x), i32::from(bottom_right.y));
        candidates.push((x1 + 1, y0 - 1));
        for y in y0..=y1 {
            candidates.push((x1 + 1, y));
        }
        candidates.push((x1 + 1, y1 + 1));
        for x in (x0..=x1).rev() {
            candidates.push((x, y1 + 1));
        }
        candidates.push((x0 - 1, y1 + 1));
        for y in (y0..=y1).rev() {
            candidates.push((x0 - 1, y));
        }
        candidates.push((x0 - 1, y0 - 1));
        for x in x0..=x1 {
            candidates.push((x, y0 - 1));
        }
        for (x, y) in candidates {
            if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                let tile = Tile { x, y };
                if self.map.in_bounds(tile) && water.get(tile) && self.building_at(tile).is_none() {
                    return Some(tile);
                }
            }
        }
        None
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

/// True when every footprint tile is passable on `grid` and not occupied by a building.
fn footprint_free(
    world: &World,
    grid: &crate::path::PassGrid,
    top_left: Tile,
    bottom_right: Tile,
) -> bool {
    for y in top_left.y..=bottom_right.y {
        for x in top_left.x..=bottom_right.x {
            let current = Tile { x, y };
            if !grid.get(current) || world.building_at(current).is_some() {
                return false;
            }
        }
    }
    true
}
