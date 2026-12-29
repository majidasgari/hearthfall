//! Map-click and box selection helpers for the local player's own units.

use hf_core::Tile;

use crate::app::App;
use crate::selection::{unit_at_point, units_in_rect};

impl App {
    /// Left click: replace the selection with the own unit under the cursor,
    /// toggle it with shift, or clear on empty ground without shift.
    pub(crate) fn click_select(
        &mut self,
        mouse: (f32, f32),
        tile: Tile,
        vp: (f32, f32),
        shift: bool,
    ) {
        if self.map.in_bounds(tile) {
            self.selected = Some(tile);
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let owner = session.local_player();
        match unit_at_point(session.world(), &self.camera, vp, mouse, owner) {
            Some(id) => {
                self.selected_building = None;
                self.selection.click(id, shift);
            }
            None => self.click_select_building(tile, owner, shift),
        }
    }

    /// Left drag release: shift adds the box's units, otherwise it replaces.
    pub(crate) fn box_select(&mut self, rect: (f32, f32, f32, f32), vp: (f32, f32), shift: bool) {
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
}
