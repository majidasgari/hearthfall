//! Minimap: a one-pixel-per-tile texture of the whole map, plus the outline of
//! the tiles currently visible through the camera.

use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Map, World};
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::{terrain_color, tile_at_iso};

/// Width and height of the minimap box in screen pixels.
pub const MINIMAP_SIZE: f32 = 200.0;
/// Gap between the minimap box and the bottom/right screen edges.
pub const MARGIN: f32 = 8.0;
/// Colour of the minimap border.
const BORDER_COLOR: Color = Color::new(0.75, 0.78, 0.8, 1.0);
/// Colour painted over minimap tiles that have never been explored.
const UNEXPLORED_FOG: Color = Color::new(0.0, 0.0, 0.0, 1.0);
/// Colour painted over explored minimap tiles that are not visible now; alpha
/// 0.55 leaves 0.45 of the terrain colour.
const EXPLORED_FOG: Color = Color::new(0.0, 0.0, 0.0, 0.55);
/// Radius of a ping ring in screen pixels.
const PING_RADIUS: f32 = 4.0;
/// Line thickness of a ping ring in screen pixels.
const PING_THICKNESS: f32 = 1.5;

/// Terrain thumbnail of the whole map, built once into a texture.
pub struct Minimap {
    texture: Texture2D,
    map_width: u16,
    map_height: u16,
}

impl Minimap {
    /// Renders the map into a texture with one pixel per tile; elevation
    /// darkens each pixel like the world renderer does.
    pub fn build(map: &Map) -> Self {
        // A zero-sized image cannot be uploaded as a texture, so empty maps get
        // a 1x1 placeholder.
        let image_width = map.width().max(1);
        let image_height = map.height().max(1);
        let mut image = Image::gen_image_color(image_width, image_height, BLACK);
        for y in 0..map.height() {
            for x in 0..map.width() {
                let tile = Tile { x, y };
                let Some(terrain) = map.terrain(tile) else {
                    continue;
                };
                let elevation = map.elevation(tile).unwrap_or(0);
                image.set_pixel(
                    u32::from(x),
                    u32::from(y),
                    shaded(terrain_color(terrain), elevation),
                );
            }
        }
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Nearest);
        Self {
            texture,
            map_width: map.width(),
            map_height: map.height(),
        }
    }

    /// Draws the minimap box at the bottom-right corner of the viewport and,
    /// inside it, a white rectangle around the tiles currently on screen.
    pub fn draw(&self, cam: &Camera, vp: (f32, f32)) {
        let box_x = vp.0 - MINIMAP_SIZE - MARGIN;
        let box_y = vp.1 - MINIMAP_SIZE - MARGIN;
        draw_texture_ex(
            &self.texture,
            box_x,
            box_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(MINIMAP_SIZE, MINIMAP_SIZE)),
                ..Default::default()
            },
        );
        // A thickness of 2.0 at integer coordinates covers exactly one whole
        // pixel on every side; a thickness of 1.0 lands on pixel centres and
        // only rasterizes the top and right edges.
        draw_rectangle_lines(box_x, box_y, MINIMAP_SIZE, MINIMAP_SIZE, 2.0, BORDER_COLOR);
        self.draw_viewport(cam, vp, box_x, box_y);
    }

    /// Draws the minimap with the fog of war of `me` over the terrain and the
    /// viewport rectangle on top of the fog.
    pub fn draw_world(&self, world: &World, me: PlayerId, cam: &Camera, vp: (f32, f32)) {
        let (box_x, box_y) = minimap_origin(vp);
        self.draw_thumbnail(box_x, box_y);
        self.draw_fog(world, me, cam, vp);
        draw_rectangle_lines(box_x, box_y, MINIMAP_SIZE, MINIMAP_SIZE, 2.0, BORDER_COLOR);
        self.draw_viewport(cam, vp, box_x, box_y);
    }

    /// Draws only the fog overlay for `me` over the terrain pixels: unexplored
    /// tiles black, explored tiles multiplied by 0.45, visible tiles unchanged.
    ///
    /// Consecutive tiles with the same vision state share one rectangle, so a
    /// large map does not issue one draw call per tile. An empty or wrongly
    /// sized vision grid, or an unknown player, makes every tile unexplored.
    pub fn draw_fog(&self, world: &World, me: PlayerId, _cam: &Camera, vp: (f32, f32)) {
        let width = world.map.width();
        let height = world.map.height();
        if width == 0 || height == 0 {
            return;
        }
        let (box_x, box_y) = minimap_origin(vp);
        for y in 0..height {
            let mut x = 0;
            while x < width {
                let state = minimap_fog_state(world, me, Tile { x, y });
                let mut end = x + 1;
                while end < width && minimap_fog_state(world, me, Tile { x: end, y }) == state {
                    end += 1;
                }
                if let Some(color) = minimap_fog_color(state) {
                    let left = minimap_edge(box_x, x, width);
                    let right = minimap_edge(box_x, end, width);
                    let top = minimap_edge(box_y, y, height);
                    let bottom = minimap_edge(box_y, y + 1, height);
                    draw_rectangle(left, top, right - left, bottom - top, color);
                }
                x = end;
            }
        }
    }

    /// Draws a 4 px ring at the normalised minimap position of every ping.
    pub fn draw_pings(&self, pings: &[Pos]) {
        // This method has no viewport parameter, so the box comes from the
        // current window size with the same formula as `draw`.
        let (box_x, box_y) = minimap_origin((screen_width(), screen_height()));
        for &pos in pings {
            let (nx, ny) = ping_normalised(pos, self.map_width, self.map_height);
            let x = box_x + nx * MINIMAP_SIZE;
            let y = box_y + ny * MINIMAP_SIZE;
            draw_circle_lines(x, y, PING_RADIUS, PING_THICKNESS, WHITE);
        }
    }

    /// Draws the terrain texture into the minimap box.
    fn draw_thumbnail(&self, box_x: f32, box_y: f32) {
        draw_texture_ex(
            &self.texture,
            box_x,
            box_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(MINIMAP_SIZE, MINIMAP_SIZE)),
                ..Default::default()
            },
        );
    }

    /// Maps the four viewport corners through the camera to tiles and draws
    /// their normalised extent as a 1 px white rectangle inside the box.
    fn draw_viewport(&self, cam: &Camera, vp: (f32, f32), box_x: f32, box_y: f32) {
        // Empty maps store zero dimensions; use 1 so the normalisation is safe.
        let width = f32::from(self.map_width.max(1));
        let height = f32::from(self.map_height.max(1));
        let corners = [(0.0, 0.0), (vp.0, 0.0), (0.0, vp.1), (vp.0, vp.1)];
        let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
        let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
        for corner in corners {
            let iso = cam.iso_of_screen(corner, vp);
            let tile = tile_at_iso(iso.0, iso.1);
            let nx = (f32::from(tile.x) / width).clamp(0.0, 1.0);
            let ny = (f32::from(tile.y) / height).clamp(0.0, 1.0);
            min_x = min_x.min(nx);
            min_y = min_y.min(ny);
            max_x = max_x.max(nx);
            max_y = max_y.max(ny);
        }
        // The normalised corners are already clamped to the box; clamping the
        // pixel rectangle as well keeps rounding from leaving it.
        let left = (min_x * MINIMAP_SIZE).clamp(0.0, MINIMAP_SIZE);
        let top = (min_y * MINIMAP_SIZE).clamp(0.0, MINIMAP_SIZE);
        let right = (max_x * MINIMAP_SIZE).clamp(left, MINIMAP_SIZE);
        let bottom = (max_y * MINIMAP_SIZE).clamp(top, MINIMAP_SIZE);
        draw_rectangle_lines(
            box_x + left,
            box_y + top,
            right - left,
            bottom - top,
            1.0,
            WHITE,
        );
    }
}

