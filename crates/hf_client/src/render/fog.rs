//! Fog-of-war overlay for the map view (task 10.1/10.2).
//!
//! Unexplored tiles are covered by an opaque dark diamond, explored-but-not-
//! visible tiles by a translucent one, and currently visible tiles by nothing.

use hf_core::{EntityId, PlayerId, Tile};
use hf_sim::World;
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::{diamond_points, tile_center_iso};

/// Colour painted over a tile that has never been explored.
const UNEXPLORED_FOG: Color = Color::new(0.02, 0.02, 0.03, 1.0);
/// Colour painted over a tile that was explored but is not visible now.
const EXPLORED_FOG: Color = Color::new(0.02, 0.02, 0.03, 0.55);

/// Fog colour for a tile given whether it is currently visible or was explored.
///
/// A visible tile is never fogged, even if the `explored` flag is not set. This
/// maps the vision grid values to the overlay: `0` (unexplored) becomes the
/// opaque colour, `1` (explored) the translucent one, and `2` (visible) nothing.
fn fog_color(visible: bool, explored: bool) -> Option<Color> {
    if visible {
        None
    } else if explored {
        Some(EXPLORED_FOG)
    } else {
        Some(UNEXPLORED_FOG)
    }
}

/// Draws the fog overlay for `me` over every map tile visible through `cam`.
///
/// Tiles outside the map bounds are skipped, as are currently visible tiles.
/// The diamond geometry matches `render::terrain` exactly: tile centre in
/// isometric space, the four corners scaled about the centre by the camera
/// zoom, then two triangles so neighbouring diamonds share an edge.
pub fn draw_fog(world: &World, me: PlayerId, cam: &Camera, vp: (f32, f32)) {
    let width = world.map.width();
    let height = world.map.height();
    if width == 0 || height == 0 {
        return;
    }
    let (first, last) = cam.visible_tiles(vp);
    // Intersect the viewport bounds with the map, exactly like the terrain
    // renderer, so panning far away cannot walk millions of missing tiles.
    let x0 = u32::from(first.x);
    let y0 = u32::from(first.y);
    let x1 = u32::from(last.x).min(u32::from(width - 1));
    let y1 = u32::from(last.y).min(u32::from(height - 1));
    if x0 > x1 || y0 > y1 {
        return;
    }
    // Same painter's order as the terrain fills: ascending `x + y`, then `x`.
    for sum in (x0 + y0)..=(x1 + y1) {
        let start = x0.max(sum.saturating_sub(y1));
        let end = x1.min(sum.saturating_sub(y0));
        for x in start..=end {
            let y = sum - x;
            // Both coordinates come from the clamped u16 bounds.
            let tile = Tile {
                x: x as u16,
                y: y as u16,
            };
            let Some(color) = fog_color(world.is_visible(me, tile), world.is_explored(me, tile))
            else {
                continue;
            };
            let centre = cam.screen_of(tile_center_iso(tile), vp);
            let points = scaled_diamond(centre, cam.zoom);
            draw_triangle(
                to_vec2(points[0]),
                to_vec2(points[1]),
                to_vec2(points[2]),
                color,
            );
            draw_triangle(
                to_vec2(points[0]),
                to_vec2(points[2]),
                to_vec2(points[3]),
                color,
            );
        }
    }
}

/// True when `id` should be drawn for `me`.
///
/// Own entities are always drawn. Every other owner, including other players
/// and nature's resource nodes and animals, is drawn only while its tile is
/// currently visible to `me`. Unknown and stale ids are never visible.
pub fn entity_visible(world: &World, me: PlayerId, id: EntityId) -> bool {
    let Some(entity) = world.entities.get(id) else {
        return false;
    };
    if entity.owner == me {
        return true;
    }
    world.is_visible(me, entity.pos.tile())
}

/// Diamond corners of the tile centred at `centre`, scaled about that centre
/// by `zoom`.
fn scaled_diamond(centre: (f32, f32), zoom: f32) -> [(f32, f32); 4] {
    diamond_points(centre.0, centre.1).map(|p| {
        (
            centre.0 + (p.0 - centre.0) * zoom,
            centre.1 + (p.1 - centre.1) * zoom,
        )
    })
}

