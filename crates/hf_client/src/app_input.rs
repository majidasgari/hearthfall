//! Camera input helpers: pointer edge gate and the "go to Hall" focus.

use hf_core::PlayerId;
use hf_sim::{Entity, Pos, World};
use macroquad::prelude::{MouseButton, is_mouse_button_down};

use crate::app::App;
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
