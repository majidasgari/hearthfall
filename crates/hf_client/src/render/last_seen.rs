//! Remembered enemy buildings in explored fog (task 10.2).
//!
//! Vision only tells the local player what is on a currently visible tile.
//! An enemy building that was seen once stays on the map in explored tiles, so
//! the client remembers its definition and last visible position and draws it
//! dimmed while the tile is out of sight again (SPEC 5.8: "Explored tiles show
//! buildings as last seen").

use std::collections::BTreeMap;

use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_sim::{Entity, World};
use macroquad::prelude::Color;

use crate::assets::Atlas;
use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// The atlas holds building stages 0..=2; stage 2 is the finished building.
const FINISHED_STAGE: u8 = 2;
/// The local footprint centre of a generated building frame sits this many
/// source pixels below the frame's own centre (matches `render::objects`).
const FOOTPRINT_CENTRE_OFFSET: f32 = 16.0;
/// Remembered buildings are drawn at 40% opacity.
const DIMMED: Color = Color::new(1.0, 1.0, 1.0, 0.4);

/// Enemy buildings last seen while their tile was visible to the local player.
#[derive(Default)]
pub struct LastSeen {
    seen: BTreeMap<EntityId, (DefId, Pos)>,
}

impl LastSeen {
    /// An empty memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Refreshes the memory from the current world state.
    ///
    /// Every enemy building on a tile currently visible to `me` is recorded
    /// with its definition and position. A remembered building whose tile is
    /// visible again but which no longer exists there (destroyed while in
    /// sight) is forgotten; entries in fog stay as they were last seen.
    pub fn update(&mut self, world: &World, me: PlayerId) {
        for entity in world.entities.iter() {
            if is_enemy_building(world, me, entity) && world.is_visible(me, entity.pos.tile()) {
                self.seen.insert(entity.id, (entity.def, entity.pos));
            }
        }
        self.seen.retain(|&id, &mut (def, pos)| {
            let Some(entity) = world.entities.get(id) else {
                return !world.is_visible(me, pos.tile());
            };
            if entity.owner == me {
                return false;
            }
            if !world.is_visible(me, pos.tile()) {
                return true;
            }
            entity.def == def && entity.pos == pos && is_enemy_building(world, me, entity)
        });
    }

    /// Draws remembered enemy buildings dimmed in explored-but-not-visible
    /// tiles. Buildings on currently visible tiles are drawn normally by
    /// `render::objects`; tiles that are still unexplored show nothing.
    pub fn draw(&self, world: &World, me: PlayerId, atlas: &Atlas, cam: &Camera, vp: (f32, f32)) {
        for draw in self.draw_candidates(world, me, cam, vp) {
            if atlas.frame(&draw.key).is_none() {
                continue;
            }
            let cy = draw.sy - FOOTPRINT_CENTRE_OFFSET * cam.zoom;
            atlas.draw(&draw.key, draw.sx, cy, cam.zoom, DIMMED);
        }
    }

    /// Remembered buildings whose tile is explored but not currently visible,
    /// in painter's order (screen y, then [`EntityId`] as the tie-break).
    fn draw_candidates(
        &self,
        world: &World,
        me: PlayerId,
        cam: &Camera,
        vp: (f32, f32),
    ) -> Vec<RememberedDraw> {
        let mut draws = Vec::new();
        for (&id, &(def, pos)) in &self.seen {
            let tile = pos.tile();
            if !remembered_in_fog(world.is_explored(me, tile), world.is_visible(me, tile)) {
                continue;
            }
            let Some(building) = world.data.building(def) else {
                continue;
            };
            let key = format!("building/{}/{FINISHED_STAGE}/0", building.key);
            let iso = pos_to_iso(pos.x, pos.y);
            let (sx, sy) = cam.screen_of(iso, vp);
            draws.push(RememberedDraw { sy, id, sx, key });
        }
        draws.sort_by(|a, b| a.sy.total_cmp(&b.sy).then_with(|| a.id.cmp(&b.id)));
        draws
    }

    /// Remembered `(def, pos)` of `id`, if any.
    pub fn get(&self, id: EntityId) -> Option<(DefId, Pos)> {
        self.seen.get(&id).copied()
    }

