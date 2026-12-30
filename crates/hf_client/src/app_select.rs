//! Map-click and box selection helpers for the local player's own units.

use hf_core::Tile;
use macroquad::prelude::*;

use crate::app::{App, DRAG_THRESHOLD};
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
                self.selected_buildings.clear();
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
            self.selected_building = None;
            self.selected_buildings.clear();
        }
    }
}

impl App {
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
}
