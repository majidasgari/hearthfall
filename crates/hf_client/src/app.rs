//! Client application state: demo maps, camera input, selection and the fixed-step clock.

use hf_core::{EntityId, Pos, TILE_POS, Tile, clamp_i32};
use hf_net::LocalSession;
use hf_sim::{Command, Map, SimEvent};
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::iso_to_pos;
use crate::render::entities::{EntityView, Positions};
use crate::selection::{Selection, unit_at_point, units_in_rect};
use crate::setup::{
    FIRST_MOVE, PATHING_CROSS_X, PATHING_TARGET, SECOND_MOVE, demo_camera, match_setup,
    pathing_setup,
};
use crate::timing::FixedClock;

pub use crate::demo_map::Demo;
use crate::demo_map::demo_map as build_demo_map;

/// Iso units per second for WASD and arrow-key panning (before the zoom division).
const PAN_SPEED: f32 = 600.0;
/// Iso units per second for edge scrolling (before the zoom division).
const EDGE_SCROLL_SPEED: f32 = 400.0;
/// Distance in pixels from a screen edge that triggers edge scrolling.
const EDGE_MARGIN: f32 = 20.0;
/// Mouse travel in pixels that turns a left click into a box-selection drag.
const DRAG_THRESHOLD: f32 = 4.0;

/// Everything the client shows for one local session.
pub struct App {
    /// Which `--demo` this app runs.
    pub demo: Demo,
    pub clock: FixedClock,
    pub map: Map,
    pub camera: Camera,
    pub hover: Option<Tile>,
    pub selected: Option<Tile>,
    /// Local turn-bundle session; present in `--demo match` and `--demo pathing`.
    pub session: Option<LocalSession>,
    pub selection: Selection,
    pub positions: Positions,
    pub view: EntityView,
    /// Previous mouse position while the middle button drags the camera.
    drag_prev: Option<(f32, f32)>,
    /// Where the current left-button drag started.
    select_drag: Option<(f32, f32)>,
    scripted_first: bool,
    scripted_second: bool,
    settler_ids: Vec<EntityId>,
    settler_spawns: Vec<Pos>,
}

impl App {
    /// Creates the app for a demo map, with the camera framing the action.
    pub fn new(demo: Demo) -> Self {
        let map = build_demo_map(demo);
        let (session, settler_ids, settler_spawns) = match demo {
            Demo::Match => match_setup(),
            Demo::Pathing => pathing_setup(),
            _ => (None, Vec::new(), Vec::new()),
        };
        let camera = demo_camera(demo, &map);
        Self {
            demo,
            clock: FixedClock::new(),
            map,
            camera,
            hover: None,
            selected: None,
            session,
            selection: Selection::default(),
            positions: Positions::default(),
            view: EntityView { anim_ms: 0 },
            drag_prev: None,
            select_drag: None,
            scripted_first: false,
            scripted_second: false,
            settler_ids,
            settler_spawns,
        }
    }

    /// Builds one of the deterministic demo maps.
    pub fn demo_map(demo: Demo) -> Map {
        build_demo_map(demo)
    }

