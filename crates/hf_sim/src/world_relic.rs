//! Relic spawning helper on [`World`] (task 14.2).

use hf_core::{EntityId, Tile};

use crate::world::World;

impl World {
    /// Spawns a relic marker node on `tile`, returning its id.
    ///
    /// Returns `None` when the tile is off-map or the `relic` node is missing.
    pub fn spawn_relic(&mut self, tile: Tile) -> Option<EntityId> {
        let def = self.data.node_key("relic")?;
        let id = self.spawn_resource(def, tile)?;
        if let Some(entity) = self.entities.get_mut(id)
            && let Some(resource) = entity.resource.as_mut()
        {
            resource.remaining = 0;
            resource.max = 0;
            resource.animal = false;
            resource.owner = None;
        }
        Some(id)
    }
}
