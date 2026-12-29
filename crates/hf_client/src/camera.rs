//! Isometric camera: viewport mapping, zoom and pan.

use hf_core::Tile;
use hf_sim::Map;

use crate::iso::{tile_at_iso, tile_center_iso};

/// Camera state. `(x, y)` is the isometric-space point at the screen centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Camera {
    /// Creates a camera looking at iso point `(x, y)` with zoom 1.0.
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y, zoom: 1.0 }
    }

    /// Maps an iso-space point to a screen pixel for viewport `vp`.
    pub fn screen_of(&self, iso: (f32, f32), vp: (f32, f32)) -> (f32, f32) {
        (
            (iso.0 - self.x) * self.zoom + vp.0 / 2.0,
            (iso.1 - self.y) * self.zoom + vp.1 / 2.0,
        )
    }

    /// Inverse of [`Camera::screen_of`].
    pub fn iso_of_screen(&self, s: (f32, f32), vp: (f32, f32)) -> (f32, f32) {
        (
            (s.0 - vp.0 / 2.0) / self.zoom + self.x,
            (s.1 - vp.1 / 2.0) / self.zoom + self.y,
        )
    }

    /// Tile under a screen pixel, clamped to non-negative coordinates.
    pub fn tile_under(&self, s: (f32, f32), vp: (f32, f32)) -> Tile {
        let iso = self.iso_of_screen(s, vp);
        tile_at_iso(iso.0, iso.1)
    }

    /// Zooms by `factor`, clamped to 0.5..=2.0, keeping the iso point under
    /// the cursor at screen position `s` fixed.
    pub fn zoom_at(&mut self, s: (f32, f32), vp: (f32, f32), factor: f32) {
        let iso = self.iso_of_screen(s, vp);
        self.zoom = (self.zoom * factor).clamp(0.5, 2.0);
        self.x = iso.0 - (s.0 - vp.0 / 2.0) / self.zoom;
        self.y = iso.1 - (s.1 - vp.1 / 2.0) / self.zoom;
    }

    /// Moves the camera centre by `(dx, dy)` iso units.
    pub fn pan_iso(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }

    /// Centres the camera on the centre of tile `t`.
    pub fn focus_tile(&mut self, t: Tile) {
        let (x, y) = tile_center_iso(t);
        self.x = x;
        self.y = y;
    }

    /// Keeps the camera centre within the map's isometric bounds plus at most
    /// 20% of a half-viewport of overscroll in iso x and iso y.
    pub fn clamp_to_map(&mut self, map: &Map, vp: (f32, f32)) {
        let max_x = map.width().saturating_sub(1);
        let max_y = map.height().saturating_sub(1);
        let corners = [
            tile_center_iso(Tile { x: 0, y: 0 }),
            tile_center_iso(Tile { x: max_x, y: 0 }),
            tile_center_iso(Tile { x: 0, y: max_y }),
            tile_center_iso(Tile { x: max_x, y: max_y }),
        ];
        let min_x = corners.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let max_iso_x = corners
            .iter()
            .map(|p| p.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = corners.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_iso_y = corners
            .iter()
            .map(|p| p.1)
            .fold(f32::NEG_INFINITY, f32::max);
        let half_x = vp.0 / (2.0 * self.zoom);
        let half_y = vp.1 / (2.0 * self.zoom);
        let scroll_x = half_x * 0.2;
        let scroll_y = half_y * 0.2;
        self.x = self.x.clamp(min_x - scroll_x, max_iso_x + scroll_x);
        self.y = self.y.clamp(min_y - scroll_y, max_iso_y + scroll_y);
    }

    /// Inclusive, conservative tile bounds covering the viewport.
    ///
    /// Takes the component-wise min/max of the tiles under the four screen
    /// corners; the minimum is clamped to 0 because tile picking clamps.
    pub fn visible_tiles(&self, vp: (f32, f32)) -> (Tile, Tile) {
        let corners = [(0.0, 0.0), (vp.0, 0.0), (0.0, vp.1), (vp.0, vp.1)];
        let mut min = Tile {
            x: u16::MAX,
            y: u16::MAX,
        };
        let mut max = Tile { x: 0, y: 0 };
        for corner in corners {
            let t = self.tile_under(corner, vp);
            min.x = min.x.min(t.x);
            min.y = min.y.min(t.y);
            max.x = max.x.max(t.x);
            max.y = max.y.max(t.y);
        }
        (min, max)
    }
}