    /// Number of remembered buildings.
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// True when nothing is remembered.
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// One dimmed building queued for the fog pass.
struct RememberedDraw {
    sy: f32,
    id: EntityId,
    sx: f32,
    key: String,
}

/// True for a live enemy building that can be remembered and drawn.
fn is_enemy_building(world: &World, me: PlayerId, entity: &Entity) -> bool {
    entity.owner != me
        && entity.building.is_some()
        && entity.hp > 0
        && world.data.building(entity.def).is_some()
}

/// True when a remembered building at this tile should be drawn dimmed: the
/// tile is explored but not visible right now.
fn remembered_in_fog(explored: bool, visible: bool) -> bool {
    explored && !visible
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::Tile;

    const ME: PlayerId = PlayerId(0);
    const ENEMY: PlayerId = PlayerId(1);

    fn spawn_building(world: &mut World, owner: PlayerId, tile: Tile) -> EntityId {
        let def = world
            .data
            .building_key("watchtower")
            .expect("watchtower def");
        world
            .spawn_building(def, owner, tile)
            .expect("watchtower spawns")
    }

    fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
        let def = world.data.unit_key(key).expect("unit def");
        world
            .spawn_unit(def, owner, Pos::tile_center(tile))
            .expect("unit spawns")
    }

    /// Writes one vision cell directly, allocating an all-zero grid first.
    fn set_vision(world: &mut World, player: PlayerId, tile: Tile, state: u8) {
        let width = usize::from(world.map.width());
        let height = usize::from(world.map.height());
        let slot = &mut world.players[player.index()];
        if slot.vision.len() != width * height {
            slot.vision = vec![0; width * height];
        }
        slot.vision[usize::from(tile.y) * width + usize::from(tile.x)] = state;
    }

    #[test]
    fn visible_enemy_building_is_remembered() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_building(&mut world, ENEMY, tile);
        let pos = world.entities.get(id).expect("tower is live").pos;
        let def = world.entities.get(id).expect("tower is live").def;

        let mut memory = LastSeen::new();
        assert!(memory.is_empty());
        memory.update(&world, ME);
        assert!(memory.is_empty(), "nothing is visible yet");

