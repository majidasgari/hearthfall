//! Camera input helpers: pointer edge gate and the "go to Hall" focus.

use hf_core::{EntityId, PlayerId};
use hf_sim::{Entity, Pos, World};
use macroquad::prelude::{
    KeyCode, MouseButton, get_frame_time, is_key_down, is_mouse_button_down,
    is_mouse_button_pressed, is_mouse_button_released, mouse_position, mouse_wheel,
};

use crate::app::{App, DRAG_THRESHOLD, EDGE_SCROLL_SPEED, PAN_SPEED};
use crate::iso::pos_to_iso;
use crate::render::minimap::minimap_tile_at;

/// Distance in pixels from a screen edge that triggers edge scrolling.
const EDGE_MARGIN: f32 = 20.0;

/// Edge-scroll axes; zero unless the pointer is inside the window.
pub(crate) fn edge_axes(mouse: (f32, f32), vp: (f32, f32)) -> (f32, f32) {
    if !(0.0 < mouse.0 && mouse.0 < vp.0 && 0.0 < mouse.1 && mouse.1 < vp.1) {
        return (0.0, 0.0);
    }
    let axis = |p: f32, size: f32| {
        if p < EDGE_MARGIN {
            -1.0
        } else if p > size - EDGE_MARGIN {
            1.0
        } else {
            0.0
        }
    };
    (axis(mouse.0, vp.0), axis(mouse.1, vp.1))
}

impl App {
    /// Left click or drag inside the minimap centres the camera on that tile.
    /// Returns true while the minimap owns the pointer so the map click logic
    /// does not also run.
    pub(crate) fn handle_minimap_click(&mut self, mouse: (f32, f32), vp: (f32, f32)) -> bool {
        if !is_mouse_button_down(MouseButton::Left) {
            return false;
        }
        let Some(tile) = minimap_tile_at(mouse, vp, self.map.width(), self.map.height()) else {
            return false;
        };
        self.camera.focus_tile(tile);
        self.camera.clamp_to_map(&self.map, vp);
        self.select_drag = None;
        true
    }

    /// `H`: centre the camera on the local player's Hall, else first owned
    /// building, else first owned unit.
    pub(crate) fn focus_home(&mut self, vp: (f32, f32)) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let world = session.world();
        let owner = session.local_player();
        if let Some(pos) = home_target(world, owner) {
            let (x, y) = pos_to_iso(pos.x, pos.y);
            self.camera.x = x;
            self.camera.y = y;
            self.camera.clamp_to_map(&self.map, vp);
        }
    }
}

/// Picks the focus target for `H`: own Hall, else first building, else first unit.
fn home_target(world: &World, owner: PlayerId) -> Option<Pos> {
    let hall = world.data.building_key("hall");
    let is_building = |e: &&Entity| e.owner == owner && e.building.is_some();
    world
        .entities
        .iter()
        .find(|e| is_building(e) && Some(e.def) == hall)
        .or_else(|| world.entities.iter().find(is_building))
        .or_else(|| {
            world
                .entities
                .iter()
                .find(|e| e.owner == owner && e.unit.is_some() && e.resource.is_none())
        })
        .map(|e| e.pos)
}

impl App {
    /// Cycles the selection and camera to the next idle settler or military unit.
    pub(crate) fn focus_idle_unit(&mut self, vp: (f32, f32), military: bool) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let world = session.world();
        let owner = session.local_player();
        let mut ids: Vec<EntityId> = world
            .entities
            .iter()
            .filter(|entity| {
                if entity.owner != owner || entity.hp <= 0 || entity.resource.is_some() {
                    return false;
                }
                let Some(unit) = entity.unit.as_ref() else {
                    return false;
                };
                if unit.garrisoned.is_some() || unit.order != hf_sim::Order::Idle {
                    return false;
                }
                let Some(def) = world.data.unit(entity.def) else {
                    return false;
                };
                let is_military = def.tags.iter().any(|tag| {
                    matches!(
                        tag.as_str(),
                        "infantry" | "archer" | "cavalry" | "siege" | "ship"
                    )
                });
                if military { is_military } else { !is_military }
            })
            .map(|entity| entity.id)
            .collect();
        ids.sort();
        if ids.is_empty() {
            return;
        }
        let index = self.idle_cursor % ids.len();
        self.idle_cursor = index + 1;
        let id = ids[index];
        self.selection.clear();
        self.selection.add(&[id]);
        self.selected_building = None;
        self.selected_buildings.clear();
        if let Some(entity) = world.entities.get(id) {
            let (x, y) = pos_to_iso(entity.pos.x, entity.pos.y);
            self.camera.x = x;
            self.camera.y = y;
            self.camera.clamp_to_map(&self.map, vp);
        }
    }

    /// Handles keyboard, edge, middle-drag, wheel, selection and order input.
    pub fn handle_input(&mut self, vp: (f32, f32)) {
        let dt = get_frame_time();
        let zoom = self.camera.zoom;
        let mouse = mouse_position();
        self.queue_panel.handle_input();
        if self.hotkeys.pressed("pause") {
            self.paused = !self.paused;
        }
        if self.hotkeys.pressed("jump_alert")
            && let Some(pos) = self.alerts.last_position()
        {
            let (x, y) = pos_to_iso(pos.x, pos.y);
            self.camera.x = x;
            self.camera.y = y;
        }
        if self.hotkeys.pressed("go_hall") {
            self.focus_home(vp);
        }
        if self.hotkeys.pressed("idle_settler") {
            self.focus_idle_unit(vp, false);
        }
        if self.hotkeys.pressed("idle_military") {
            self.focus_idle_unit(vp, true);
        }
        if self.handle_minimap_click(mouse, vp) {
            return;
        }

        if self.placement.def.is_some() {
            self.handle_placement_input(mouse, vp);
            return;
        }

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
            self.camera.clamp_to_map(&self.map, vp);
        }

        let (edge_x, edge_y) = if self.settings.edge_scroll {
            edge_axes(mouse, vp)
        } else {
            (0.0, 0.0)
        };
        if edge_x != 0.0 || edge_y != 0.0 {
            let step = EDGE_SCROLL_SPEED * dt / zoom;
            self.camera.pan_iso(edge_x * step, edge_y * step);
            self.camera.clamp_to_map(&self.map, vp);
        }

        if is_mouse_button_down(MouseButton::Middle) {
            if let Some(prev) = self.drag_prev {
                let dx = mouse.0 - prev.0;
                let dy = mouse.1 - prev.1;
                self.camera.pan_iso(-dx / zoom, -dy / zoom);
                self.camera.clamp_to_map(&self.map, vp);
            }
            self.drag_prev = Some(mouse);
        } else {
            self.drag_prev = None;
        }

        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            self.camera.zoom_at(mouse, vp, 1.0 + 0.1 * wheel_y);
            self.camera.clamp_to_map(&self.map, vp);
        }

        let tile = self.camera.tile_under(mouse, vp);
        self.hover = self.map.in_bounds(tile).then_some(tile);
        self.place_ping();

        // A click on the command grid is handled by the panel, not by selection.
        let over_panel = self.panel_pointer_blocked(mouse, vp);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if !over_panel {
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
    }
}
