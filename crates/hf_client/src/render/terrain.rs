//! Terrain renderer: every visible tile as a filled diamond, then the hover
//! and selection outlines.

use hf_core::Tile;
use hf_sim::Map;
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::{diamond_points, terrain_color, tile_center_iso};

/// Width of the hover outline in screen pixels.
const HOVER_THICKNESS: f32 = 1.5;
/// Width of the selection outline in screen pixels.
const SELECTED_THICKNESS: f32 = 2.0;
/// Colour of the selection outline.
const SELECTED_COLOR: Color = Color::new(1.0, 0.9, 0.2, 1.0);

/// Draws the map tiles visible through `cam` in `vp`, then the hover and
/// selection outlines.
pub fn draw_world(
    map: &Map,
    cam: &Camera,
    vp: (f32, f32),
    hover: Option<Tile>,
    selected: Option<Tile>,
) {
    let (first, last) = cam.visible_tiles(vp);
    draw_fills(map, cam, vp, first, last);
    if let Some(tile) = hover {
        draw_outline(tile, cam, vp, HOVER_THICKNESS, WHITE);
    }
    if let Some(tile) = selected {
        draw_outline(tile, cam, vp, SELECTED_THICKNESS, SELECTED_COLOR);
    }
}

/// Fills the inclusive bounds `first..=last` in painter's order: ascending
/// `x + y`, then ascending `x`. Tiles outside the map are skipped.
fn draw_fills(map: &Map, cam: &Camera, vp: (f32, f32), first: Tile, last: Tile) {
    if map.width() == 0 || map.height() == 0 {
        return;
    }
    // Intersect the viewport bounds with the map. Off-map tiles have nothing to
    // draw, and panning far away must not walk millions of missing tiles.
    let x0 = u32::from(first.x);
    let y0 = u32::from(first.y);
    let x1 = u32::from(last.x).min(u32::from(map.width() - 1));
    let y1 = u32::from(last.y).min(u32::from(map.height() - 1));
    if x0 > x1 || y0 > y1 {
        return;
    }
    // Walk the diagonals of the bounds box. Working in `u32` keeps sums of
    // u16 coordinates from overflowing near `u16::MAX`.
    for sum in (x0 + y0)..=(x1 + y1) {
        let start = x0.max(sum.saturating_sub(y1));
        let end = x1.min(sum.saturating_sub(y0));
        for x in start..=end {
            let y = sum - x;
            // Both coordinates come from the u16 bounds, so they fit in u16.
            let tile = Tile {
                x: x as u16,
                y: y as u16,
            };
            let Some(terrain) = map.terrain(tile) else {
                continue;
            };
            let centre = cam.screen_of(tile_center_iso(tile), vp);
            let points = scaled_diamond(centre, cam.zoom);
            let base = terrain_color(terrain);
            let factor = 0.85 + 0.05 * f32::from(map.elevation(tile).unwrap_or(0));
            let color = Color::new(base.r * factor, base.g * factor, base.b * factor, 1.0);
            // Two triangles cover the whole diamond and meet neighbours edge to edge.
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

/// Draws the four zoomed diamond edges of `tile`: top, right, bottom, left.
fn draw_outline(tile: Tile, cam: &Camera, vp: (f32, f32), thickness: f32, color: Color) {
    let centre = cam.screen_of(tile_center_iso(tile), vp);
    let points = scaled_diamond(centre, cam.zoom);
    for i in 0..4 {
        let from = points[i];
        let to = points[(i + 1) % 4];
        draw_line(from.0, from.1, to.0, to.1, thickness, color);
    }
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
