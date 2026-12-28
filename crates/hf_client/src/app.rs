//! Client application state: demo maps, camera input and the fixed-step clock.

use hf_core::Tile;
use hf_sim::{Map, Terrain};
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::timing::FixedClock;

/// Built-in demo maps available from `--demo`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Demo {
    Terrain,
    Empty,
    Sprites,
}

impl Demo {
    /// Parses `--demo`; unknown values select the terrain demo.
    pub fn parse(value: &str) -> Self {
        match value {
            "empty" => Self::Empty,
            "sprites" => Self::Sprites,
            _ => Self::Terrain,
        }
    }
}

/// Iso units per second for WASD and arrow-key panning (before the zoom division).
const PAN_SPEED: f32 = 600.0;
/// Iso units per second for edge scrolling (before the zoom division).
const EDGE_SCROLL_SPEED: f32 = 400.0;
/// Distance in pixels from a screen edge that triggers edge scrolling.
const EDGE_MARGIN: f32 = 20.0;

/// Everything the client shows for one local session.
pub struct App {
    pub clock: FixedClock,
    pub map: Map,
    pub camera: Camera,
    pub hover: Option<Tile>,
    pub selected: Option<Tile>,
    /// Previous mouse position while the middle button drags the camera.
    drag_prev: Option<(f32, f32)>,
}

impl App {
    /// Creates the app for a demo map, with the camera centred on the map.
    pub fn new(demo: Demo) -> Self {
        let map = Self::demo_map(demo);
        let mut camera = Camera::new(0.0, 0.0);
        camera.focus_tile(Tile {
            x: map.width() / 2,
            y: map.height() / 2,
        });
        Self {
            clock: FixedClock::new(),
            map,
            camera,
            hover: None,
            selected: None,
            drag_prev: None,
        }
    }

    /// Builds one of the deterministic demo maps.
    pub fn demo_map(demo: Demo) -> Map {
        match demo {
            Demo::Empty | Demo::Sprites => Map::new(40, 40, Terrain::Grass),
            Demo::Terrain => Self::terrain_demo(),
        }
    }

    /// The 64x64 terrain showcase: grass base, dirt, sand, snow, lake, road and hills.
    fn terrain_demo() -> Map {
        let mut map = Map::new(64, 64, Terrain::Grass);

        // Dirt patch: rows 4..12, cols 4..14.
        for y in 4..12u16 {
            for x in 4..14u16 {
                map.set_terrain(Tile { x, y }, Terrain::Dirt);
            }
        }

        // Sand strip: cols 30..40, rows 4..20.
        for y in 4..20u16 {
            for x in 30..40u16 {
                map.set_terrain(Tile { x, y }, Terrain::Sand);
            }
        }

        // Snow block: rows 0..10, cols 48..64, elevation 6 at the north edge down to 3.
        for y in 0..10u16 {
            let elevation = (6 - y / 3) as u8;
            for x in 48..64u16 {
                let t = Tile { x, y };
                map.set_terrain(t, Terrain::Snow);
                map.set_elevation(t, elevation);
            }
        }

        Self::paint_lake(&mut map);

        // Road, two tiles wide, diagonally from (6, 6) to (40, 40).
        for i in 0..=34u16 {
            map.set_terrain(Tile { x: 6 + i, y: 6 + i }, Terrain::Road);
            map.set_terrain(Tile { x: 7 + i, y: 6 + i }, Terrain::Road);
        }

        // Two hills: elevation 4 at the centre down to 1 on the outer ring.
        for (hx, hy) in [(46i32, 40i32), (24, 24)] {
            for y in (hy - 3)..=(hy + 3) {
                for x in (hx - 3)..=(hx + 3) {
                    let ring = (x - hx).abs().max((y - hy).abs());
                    if ring > 3 {
                        continue;
                    }
                    let (Ok(tx), Ok(ty)) = (u16::try_from(x), u16::try_from(y)) else {
                        continue;
                    };
                    map.set_elevation(Tile { x: tx, y: ty }, (4 - ring) as u8);
                }
            }
        }

        map
    }

    /// Deep-water ellipse at (16, 46) with radii 7x5, a shallows ring and a sand shore.
    fn paint_lake(map: &mut Map) {
        const CENTER_X: i32 = 16;
        const CENTER_Y: i32 = 46;
        const RADIUS_X: i32 = 7;
        const RADIUS_Y: i32 = 5;

        for y in (CENTER_Y - RADIUS_Y - 1)..=(CENTER_Y + RADIUS_Y + 1) {
            for x in (CENTER_X - RADIUS_X - 1)..=(CENTER_X + RADIUS_X + 1) {
                let (Ok(tx), Ok(ty)) = (u16::try_from(x), u16::try_from(y)) else {
                    continue;
                };
                let t = Tile { x: tx, y: ty };
                if !map.in_bounds(t) {
                    continue;
                }
                let dx = x - CENTER_X;
                let dy = y - CENTER_Y;
                if Self::in_ellipse(dx, dy, RADIUS_X, RADIUS_Y) {
                    map.set_terrain(t, Terrain::DeepWater);
                } else if Self::in_ellipse(dx, dy, RADIUS_X + 1, RADIUS_Y + 1) {
                    map.set_terrain(t, Terrain::Shallows);
                }
            }
        }

        // Any dry tile that touches shallows becomes sand.
        let mut shore = Vec::new();
        for y in 0..map.height() {
            for x in 0..map.width() {
                let t = Tile { x, y };
                if map.terrain(t).is_some_and(Terrain::is_water) {
                    continue;
                }
                if Self::touches_shallows(map, t) {
                    shore.push(t);
                }
            }
        }
        for t in shore {
            map.set_terrain(t, Terrain::Sand);
        }
    }

