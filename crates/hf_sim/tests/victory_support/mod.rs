#![allow(dead_code)]

use hf_sim::systems::victory;
use hf_sim::{EntityId, PlayerId, Pos, SimEvent, Tile, World};

pub const P0: PlayerId = PlayerId(0);
pub const P1: PlayerId = PlayerId(1);
pub const P2: PlayerId = PlayerId(2);

/// Runs victory evaluation at the next multiple-of-20 tick and advances time.
pub fn eval_next(world: &mut World) -> Option<SimEvent> {
    let event = victory::run(world);
    world.tick += 20;
    event
}

pub fn activate_only(world: &mut World, players: &[PlayerId]) {
    for player in &mut world.players {
        player.active = players.contains(&player.id);
    }
}

pub fn spawn_settler(world: &mut World, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("settler spawns")
}

pub fn set_build_ticks(world: &mut World, id: EntityId, ticks: u32) {
    let entity = world.entities.get_mut(id).expect("building alive");
    entity
        .building
        .as_mut()
        .expect("building state")
        .build_ticks_left = ticks;
}
