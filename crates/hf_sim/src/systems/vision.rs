//! Vision (task 10.1): rebuilds each active player's fog-of-war grid.
//!
//! A tile is `0` unexplored, `1` explored (seen at least once) or `2` visible
//! (seen right now). Every entity owned by the player reveals the Chebyshev
//! square of its sight around its tile; sight 0 reveals nothing.

use hf_data::Stat;

use crate::entity::Entity;
use crate::world::World;

/// Vision is refreshed every this many ticks (0.2 s at 20 ticks per second).
pub const VISION_INTERVAL_TICKS: u32 = 4;

/// Refreshes the vision grid of every active player, in player order.
///
/// Called by `World::step` when `tick % VISION_INTERVAL_TICKS == 0`.
pub fn run(world: &mut World) {
    let width = usize::from(world.map.width());
    let height = usize::from(world.map.height());
    let len = width * height;
    for index in 0..world.players.len() {
        if !world.players[index].active {
            continue;
        }
        let me = world.players[index].id;
        // Sight values are read before the vision grid is borrowed mutably.
        let sources: Vec<(crate::Tile, i32)> = world
            .entities
            .iter()
            .filter(|entity| entity.owner == me)
            .filter_map(|entity| {
                let sight = sight_of(world, entity);
                (sight > 0).then(|| (entity.pos.tile(), sight))
            })
            .collect();
        let player = &mut world.players[index];
        if player.vision.len() != len {
            player.vision = vec![0; len];
        }
        for cell in &mut player.vision {
            if *cell == 2 {
                *cell = 1;
            }
        }
        for (tile, sight) in sources {
            world.reveal_owner_tiles(me, tile, sight);
        }
    }
}

/// Sight radius of `entity`, in tiles.
///
/// Units use their (technology-modified) `SightTiles` stat; buildings use
/// `def.sight`; resource nodes have no sight. Fields carry both a building and
/// a resource state and are treated as player-owned resource nodes (sight 0),
/// as the phase contract lists them among the nodes owned by the player.
fn sight_of(world: &World, entity: &Entity) -> i32 {
    if let Some(def) = world.data.unit(entity.def) {
        return world.unit_stat(entity.owner, def, Stat::SightTiles).max(0);
    }
    if entity.resource.is_some() {
        return 0;
    }
    world
        .data
        .building(entity.def)
        .map_or(0, |def| i32::from(def.sight))
}