    /// Integer ellipse test: `(dx/rx)^2 + (dy/ry)^2 <= 1` without floats.
    fn in_ellipse(dx: i32, dy: i32, rx: i32, ry: i32) -> bool {
        dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry
    }

    /// True when one of the eight neighbours of `t` is shallows.
    fn touches_shallows(map: &Map, t: Tile) -> bool {
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = t.x as i32 + dx;
                let ny = t.y as i32 + dy;
                let (Ok(nx), Ok(ny)) = (u16::try_from(nx), u16::try_from(ny)) else {
                    continue;
                };
                if map.terrain(Tile { x: nx, y: ny }) == Some(Terrain::Shallows) {
                    return true;
                }
            }
        }
        false
    }

    /// Handles keyboard, edge, middle-drag, wheel and click input on the real window.
    pub fn handle_input(&mut self, vp: (f32, f32)) {
        let dt = get_frame_time();
        let zoom = self.camera.zoom;
        let mouse = mouse_position();

        let mut axis_x = 0.0;
        let mut axis_y = 0.0;
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            axis_x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            axis_x += 1.0;
        }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            axis_y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            axis_y += 1.0;
        }
        if axis_x != 0.0 || axis_y != 0.0 {
            let step = PAN_SPEED * dt / zoom;
            self.camera.pan_iso(axis_x * step, axis_y * step);
        }

        let edge_x = if mouse.0 < EDGE_MARGIN {
            -1.0
        } else if mouse.0 > vp.0 - EDGE_MARGIN {
            1.0
        } else {
            0.0
        };
        let edge_y = if mouse.1 < EDGE_MARGIN {
            -1.0
        } else if mouse.1 > vp.1 - EDGE_MARGIN {
            1.0
        } else {
            0.0
        };
        if edge_x != 0.0 || edge_y != 0.0 {
            let step = EDGE_SCROLL_SPEED * dt / zoom;
            self.camera.pan_iso(edge_x * step, edge_y * step);
        }

        if is_mouse_button_down(MouseButton::Middle) {
            if let Some(prev) = self.drag_prev {
                let dx = mouse.0 - prev.0;
                let dy = mouse.1 - prev.1;
                self.camera.pan_iso(-dx / zoom, -dy / zoom);
            }
            self.drag_prev = Some(mouse);
        } else {
            self.drag_prev = None;
        }

        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            self.camera.zoom_at(mouse, vp, 1.0 + 0.1 * wheel_y);
        }

        let tile = self.camera.tile_under(mouse, vp);
        self.hover = self.map.in_bounds(tile).then_some(tile);
        if is_mouse_button_pressed(MouseButton::Left) && self.map.in_bounds(tile) {
            self.selected = Some(tile);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_demo_is_flat_grass() {
        let map = App::demo_map(Demo::Empty);
        assert_eq!((map.width(), map.height()), (40, 40));
        for y in 0..map.height() {
            for x in 0..map.width() {
                let t = Tile { x, y };
                assert_eq!(map.terrain(t), Some(Terrain::Grass));
                assert_eq!(map.elevation(t), Some(0));
            }
        }
    }

    #[test]
    fn demo_parse_recognizes_sprites() {
        assert_eq!(Demo::parse("terrain"), Demo::Terrain);
        assert_eq!(Demo::parse("empty"), Demo::Empty);
        assert_eq!(Demo::parse("sprites"), Demo::Sprites);
        assert_eq!(Demo::parse("something else"), Demo::Terrain);
    }

    #[test]
    fn terrain_demo_has_all_features() {
        let map = App::demo_map(Demo::Terrain);
        assert_eq!((map.width(), map.height()), (64, 64));
        let tile = |x, y| Tile { x, y };

        // Dirt patch and sand strip.
        assert_eq!(map.terrain(tile(4, 4)), Some(Terrain::Dirt));
        assert_eq!(map.terrain(tile(13, 11)), Some(Terrain::Dirt));
        assert_eq!(map.terrain(tile(30, 4)), Some(Terrain::Sand));

        // Snow block, elevation rising towards the north.
        assert_eq!(map.terrain(tile(48, 0)), Some(Terrain::Snow));
        assert_eq!(map.elevation(tile(48, 0)), Some(6));
        assert_eq!(map.elevation(tile(48, 9)), Some(3));

        // Lake: deep water, shallows ring and sand shore.
        assert_eq!(map.terrain(tile(16, 46)), Some(Terrain::DeepWater));
        assert_eq!(map.terrain(tile(16, 40)), Some(Terrain::Shallows));
        assert_eq!(map.terrain(tile(16, 39)), Some(Terrain::Sand));

        // Two-tile-wide road on the diagonal.
        assert_eq!(map.terrain(tile(6, 6)), Some(Terrain::Road));
        assert_eq!(map.terrain(tile(7, 6)), Some(Terrain::Road));
        assert_eq!(map.terrain(tile(40, 40)), Some(Terrain::Road));

        // Hills: elevation 4 at the centre, 1 on the outer ring.
        assert_eq!(map.elevation(tile(46, 40)), Some(4));
        assert_eq!(map.elevation(tile(24, 24)), Some(4));
        assert_eq!(map.elevation(tile(49, 40)), Some(1));
    }
}
