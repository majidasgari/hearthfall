//! Isometric projection, tile picking and the terrain palette.
//!
//! "Position" coordinates are `hf_core` position units (thousandths of a
//! tile); "iso" coordinates are screen pixels at zoom 1.

use hf_core::Tile;
use hf_sim::Terrain;
use macroquad::prelude::Color;

/// Width of a tile diamond in screen pixels.
pub const TILE_W: f32 = 64.0;
/// Height of a tile diamond in screen pixels.
pub const TILE_H: f32 = 32.0;

/// Position units per tile.
const POS_PER_TILE: f32 = 1000.0;

/// Projects a position (thousandths of a tile) to isometric screen space.
pub fn pos_to_iso(px: i32, py: i32) -> (f32, f32) {
    // Widen before adding/subtracting so extreme i32 inputs cannot overflow.
    let diff = i64::from(px) - i64::from(py);
    let sum = i64::from(px) + i64::from(py);
    (diff as f32 * 0.032, sum as f32 * 0.016)
}

/// Inverse of [`pos_to_iso`]: screen point back to position units.
pub fn iso_to_pos(sx: f32, sy: f32) -> (f32, f32) {
    let half_w = TILE_W / 2.0;
    let half_h = TILE_H / 2.0;
    (
        (sx / half_w + sy / half_h) * 500.0,
        (sy / half_h - sx / half_w) * 500.0,
    )
}

/// Isometric screen position of the centre of `t`.
pub fn tile_center_iso(t: Tile) -> (f32, f32) {
    let px = i32::from(t.x) * 1000 + 500;
    let py = i32::from(t.y) * 1000 + 500;
    pos_to_iso(px, py)
}

/// Tile containing an isometric screen point, clamped to non-negative
/// coordinates.
pub fn tile_at_iso(sx: f32, sy: f32) -> Tile {
    let (px, py) = iso_to_pos(sx, sy);
    let tx = (px / POS_PER_TILE).floor().max(0.0);
    let ty = (py / POS_PER_TILE).floor().max(0.0);
    Tile {
        x: tx as u16,
        y: ty as u16,
    }
}

/// Corners of a tile diamond in order: top, right, bottom, left.
pub fn diamond_points(cx: f32, cy: f32) -> [(f32, f32); 4] {
    let half_w = TILE_W / 2.0;
    let half_h = TILE_H / 2.0;
    [
        (cx, cy - half_h),
        (cx + half_w, cy),
        (cx, cy + half_h),
        (cx - half_w, cy),
    ]
}

/// Palette colour for a terrain type.
pub fn terrain_color(t: Terrain) -> Color {
    match t {
        Terrain::Grass => Color::new(0.29, 0.48, 0.23, 1.0),
        Terrain::Dirt => Color::new(0.48, 0.36, 0.23, 1.0),
        Terrain::Sand => Color::new(0.79, 0.71, 0.48, 1.0),
        Terrain::Snow => Color::new(0.91, 0.93, 0.95, 1.0),
        Terrain::Shallows => Color::new(0.24, 0.49, 0.66, 1.0),
        Terrain::DeepWater => Color::new(0.14, 0.29, 0.42, 1.0),
        Terrain::Road => Color::new(0.54, 0.52, 0.47, 1.0),
        Terrain::Cliff => Color::new(0.35, 0.35, 0.33, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_picking_round_trips_sampled_tiles() {
        // The phase spec originally suggested centre ± 20 px on each axis, but
        // a 64×32 diamond has half-height 16, so (0, ±20) lies outside the
        // diamond and correctly maps to a neighbouring tile. These nine
        // offsets are all strictly inside the diamond.
        const OFFSETS: [(f32, f32); 9] = [
            (0.0, 0.0),
            (20.0, 0.0),
            (-20.0, 0.0),
            (0.0, 10.0),
            (0.0, -10.0),
            (10.0, 5.0),
            (-10.0, 5.0),
            (10.0, -5.0),
            (-10.0, -5.0),
        ];
        for x in 0..24u16 {
            for y in 0..24u16 {
                let tile = Tile { x, y };
                let (cx, cy) = tile_center_iso(tile);
                for (dx, dy) in OFFSETS {
                    assert_eq!(
                        tile_at_iso(cx + dx, cy + dy),
                        tile,
                        "tile ({x},{y}) offset ({dx},{dy})"
                    );
                }
            }
        }
    }

    #[test]
    fn position_round_trip_stays_within_one_unit() {
        let positions = [
            (0, 0),
            (500, 500),
            (1_000, 1_000),
            (12_345, 6_789),
            (-1_234, 4_321),
            (23_500, 23_500),
            (100_000, 37_000),
            (63_500, 63_500),
            (64_000, 1_000),
        ];
        for (px, py) in positions {
            let (sx, sy) = pos_to_iso(px, py);
            let (rx, ry) = iso_to_pos(sx, sy);
            assert!((rx - px as f32).abs() < 1.0, "x {px} -> {sx} -> {rx}");
            assert!((ry - py as f32).abs() < 1.0, "y {py} -> {sy} -> {ry}");
        }
    }

    #[test]
    fn tile_at_iso_clamps_negative_screen_points_to_zero() {
        // `Tile` fields are `u16`, so negative coordinates are unrepresentable;
        // these assertions pin down that negative input is clamped to 0.
        assert_eq!(tile_at_iso(-1.0, -1.0), Tile { x: 0, y: 0 });
        assert_eq!(tile_at_iso(-100.0, -100.0), Tile { x: 0, y: 0 });
        assert_eq!(tile_at_iso(-500.0, -10_000.0), Tile { x: 0, y: 0 });
        assert_eq!(tile_at_iso(-5_000.0, 20.0), Tile { x: 0, y: 78 });
        assert_eq!(tile_at_iso(1_000.0, -100.0), Tile { x: 12, y: 0 });
        assert_eq!(tile_at_iso(f32::NAN, f32::NAN), Tile { x: 0, y: 0 });
    }

    #[test]
    fn diamond_points_are_top_right_bottom_left() {
        assert_eq!(
            diamond_points(10.0, 20.0),
            [(10.0, 4.0), (42.0, 20.0), (10.0, 36.0), (-22.0, 20.0)]
        );
    }

    #[test]
    fn all_terrain_colors_are_distinct_and_opaque() {
        let terrains = [
            Terrain::Grass,
            Terrain::Dirt,
            Terrain::Sand,
            Terrain::Snow,
            Terrain::Shallows,
            Terrain::DeepWater,
            Terrain::Road,
            Terrain::Cliff,
        ];
        for &terrain in &terrains {
            assert_eq!(terrain_color(terrain).a, 1.0);
        }
        for (i, &a) in terrains.iter().enumerate() {
            for (j, &b) in terrains.iter().enumerate().skip(i + 1) {
                assert_ne!(
                    terrain_color(a),
                    terrain_color(b),
                    "terrains {i} and {j} share a colour"
                );
            }
        }
    }
}
