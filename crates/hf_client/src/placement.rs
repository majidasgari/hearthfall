//! Building placement mode and ghost preview.

use hf_core::{DefId, Tile};
use hf_data::GameData;
use hf_sim::World;
use macroquad::prelude::{Color, Vec2, draw_line, draw_triangle};

use crate::camera::Camera;
use crate::drag_build;
use crate::iso::{diamond_points, tile_center_iso};

/// Outline colour of a valid footprint.
const VALID_OUTLINE: Color = Color::new(0.2, 0.9, 0.3, 0.45);
/// Translucent fill colour of a valid footprint.
const VALID_FILL: Color = Color::new(0.2, 0.9, 0.3, 0.25);
/// Outline colour of an invalid footprint.
const INVALID_OUTLINE: Color = Color::new(0.95, 0.2, 0.2, 0.45);
/// Translucent fill colour of an invalid footprint.
const INVALID_FILL: Color = Color::new(0.95, 0.2, 0.2, 0.25);
/// Width of each footprint edge outline in screen pixels.
const OUTLINE_THICKNESS: f32 = 2.0;

/// Current placement mode: the building being placed and the hovered tile.
#[derive(Clone, Debug, Default)]
pub struct Placement {
    pub def: Option<DefId>,
    pub tile: Tile,
    pub valid: bool,
    drag_start: Option<Tile>,
}

impl Placement {
    /// Starts placement of `def` at the default tile; validity starts false.
    pub fn start(def: DefId) -> Self {
        Self {
            def: Some(def),
            tile: Tile::default(),
            valid: false,
            drag_start: None,
        }
    }

    /// Sets the hovered tile and evaluates placement validity for the active def.
    pub fn update(&mut self, world: &World, tile: Tile) {
        self.tile = tile;
        self.valid = self.def.is_some_and(|def| world.can_place(def, tile));
    }

    /// Leaves placement mode.
    pub fn cancel(&mut self) {
        self.def = None;
        self.valid = false;
        self.drag_start = None;
    }

    /// True while a left-button wall drag is in progress.
    pub fn drag_active(&self) -> bool {
        self.def.is_some() && self.drag_start.is_some()
    }

    /// Left-button press on `tile`: records the drag start for wall placement.
    pub fn press(&mut self, tile: Tile) {
        if self.def.is_some() {
            self.drag_start = Some(tile);
        }
    }

    /// Left-button release on `tile`: finishes the drag. Returns the tiles to build
    /// (a wall line when the active def is a wall, otherwise just `tile` for a
    /// single-click gate/building), or None when the active def is not a
    /// building or no press was recorded. Clears the drag state.
    pub fn release(&mut self, tile: Tile, data: &GameData) -> Option<Vec<Tile>> {
        let start = self.drag_start.take()?;
        let def = self.def.and_then(|id| data.building(id))?;
        if drag_build::is_wall(def) {
            Some(drag_build::wall_line(start, tile))
        } else {
            Some(drag_build::click_tiles(def, tile))
        }
    }

    /// Tiles to highlight while dragging a wall (None when not dragging or not a wall).
    pub fn preview_line(&self, data: &GameData) -> Option<Vec<Tile>> {
        let start = self.drag_start?;
        let def = self.def.and_then(|id| data.building(id))?;
        if drag_build::is_wall(def) {
            Some(drag_build::wall_line(start, self.tile))
        } else {
            None
        }
    }

    /// True when the active def is a wall (reads `data`).
    pub fn is_wall(&self, data: &GameData) -> bool {
        self.def
            .and_then(|id| data.building(id))
            .is_some_and(drag_build::is_wall)
    }

    /// True when the active def is a gate (reads `data`).
    pub fn is_gate(&self, data: &GameData) -> bool {
        self.def
            .and_then(|id| data.building(id))
            .is_some_and(drag_build::is_gate)
    }
}

/// Draws the footprint ghost of `def` with its top-left tile at `tile`.
///
/// Every footprint tile gets a translucent diamond fill and a 2 px outline,
/// green when `valid` and red otherwise. Tiles outside the map are still drawn
/// so the ghost keeps the full footprint shape near the map border.
pub fn draw_ghost(
    _world: &World,
    data: &GameData,
    def: DefId,
    tile: Tile,
    valid: bool,
    cam: &Camera,
    vp: (f32, f32),
) {
    let Some(building) = data.building(def) else {
        return;
    };
    if building.w == 0 || building.h == 0 {
        return;
    }
    let (fill, outline) = if valid {
        (VALID_FILL, VALID_OUTLINE)
    } else {
        (INVALID_FILL, INVALID_OUTLINE)
    };
    for dy in 0..building.h {
        for dx in 0..building.w {
            let current = Tile {
                x: tile.x.saturating_add(u16::from(dx)),
                y: tile.y.saturating_add(u16::from(dy)),
            };
            draw_tile_diamond(current, cam, vp, fill, outline);
        }
    }
}