/// Converts a point pair to macroquad's vector type.
fn to_vec2(p: (f32, f32)) -> Vec2 {
    Vec2::new(p.0, p.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::Pos;

    const ME: PlayerId = PlayerId(0);
    const ENEMY: PlayerId = PlayerId(1);

    fn spawn_settler(world: &mut World, owner: PlayerId, tile: Tile) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler definition");
        world
            .spawn_unit(def, owner, Pos::tile_center(tile))
            .expect("settler spawns on the map")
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
    fn fog_color_maps_every_vision_state() {
        let unexplored = fog_color(false, false).expect("unexplored tiles are fogged");
        assert_eq!(unexplored, Color::new(0.02, 0.02, 0.03, 1.0));
        let explored = fog_color(false, true).expect("explored tiles are fogged");
        assert_eq!(explored, Color::new(0.02, 0.02, 0.03, 0.55));
        assert_eq!(fog_color(true, true), None);
        // Visible always wins, even with a missing explored flag.
        assert_eq!(fog_color(true, false), None);
    }

    #[test]
    fn fog_color_follows_the_world_vision_grid() {
        let mut world = World::new(7);
        let tiles = [
            (Tile { x: 3, y: 3 }, 0u8, Some(UNEXPLORED_FOG)),
            (Tile { x: 4, y: 3 }, 1, Some(EXPLORED_FOG)),
            (Tile { x: 5, y: 3 }, 2, None),
        ];
        for &(tile, state, _) in &tiles {
            set_vision(&mut world, ME, tile, state);
        }
        for &(tile, _, expected) in &tiles {
            let color = fog_color(world.is_visible(ME, tile), world.is_explored(ME, tile));
            assert_eq!(color, expected, "tile ({},{})", tile.x, tile.y);
        }
        // An empty vision grid makes every tile unexplored.
        let empty = World::new(7);
        let tile = Tile { x: 3, y: 3 };
        assert_eq!(
            fog_color(empty.is_visible(ME, tile), empty.is_explored(ME, tile)),
            Some(UNEXPLORED_FOG)
        );
    }

    #[test]
    fn own_entities_are_visible_without_any_vision() {
        let mut world = World::new(7);
        let tile = Tile { x: 10, y: 10 };
        let id = spawn_settler(&mut world, ME, tile);
        // Empty grid: neither visible nor explored.
        assert!(entity_visible(&world, ME, id));
        set_vision(&mut world, ME, tile, 1);
        assert!(entity_visible(&world, ME, id));
        set_vision(&mut world, ME, tile, 0);
        assert!(entity_visible(&world, ME, id));
    }

    #[test]
    fn other_players_need_a_currently_visible_tile() {
        let mut world = World::new(7);
        let tile = Tile { x: 20, y: 20 };
        let id = spawn_settler(&mut world, ENEMY, tile);
        assert!(!entity_visible(&world, ME, id), "no vision yet");
        world.reveal_owner_tiles(ME, tile, 0);
        assert!(entity_visible(&world, ME, id), "tile is visible");
        set_vision(&mut world, ME, tile, 1);
        assert!(!entity_visible(&world, ME, id), "explored but not visible");
        set_vision(&mut world, ME, tile, 0);
        assert!(!entity_visible(&world, ME, id), "unexplored");
        // Seeing a neighbouring tile does not reveal the unit.
        world.reveal_owner_tiles(ME, Tile { x: 21, y: 20 }, 0);
        assert!(!entity_visible(&world, ME, id));
        set_vision(&mut world, ME, tile, 2);
        assert!(entity_visible(&world, ME, id));
    }

    #[test]
    fn neutral_resource_nodes_need_a_currently_visible_tile() {
        let mut world = World::new(7);
        let tile = Tile { x: 24, y: 24 };
        let def = world.data.node_key("tree").expect("tree node definition");
        let id = world.spawn_resource(def, tile).expect("tree spawns");
        let owner = world.entities.get(id).expect("tree is live").owner;
        assert_eq!(owner, PlayerId::NATURE);
        assert!(!entity_visible(&world, ME, id), "no vision yet");
        world.reveal_owner_tiles(ME, tile, 0);
        assert!(entity_visible(&world, ME, id), "tile is visible");
        set_vision(&mut world, ME, tile, 1);
        assert!(!entity_visible(&world, ME, id), "explored but not visible");
    }

    #[test]
    fn stale_and_unknown_ids_are_hidden() {
        let mut world = World::new(7);
        let id = spawn_settler(&mut world, ME, Tile { x: 10, y: 10 });
        assert!(world.entities.remove(id).is_some());
        assert!(!entity_visible(&world, ME, id), "stale own id");
        let unknown = EntityId {
            index: 9_999,
            generation: 1,
        };
        assert!(!entity_visible(&world, ME, unknown), "unknown id");
        let zero = EntityId {
            index: 0,
            generation: 0,
        };
        assert!(!entity_visible(&world, ME, zero), "zero generation");
    }
}
