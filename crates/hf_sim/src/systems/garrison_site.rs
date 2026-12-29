//! Building-based garrison targets: footprint distance, capacity and validation.

use hf_core::{EntityId, PlayerId, Pos, Tile};

use crate::world::{World, building_footprint, building_origin};

/// Rectangle of tiles covered by a building footprint.
pub(super) struct Footprint {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl Footprint {
    /// Footprint of a building, or `None` when it has no building definition.
    pub(super) fn of(world: &World, building: EntityId) -> Option<Self> {
        let entity = world.entities.get(building)?;
        let def = world.data.building(entity.def)?;
        let origin = building_origin(def, entity.pos)?;
        let (top_left, bottom_right) = building_footprint(def, origin);
        Some(Self {
            min_x: top_left.x.into(),
            min_y: top_left.y.into(),
            max_x: bottom_right.x.into(),
            max_y: bottom_right.y.into(),
        })
    }

    /// Chebyshev tile distance from `tile` to the nearest footprint tile.
    pub(super) fn distance(&self, tile: Tile) -> i32 {
        let x = i32::from(tile.x);
        let y = i32::from(tile.y);
        let dx = (self.min_x - x).max(x - self.max_x).max(0);
        let dy = (self.min_y - y).max(y - self.max_y).max(0);
        dx.max(dy)
    }
}

/// A complete own building that accepts units, with its capacity.
pub(super) struct GarrisonSite {
    pub(super) pos: Pos,
    pub(super) capacity: usize,
    pub(super) footprint: Footprint,
}

/// Validates a Garrison or Town Bell target: own, complete, `garrison > 0`.
pub(super) fn garrison_site(
    world: &World,
    issuer: PlayerId,
    building: EntityId,
) -> Option<GarrisonSite> {
    let entity = world.entities.get(building)?;
    let state = entity.building.as_ref()?;
    let def = world.data.building(entity.def)?;
    if entity.owner != issuer || !state.is_complete() || def.garrison == 0 {
        return None;
    }
    Some(GarrisonSite {
        pos: entity.pos,
        capacity: usize::from(def.garrison),
        footprint: Footprint::of(world, building)?,
    })
}