    /// Handles keyboard, edge, middle-drag, wheel, selection and order input.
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

        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.select_drag = Some(mouse);
        }
        if is_mouse_button_released(MouseButton::Left)
            && let Some(start) = self.select_drag.take()
        {
            let dx = mouse.0 - start.0;
            let dy = mouse.1 - start.1;
            if dx * dx + dy * dy >= DRAG_THRESHOLD * DRAG_THRESHOLD {
                let rect = (
                    start.0.min(mouse.0),
                    start.1.min(mouse.1),
                    start.0.max(mouse.0),
                    start.1.max(mouse.1),
                );
                self.box_select(rect, vp, shift);
            } else {
                self.click_select(mouse, tile, vp, shift);
            }
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            self.order_move(mouse, vp);
        }
    }

    /// Left click: replace the selection with the own unit under the cursor,
    /// toggle it with shift, or clear on empty ground without shift.
    fn click_select(&mut self, mouse: (f32, f32), tile: Tile, vp: (f32, f32), shift: bool) {
        if self.map.in_bounds(tile) {
            self.selected = Some(tile);
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let owner = session.local_player();
        match unit_at_point(session.world(), &self.camera, vp, mouse, owner) {
            Some(id) => self.selection.click(id, shift),
            None if !shift => self.selection.clear(),
            None => {}
        }
    }

    /// Left drag release: shift adds the box's units, otherwise it replaces.
    fn box_select(&mut self, rect: (f32, f32, f32, f32), vp: (f32, f32), shift: bool) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let owner = session.local_player();
        let ids = units_in_rect(session.world(), &self.camera, vp, rect, owner);
        if shift {
            self.selection.add(&ids);
        } else {
            self.selection.clear();
            self.selection.add(&ids);
        }
    }

    /// Right click: order the selected units to the ground position under the
    /// cursor, clamped to the map bounds.
    fn order_move(&mut self, mouse: (f32, f32), vp: (f32, f32)) {
        if self.selection.is_empty() {
            return;
        }
        let iso = self.camera.iso_of_screen(mouse, vp);
        let (px, py) = iso_to_pos(iso.0, iso.1);
        let max_x = i32::from(self.map.width()) * TILE_POS;
        let max_y = i32::from(self.map.height()) * TILE_POS;
        let to = Pos::new(
            clamp_i32(px.round() as i32, 0, max_x),
            clamp_i32(py.round() as i32, 0, max_y),
        );
        let units = self.selection.units.clone();
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.submit(vec![Command::Move {
            units,
            to,
            queue: false,
        }]);
    }

    /// Runs one simulation tick, including the scripted match/pathing demo triggers.
    pub fn sim_tick(&mut self, events: &mut Vec<SimEvent>) {
        let Some((turn, tick_in_turn)) = self
            .session
            .as_ref()
            .map(|session| (session.turn(), session.tick_in_turn()))
        else {
            return;
        };

        // First tick of turn 0: box-select the six settlers and order the first move.
        if self.demo == Demo::Match && !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.selection.add(&self.settler_ids);
            self.submit_settlers(FIRST_MOVE);
        }
        // First tick of turn 3: order the same six settlers to the second destination.
        if self.demo == Demo::Match && !self.scripted_second && turn == 3 && tick_in_turn == 0 {
            self.scripted_second = true;
            self.submit_settlers(SECOND_MOVE);
        }
        // First tick of turn 0 for pathing: select all 100 settlers and order one Move.
        if self.demo == Demo::Pathing && !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.selection.add(&self.settler_ids);
            self.submit_move(self.settler_ids.clone(), PATHING_TARGET);
        }

        let Some(session) = self.session.as_mut() else {
            return;
        };
        self.positions.snapshot(session.world());
        session.step_tick(events);
        self.selection.retain_alive(session.world());
    }

    /// Queues a Move for the six demo settlers; does nothing without them.
    fn submit_settlers(&mut self, to: Pos) {
        let units = self.settler_ids.clone();
        self.submit_move(units, to);
    }

    /// Queues one Move for `units`; does nothing for an empty list or no session.
    fn submit_move(&mut self, units: Vec<EntityId>, to: Pos) {
        if units.is_empty() {
            return;
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.submit(vec![Command::Move {
            units,
            to,
            queue: false,
        }]);
    }

    /// Draws the 1 px white rubber band while a left-button drag is active.
    pub fn draw_drag_rect(&self) {
        let Some(start) = self.select_drag else {
            return;
        };
        let mouse = mouse_position();
        let dx = mouse.0 - start.0;
        let dy = mouse.1 - start.1;
        if dx * dx + dy * dy < DRAG_THRESHOLD * DRAG_THRESHOLD {
            return;
        }
        draw_rectangle_lines(
            start.0.min(mouse.0),
            start.1.min(mouse.1),
            dx.abs(),
            dy.abs(),
            1.0,
            WHITE,
        );
    }

    /// The summary line printed when the scripted match demo ends.
    pub fn match_summary(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        let world = session.world();
        let moved = self
            .settler_ids
            .iter()
            .zip(&self.settler_spawns)
            .filter(|&(id, spawn)| {
                world
                    .entities
                    .get(*id)
                    .is_some_and(|entity| entity.pos != *spawn)
            })
            .count();
        Some(format!(
            "demo match: units {} selected {} ticks {} moved {}",
            world.entities.len(),
            self.selection.len(),
            world.tick,
            moved
        ))
    }

    /// Number of live units strictly past the choke wall (`pos.x > 31_000`).
    pub fn units_across(&self) -> usize {
        let Some(session) = self.session.as_ref() else {
            return 0;
        };
        session
            .world()
            .entities
            .iter()
            .filter(|entity| entity.unit.is_some() && entity.pos.x > PATHING_CROSS_X)
            .count()
    }

    /// The summary line printed when the running demo ends, if it has one.
    pub fn summary(&self) -> Option<String> {
        match self.demo {
            Demo::Match => self.match_summary(),
            Demo::Pathing => {
                let session = self.session.as_ref()?;
                let world = session.world();
                let units = world
                    .entities
                    .iter()
                    .filter(|entity| entity.unit.is_some())
                    .count();
                Some(format!(
                    "demo pathing: units {units} across {} ticks {}",
                    self.units_across(),
                    world.tick
                ))
            }
            _ => None,
        }
    }
}
