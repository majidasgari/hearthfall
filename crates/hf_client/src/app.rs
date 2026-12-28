//! Client application state: demo maps, camera input, selection and the fixed-step clock.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, TILE_POS, Tile, clamp_i32};
use hf_net::LocalSession;
use hf_sim::{Command, Map, SimEvent, World};
use macroquad::prelude::*;

use crate::camera::Camera;
use crate::iso::{iso_to_pos, pos_to_iso};
use crate::render::entities::{EntityView, Positions};
use crate::selection::{Selection, unit_at_point, units_in_rect};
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
/// First scripted destination of the match demo (position units).
const FIRST_MOVE: Pos = Pos::new(25_000, 22_500);
/// Second scripted destination of the match demo (position units).
const SECOND_MOVE: Pos = Pos::new(28_500, 26_500);

/// Everything the client shows for one local session.
pub struct App {
    pub clock: FixedClock,
    pub map: Map,
    pub camera: Camera,
    pub hover: Option<Tile>,
    pub selected: Option<Tile>,
    /// Local turn-bundle session; present only in `--demo match`.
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
        let (session, settler_ids, settler_spawns) = if demo == Demo::Match {
            match_setup()
        } else {
            (None, Vec::new(), Vec::new())
        };
        let mut app = Self {
            clock: FixedClock::new(),
            map,
            camera: Camera::new(0.0, 0.0),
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
        };
        if demo == Demo::Match {
            // Frame the midpoint of the two scripted destinations.
            let midpoint = Pos::new(
                (FIRST_MOVE.x + SECOND_MOVE.x) / 2,
                (FIRST_MOVE.y + SECOND_MOVE.y) / 2,
            );
            let (x, y) = pos_to_iso(midpoint.x, midpoint.y);
            app.camera = Camera::new(x, y);
        } else {
            app.camera.focus_tile(Tile {
                x: app.map.width() / 2,
                y: app.map.height() / 2,
            });
        }
        app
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

    /// Runs one simulation tick, including the scripted match demo triggers.
    pub fn sim_tick(&mut self, events: &mut Vec<SimEvent>) {
        let Some((turn, tick_in_turn)) = self
            .session
            .as_ref()
            .map(|session| (session.turn(), session.tick_in_turn()))
        else {
            return;
        };

        // First tick of turn 0: box-select the six settlers and order the first move.
        if !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.selection.add(&self.settler_ids);
            self.submit_settlers(FIRST_MOVE);
        }
        // First tick of turn 3: order the same six settlers to the second destination.
        if !self.scripted_second && turn == 3 && tick_in_turn == 0 {
            self.scripted_second = true;
            self.submit_settlers(SECOND_MOVE);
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
        if self.settler_ids.is_empty() {
            return;
        }
        let units = self.settler_ids.clone();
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

    /// The summary line printed once when the scripted match demo ends.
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
}

/// Spawns the scripted match army for player 0 on a deterministic 4-wide grid
/// starting at tile (20, 20): 6 settlers, 4 levy, 2 bowmen, 2 outriders, 1 knight.
fn match_setup() -> (Option<LocalSession>, Vec<EntityId>, Vec<Pos>) {
    const ROSTER: [(&str, usize); 5] = [
        ("settler", 6),
        ("levy", 4),
        ("bowman", 2),
        ("outrider", 2),
        ("knight", 1),
    ];
    let mut world = World::new(7);
    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    let mut spawn_count = 0usize;
    for (key, count) in ROSTER {
        let Some(def) = world.data.unit_key(key) else {
            continue;
        };
        for _ in 0..count {
            let x = 20 + (spawn_count % 4) as u16;
            let y = 20 + (spawn_count / 4) as u16;
            let pos = Pos::tile_center(Tile { x, y });
            if let Some(id) = world.spawn_unit(def, PlayerId(0), pos) {
                if key == "settler" {
                    settler_ids.push(id);
                    settler_spawns.push(pos);
                }
                spawn_count += 1;
            }
        }
    }
    let session = LocalSession::new(Game::from_world(world), PlayerId(0));
    (Some(session), settler_ids, settler_spawns)
}