#[cfg(test)]
mod tests {
    use hf_core::Tile;

    use super::Camera;
    use crate::iso::{TILE_H, TILE_W, tile_center_iso};

    fn assert_close(actual: (f32, f32), expected: (f32, f32), eps: f32, what: &str) {
        assert!(
            (actual.0 - expected.0).abs() <= eps && (actual.1 - expected.1).abs() <= eps,
            "{what}: expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn screen_and_iso_round_trip() {
        let cameras = [
            Camera::new(0.0, 0.0),
            Camera::new(123.5, -456.25),
            Camera {
                x: -1_000.0,
                y: 2_000.0,
                zoom: 0.5,
            },
            Camera {
                x: 64.0,
                y: 32.0,
                zoom: 1.75,
            },
            Camera {
                x: 30_000.0,
                y: 30_000.0,
                zoom: 2.0,
            },
        ];
        let viewports = [
            (TILE_W * 20.0, TILE_H * 20.0),
            (800.0, 600.0),
            (TILE_W * 12.0, TILE_H * 15.0),
        ];
        let points = [
            (0.0, 0.0),
            (123.45, -678.9),
            (-2_000.0, 1_500.0),
            (33_333.0, 12_345.5),
        ];
        for camera in cameras {
            for vp in viewports {
                for point in points {
                    let screen = camera.screen_of(point, vp);
                    let back = camera.iso_of_screen(screen, vp);
                    assert_close(back, point, 1e-3, "iso_of_screen(screen_of(p))");
                }
            }
        }
    }

    #[test]
    fn zoom_at_keeps_the_cursor_tile() {
        let vp = (TILE_W * 20.0, TILE_H * 20.0);
        let cameras = [
            Camera::new(0.0, 0.0),
            Camera::new(1_500.0, 900.0),
            Camera {
                x: 3_000.0,
                y: 2_500.0,
                zoom: 0.5,
            },
            Camera {
                x: 500.0,
                y: 500.0,
                zoom: 2.0,
            },
        ];
        let tiles = [
            Tile { x: 0, y: 0 },
            Tile { x: 3, y: 4 },
            Tile { x: 10, y: 2 },
            Tile { x: 6, y: 6 },
            Tile { x: 23, y: 23 },
        ];
        let factors = [1.1, 0.9, 1.5, 0.5, 4.0, 0.25];
        for mut camera in cameras {
            for tile in tiles {
                let cursor = camera.screen_of(tile_center_iso(tile), vp);
                assert_eq!(camera.tile_under(cursor, vp), tile);
                for factor in factors {
                    let before_tile = camera.tile_under(cursor, vp);
                    let before_iso = camera.iso_of_screen(cursor, vp);
                    camera.zoom_at(cursor, vp, factor);
                    assert_eq!(
                        camera.tile_under(cursor, vp),
                        before_tile,
                        "tile under cursor changed for factor {factor}"
                    );
                    let after_iso = camera.iso_of_screen(cursor, vp);
                    assert_close(after_iso, before_iso, 1e-3, "cursor iso point");
                }
            }
        }
    }

    #[test]
    fn zoom_is_clamped_to_half_and_double() {
        let vp = (TILE_W * 20.0, TILE_H * 20.0);
        let cursor = (vp.0 / 2.0 + 100.0, vp.1 / 2.0 - 50.0);
        let mut camera = Camera::new(0.0, 0.0);
        camera.zoom_at(cursor, vp, 100.0);
        assert!((camera.zoom - 2.0).abs() <= f32::EPSILON);
        camera.zoom_at(cursor, vp, 0.001);
        assert!((camera.zoom - 0.5).abs() <= f32::EPSILON);
        camera.zoom_at(cursor, vp, 1.0);
        assert!((camera.zoom - 0.5).abs() <= f32::EPSILON);
        camera.zoom_at(cursor, vp, 4.0);
        assert!((camera.zoom - 2.0).abs() <= f32::EPSILON);
        for factor in [0.0, 1e-12, 1e12, f32::INFINITY] {
            camera.zoom_at(cursor, vp, factor);
            assert!((0.5..=2.0).contains(&camera.zoom));
        }
    }

    #[test]
    fn visible_tiles_cover_all_four_corners() {
        let cameras = [
            Camera::new(0.0, 0.0),
            Camera {
                x: 1_000.0,
                y: 1_500.0,
                zoom: 0.5,
            },
            Camera {
                x: 3_000.0,
                y: 2_000.0,
                zoom: 1.3,
            },
            Camera::new(5_000.0, 4_000.0),
        ];
        let viewports = [
            (TILE_W * 20.0, TILE_H * 20.0),
            (800.0, 600.0),
            (1_000.0, 700.0),
        ];
        for camera in cameras {
            for vp in viewports {
                let (lo, hi) = camera.visible_tiles(vp);
                assert!(lo.x <= hi.x && lo.y <= hi.y);
                let corners = [(0.0, 0.0), (vp.0, 0.0), (0.0, vp.1), (vp.0, vp.1)];
                for corner in corners {
                    let t = camera.tile_under(corner, vp);
                    assert!(
                        (lo.x..=hi.x).contains(&t.x),
                        "corner {corner:?} tile ({},{}) x outside {:?}..{:?}",
                        t.x,
                        t.y,
                        lo,
                        hi
                    );
                    assert!(
                        (lo.y..=hi.y).contains(&t.y),
                        "corner {corner:?} tile ({},{}) y outside {:?}..{:?}",
                        t.x,
                        t.y,
                        lo,
                        hi
                    );
                }
            }
        }
    }

    #[test]
    fn clamp_to_map_keeps_the_centre_inside_the_allowed_box() {
        let map = hf_sim::Map::new(12, 8, hf_sim::Terrain::Grass);
        let vp = (800.0, 600.0);
        let half = (vp.0 / 2.0, vp.1 / 2.0);
        let overscroll = (half.0 * 0.2, half.1 * 0.2);
        let top_left = tile_center_iso(Tile { x: 0, y: 0 });
        let top_right = tile_center_iso(Tile { x: 11, y: 0 });
        let bottom_left = tile_center_iso(Tile { x: 0, y: 7 });
        let bottom_right = tile_center_iso(Tile { x: 11, y: 7 });
        let x_lo = bottom_left.0 - overscroll.0;
        let x_hi = top_right.0 + overscroll.0;
        let y_lo = top_left.1 - overscroll.1;
        let y_hi = bottom_right.1 + overscroll.1;

        let mut camera = Camera::new(-1.0e6, 1.0e6);
        camera.clamp_to_map(&map, vp);
        assert_close((camera.x, camera.y), (x_lo, y_hi), 1e-3, "left clamp");

        camera.x = 1.0e6;
        camera.y = -1.0e6;
        camera.clamp_to_map(&map, vp);
        assert_close((camera.x, camera.y), (x_hi, y_lo), 1e-3, "right clamp");

        let mut inside = Camera::new(100.0, 100.0);
        inside.clamp_to_map(&map, vp);
        assert_eq!((inside.x, inside.y), (100.0, 100.0));
    }

    #[test]
    fn focus_and_pan_move_the_camera_centre() {
        let vp = (TILE_W * 20.0, TILE_H * 20.0);
        let mut camera = Camera::new(0.0, 0.0);
        let tile = Tile { x: 7, y: 3 };
        let (cx, cy) = tile_center_iso(tile);
        camera.focus_tile(tile);
        assert_close((camera.x, camera.y), (cx, cy), 1e-4, "focus_tile centre");
        assert_close(
            camera.screen_of((cx, cy), vp),
            (vp.0 / 2.0, vp.1 / 2.0),
            1e-3,
            "focused tile at screen centre",
        );
        camera.pan_iso(100.0, -40.0);
        assert_close(
            (camera.x, camera.y),
            (cx + 100.0, cy - 40.0),
            1e-4,
            "pan_iso offset",
        );
    }
}