        world.reveal_owner_tiles(ME, pos.tile(), 0);
        memory.update(&world, ME);
        assert_eq!(memory.get(id), Some((def, pos)));
        assert_eq!(memory.len(), 1);
        assert!(!memory.is_empty());
        assert!(!remembered_in_fog(true, true));
        assert!(remembered_in_fog(true, false));
        assert!(!remembered_in_fog(false, false));
    }

    #[test]
    fn own_buildings_and_visible_units_are_not_remembered() {
        let mut world = World::new(7);
        let own = spawn_building(&mut world, ME, Tile { x: 10, y: 10 });
        let enemy_unit = spawn_unit(&mut world, "levy", ENEMY, Tile { x: 20, y: 20 });
        let enemy_building = spawn_building(&mut world, ENEMY, Tile { x: 30, y: 30 });
        world.reveal_owner_tiles(ME, Tile { x: 10, y: 10 }, 20);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert_eq!(memory.get(own), None);
        assert_eq!(memory.get(enemy_unit), None);
        assert!(memory.get(enemy_building).is_some());
        assert_eq!(memory.len(), 1);
    }

    #[test]
    fn neutral_resource_nodes_are_not_remembered() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let def = world.data.node_key("tree").expect("tree def");
        let tree = world.spawn_resource(def, tile).expect("tree spawns");
        world.reveal_owner_tiles(ME, tile, 0);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert!(memory.is_empty());
        assert_eq!(memory.get(tree), None);
    }

    #[test]
    fn fogged_building_stays_remembered_as_last_seen() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_building(&mut world, ENEMY, tile);
        let pos = world.entities.get(id).expect("tower is live").pos;
        world.reveal_owner_tiles(ME, pos.tile(), 0);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1);

        // The vision pass downgrades visible tiles to explored-only.
        set_vision(&mut world, ME, pos.tile(), 1);
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1, "fog keeps the last seen building");
        assert!(memory.get(id).is_some());
    }

    #[test]
    fn destroyed_building_is_forgotten_when_its_tile_is_visible_again() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_building(&mut world, ENEMY, tile);
        let pos = world.entities.get(id).expect("tower is live").pos;
        world.reveal_owner_tiles(ME, pos.tile(), 0);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1);

        // Fog hides the destruction; the memory survives while the tile is fogged.
        set_vision(&mut world, ME, pos.tile(), 1);
        world.entities.remove(id).expect("tower removed");
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1);

        // Seeing the empty tile again removes the ghost.
        set_vision(&mut world, ME, pos.tile(), 2);
        memory.update(&world, ME);
        assert!(memory.is_empty());
        assert_eq!(memory.get(id), None);
    }

    #[test]
    fn live_building_on_a_visible_tile_keeps_its_entry() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_building(&mut world, ENEMY, tile);
        let pos = world.entities.get(id).expect("tower is live").pos;
        let def = world.entities.get(id).expect("tower is live").def;
        world.reveal_owner_tiles(ME, pos.tile(), 0);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        // A live building on a visible tile is refreshed, not dropped.
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1);
        assert_eq!(memory.get(id), Some((def, pos)));
    }

    #[test]
    fn dead_or_invalid_building_is_purged_on_a_visible_tile() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_building(&mut world, ENEMY, tile);
        let pos = world.entities.get(id).expect("tower is live").pos;
        world.reveal_owner_tiles(ME, pos.tile(), 0);

        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1);

        world.entities.get_mut(id).expect("tower is live").hp = 0;
        memory.update(&world, ME);
        assert!(memory.is_empty(), "a dead building is not remembered");

        world.entities.get_mut(id).expect("tower is live").hp = 1000;
        memory.update(&world, ME);
        assert_eq!(memory.len(), 1, "a live building is recorded again");

        world.entities.get_mut(id).expect("tower is live").building = None;
        memory.update(&world, ME);
        assert!(
            memory.is_empty(),
            "an entity that is no building is dropped"
        );
    }

    #[test]
    fn own_building_entry_is_removed_even_in_fog() {
        let mut world = World::new(7);
        let tile = Tile { x: 10, y: 10 };
        let id = spawn_building(&mut world, ME, tile);
        let entity = world.entities.get(id).expect("own building is live");
        let (def, pos) = (entity.def, entity.pos);
        set_vision(&mut world, ME, pos.tile(), 1);

        let mut memory = LastSeen::new();
        memory.seen.insert(id, (def, pos));
        memory.update(&world, ME);
        assert!(memory.is_empty(), "own buildings are never remembered");
    }

    #[test]
    fn draw_candidates_cover_only_explored_fog_in_painter_order() {
        let mut world = World::new(7);
        let tiles = [
            Tile { x: 30, y: 30 }, // larger screen y, lowest id
            Tile { x: 20, y: 20 },
            Tile { x: 19, y: 21 }, // same screen y as (20,20), higher id
            Tile { x: 22, y: 22 }, // visible again: objects pass draws it
            Tile { x: 23, y: 23 }, // unexplored: nothing is drawn
        ];
        let mut ids = Vec::new();
        for &tile in &tiles {
            ids.push(spawn_building(&mut world, ENEMY, tile));
            world.reveal_owner_tiles(ME, tile, 0);
        }
        let mut memory = LastSeen::new();
        memory.update(&world, ME);
        assert_eq!(memory.len(), tiles.len());

        for (&tile, state) in tiles.iter().zip([1u8, 1, 1, 2, 0]) {
            set_vision(&mut world, ME, tile, state);
        }
        memory.update(&world, ME);
        assert_eq!(memory.len(), tiles.len(), "fog keeps every entry");

        // An unknown definition is skipped rather than panicking or drawing.
        let unknown = EntityId {
            index: 9_999,
            generation: 1,
        };
        memory
            .seen
            .insert(unknown, (DefId(9_999), Pos::tile_center(tiles[0])));

        let cam = Camera::new(0.0, 0.0);
        let draws = memory.draw_candidates(&world, ME, &cam, (1280.0, 720.0));
        let drawn: Vec<EntityId> = draws.iter().map(|draw| draw.id).collect();
        assert_eq!(drawn, vec![ids[1], ids[2], ids[0]]);
        let watchtower = draws.iter().all(|d| d.key == "building/watchtower/2/0");
        assert!(watchtower);
    }

    #[test]
    fn remembered_flag_matches_the_vision_rules() {
        assert!(
            !remembered_in_fog(true, true),
            "visible tiles draw normally"
        );
        assert!(remembered_in_fog(true, false), "explored fog draws dimmed");
        assert!(!remembered_in_fog(false, false), "unexplored is hidden");
        assert!(!remembered_in_fog(false, true), "visible implies explored");
    }
}
