//! Minimap: a one-pixel-per-tile texture of the whole map, plus the outline of
//! the tiles currently visible through the camera.

use hf_core::Tile;
use hf_sim::Map;
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::{terrain_color, tile_at_iso};

/// Width and height of the minimap box in screen pixels.
pub const MINIMAP_SIZE: f32 = 200.0;
/// Gap between the minimap box and the bottom/right screen edges.
pub const MARGIN: f32 = 8.0;
/// Colour of the minimap border.
const BORDER_COLOR: Color = Color::new(0.75, 0.78, 0.8, 1.0);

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

/// Terrain colour darkened by elevation: `0.85 + 0.05 * elevation` on RGB.
fn shaded(base: Color, elevation: u8) -> Color {
    let factor = 0.85 + 0.05 * f32::from(elevation);
    Color::new(base.r * factor, base.g * factor, base.b * factor, 1.0)
}