/// Draws one footprint tile's translucent fill and 2 px outline.
fn draw_tile_diamond(tile: Tile, cam: &Camera, vp: (f32, f32), fill: Color, outline: Color) {
    let centre = cam.screen_of(tile_center_iso(tile), vp);
    let points = diamond_points(centre.0, centre.1).map(|p| {
        (
            centre.0 + (p.0 - centre.0) * cam.zoom,
            centre.1 + (p.1 - centre.1) * cam.zoom,
        )
    });
    let corner = |index: usize| Vec2::new(points[index].0, points[index].1);
    draw_triangle(corner(0), corner(1), corner(2), fill);
    draw_triangle(corner(0), corner(2), corner(3), fill);
    for index in 0..4 {
        let from = points[index];
        let to = points[(index + 1) % 4];
        draw_line(from.0, from.1, to.0, to.1, OUTLINE_THICKNESS, outline);
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{PlayerId, Tile};
    use hf_sim::World;

    use super::Placement;

    #[test]
    fn placement_tracks_the_tile_and_validity() {
        let mut world = World::new(7);
        let cottage = world.data.building_key("cottage").expect("cottage def");
        let mut placement = Placement::default();
        assert_eq!(placement.def, None);
        assert_eq!(placement.tile, Tile::default());
        assert!(!placement.valid);

        placement = Placement::start(cottage);
        assert_eq!(placement.def, Some(cottage));
        assert_eq!(placement.tile, Tile::default());
        assert!(!placement.valid, "start does not claim validity");

        placement.update(&world, Tile { x: 5, y: 5 });
        assert_eq!(placement.tile, Tile { x: 5, y: 5 });
        assert!(placement.valid, "empty grass accepts a 2x2 cottage");

        assert!(
            world
                .spawn_building(cottage, PlayerId(0), Tile { x: 5, y: 5 })
                .is_some()
        );
        placement.update(&world, Tile { x: 6, y: 6 });
        assert!(!placement.valid, "an overlapping footprint is rejected");

        placement.update(&world, Tile { x: 63, y: 63 });
        assert!(!placement.valid, "a footprint leaving the map is rejected");

        placement.cancel();
        assert_eq!(placement.def, None);
        assert!(!placement.valid);
        placement.update(&world, Tile { x: 5, y: 5 });
        assert!(!placement.valid, "no active def is never valid");
        assert_eq!(
            placement.tile,
            Tile { x: 5, y: 5 },
            "the tile still follows the cursor"
        );

        let outpost = world.data.building_key("outpost").expect("outpost def");
        let started = Placement::start(outpost);
        assert_eq!(started.def, Some(outpost));
        assert_eq!(started.tile, Tile::default());
        assert!(!started.valid);
    }

    #[test]
    fn non_building_defs_are_never_valid() {
        let world = World::new(7);
        let settler = world.data.unit_key("settler").expect("settler def");
        let mut placement = Placement::start(settler);
        placement.update(&world, Tile { x: 5, y: 5 });
        assert_eq!(placement.tile, Tile { x: 5, y: 5 });
        assert!(!placement.valid);
    }

    #[test]
    fn wall_drag_release_returns_the_dragged_line() {
        let world = World::new(7);
        let wall = world.data.building_key("palisade").expect("palisade def");
        let mut placement = Placement::start(wall);
        assert!(!placement.drag_active());
        assert!(placement.is_wall(&world.data));
        assert!(!placement.is_gate(&world.data));

        placement.press(Tile { x: 2, y: 3 });
        assert!(placement.drag_active());
        placement.update(&world, Tile { x: 5, y: 3 });
        assert_eq!(
            placement.preview_line(&world.data),
            Some(vec![
                Tile { x: 2, y: 3 },
                Tile { x: 3, y: 3 },
                Tile { x: 4, y: 3 },
                Tile { x: 5, y: 3 },
            ])
        );

        let tiles = placement
            .release(Tile { x: 5, y: 3 }, &world.data)
            .expect("wall release returns tiles");
        assert_eq!(
            tiles,
            vec![
                Tile { x: 2, y: 3 },
                Tile { x: 3, y: 3 },
                Tile { x: 4, y: 3 },
                Tile { x: 5, y: 3 },
            ]
        );
        assert!(!placement.drag_active());
        assert_eq!(placement.preview_line(&world.data), None);
    }

    #[test]
    fn gate_click_releases_a_single_tile() {
        let world = World::new(7);
        let gate = world
            .data
            .building_key("timber_gate")
            .expect("timber_gate def");
        let mut placement = Placement::start(gate);
        assert!(placement.is_gate(&world.data));
        assert!(!placement.is_wall(&world.data));
        let tile = Tile { x: 10, y: 10 };
        placement.press(tile);
        assert_eq!(placement.preview_line(&world.data), None);
        assert_eq!(placement.release(tile, &world.data), Some(vec![tile]));
        assert!(!placement.drag_active());
    }

    #[test]
    fn release_without_press_returns_none() {
        let world = World::new(7);
        let gate = world
            .data
            .building_key("timber_gate")
            .expect("timber_gate def");
        let mut placement = Placement::start(gate);
        assert_eq!(placement.release(Tile { x: 4, y: 4 }, &world.data), None);
        assert!(!placement.drag_active());
    }

    #[test]
    fn cancel_clears_an_active_wall_drag() {
        let world = World::new(7);
        let wall = world.data.building_key("palisade").expect("palisade def");
        let mut placement = Placement::start(wall);
        placement.press(Tile { x: 2, y: 3 });
        placement.update(&world, Tile { x: 5, y: 3 });
        assert!(placement.drag_active());
        assert!(placement.preview_line(&world.data).is_some());

        placement.cancel();
        assert!(!placement.drag_active());
        assert_eq!(placement.preview_line(&world.data), None);
        assert_eq!(placement.release(Tile { x: 5, y: 3 }, &world.data), None);
    }

    #[test]
    fn release_for_a_non_building_def_returns_none() {
        let world = World::new(7);
        let settler = world.data.unit_key("settler").expect("settler def");
        let mut placement = Placement::start(settler);
        placement.press(Tile { x: 1, y: 1 });
        assert_eq!(placement.release(Tile { x: 2, y: 1 }, &world.data), None);
        assert!(!placement.drag_active());
    }
}