/// Top-left screen corner of the minimap box for viewport `vp`.
fn minimap_origin(vp: (f32, f32)) -> (f32, f32) {
    (vp.0 - MINIMAP_SIZE - MARGIN, vp.1 - MINIMAP_SIZE - MARGIN)
}

/// Screen coordinate of minimap edge `index` along an axis of `map_tiles`
/// tiles: edge `i` is at `box_start + i * MINIMAP_SIZE / map_tiles`.
///
/// Taking both edges of a rectangle from this formula makes adjacent
/// rectangles share their boundary exactly, so the fog tiles the box without
/// gaps or overlaps.
fn minimap_edge(box_start: f32, index: u16, map_tiles: u16) -> f32 {
    if map_tiles == 0 {
        return box_start;
    }
    let edge = box_start + f32::from(index) * MINIMAP_SIZE / f32::from(map_tiles);
    edge.clamp(box_start, box_start + MINIMAP_SIZE)
}

/// Vision state of `tile` for `me`: `2` visible, `1` explored, `0` unexplored.
///
/// `World::is_visible` and `World::is_explored` already report unknown players,
/// empty or wrongly sized grids and off-map tiles as not visible/explored.
fn minimap_fog_state(world: &World, me: PlayerId, tile: Tile) -> u8 {
    if world.is_visible(me, tile) {
        2
    } else if world.is_explored(me, tile) {
        1
    } else {
        0
    }
}

/// Minimap fog colour for a vision state, or `None` for visible tiles.
fn minimap_fog_color(state: u8) -> Option<Color> {
    match state {
        1 => Some(EXPLORED_FOG),
        2 => None,
        _ => Some(UNEXPLORED_FOG),
    }
}

/// Normalised minimap position (`0..=1`) of world position `pos`, clamped into
/// the box.
///
/// Positions are in thousandths of a tile, so the full extent of an axis is
/// `map_tiles * 1000`. An empty map treats each axis as one tile so the
/// division stays defined.
fn ping_normalised(pos: Pos, map_width: u16, map_height: u16) -> (f32, f32) {
    let width = f32::from(map_width.max(1)) * 1000.0;
    let height = f32::from(map_height.max(1)) * 1000.0;
    (
        (pos.x as f32 / width).clamp(0.0, 1.0),
        (pos.y as f32 / height).clamp(0.0, 1.0),
    )
}

/// Terrain colour darkened by elevation: `0.85 + 0.05 * elevation` on RGB.
fn shaded(base: Color, elevation: u8) -> Color {
    let factor = 0.85 + 0.05 * f32::from(elevation);
    Color::new(base.r * factor, base.g * factor, base.b * factor, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: PlayerId = PlayerId(0);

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
    fn minimap_fog_colors_match_vision_states() {
        assert_eq!(minimap_fog_color(0), Some(Color::new(0.0, 0.0, 0.0, 1.0)));
        assert_eq!(minimap_fog_color(1), Some(Color::new(0.0, 0.0, 0.0, 0.55)));
        assert_eq!(minimap_fog_color(2), None);
        // Unexpected values are treated as unexplored, never as visible.
        assert_eq!(minimap_fog_color(9), Some(UNEXPLORED_FOG));
    }

    #[test]
    fn minimap_fog_state_follows_the_world_vision_grid() {
        let mut world = World::new(7);
        let tiles = [
            (Tile { x: 3, y: 3 }, 0u8, 0u8),
            (Tile { x: 4, y: 3 }, 1, 1),
            (Tile { x: 5, y: 3 }, 2, 2),
        ];
        for &(tile, state, _) in &tiles {
            set_vision(&mut world, ME, tile, state);
        }
        for &(tile, _, expected) in &tiles {
            assert_eq!(
                minimap_fog_state(&world, ME, tile),
                expected,
                "tile ({},{})",
                tile.x,
                tile.y
            );
        }
        // An empty vision grid, and a player id outside the eight slots, make
        // visible tiles count as unexplored.
        let empty = World::new(7);
        let visible = Tile { x: 5, y: 3 };
        assert_eq!(minimap_fog_state(&empty, ME, visible), 0);
        assert_eq!(minimap_fog_state(&world, PlayerId(200), visible), 0);
    }

    #[test]
    fn ping_normalisation_covers_origin_and_full_extent() {
        assert_eq!(ping_normalised(Pos::new(0, 0), 48, 48), (0.0, 0.0));
        assert_eq!(
            ping_normalised(Pos::new(48_000, 48_000), 48, 48),
            (1.0, 1.0)
        );
        assert_eq!(
            ping_normalised(Pos::new(24_000, 12_000), 48, 48),
            (0.5, 0.25)
        );
    }

    #[test]
    fn ping_normalisation_clamps_into_the_box() {
        assert_eq!(ping_normalised(Pos::new(-5_000, -1), 48, 48), (0.0, 0.0));
        assert_eq!(
            ping_normalised(Pos::new(1_000_000, 1_000_000), 48, 48),
            (1.0, 1.0)
        );
        assert_eq!(ping_normalised(Pos::new(96_000, -1), 48, 48), (1.0, 0.0));
    }

    #[test]
    fn ping_normalisation_handles_empty_maps() {
        // An empty map counts as one tile per axis: no NaN, no panic, clamped.
        assert_eq!(ping_normalised(Pos::new(0, 0), 0, 0), (0.0, 0.0));
        assert_eq!(
            ping_normalised(Pos::new(250_000, 250_000), 0, 0),
            (1.0, 1.0)
        );
        assert_eq!(ping_normalised(Pos::new(-1, -1), 0, 0), (0.0, 0.0));
        // One position unit one thousandth of the single-tile axis.
        let (x, y) = ping_normalised(Pos::new(500, 250), 0, 0);
        assert!((x - 0.5).abs() < 1e-6 && (y - 0.25).abs() < 1e-6);
    }

    #[test]
    fn minimap_edges_tile_the_box_exactly() {
        let (box_x, box_y) = minimap_origin((800.0, 600.0));
        assert_eq!((box_x, box_y), (592.0, 392.0));
        for tiles in [1u16, 3, 48, 240, 1000] {
            assert_eq!(minimap_edge(box_x, 0, tiles), box_x);
            let last = minimap_edge(box_x, tiles, tiles);
            assert!(
                (last - (box_x + MINIMAP_SIZE)).abs() < 0.01,
                "last edge {last} for {tiles} tiles"
            );
            for i in 0..tiles {
                let left = minimap_edge(box_x, i, tiles);
                let right = minimap_edge(box_x, i + 1, tiles);
                assert!(left >= box_x && right <= box_x + MINIMAP_SIZE);
                assert!(right > left, "edge {i} of {tiles} tiles");
            }
        }
        assert_eq!(minimap_edge(10.0, 3, 0), 10.0);
    }
}
