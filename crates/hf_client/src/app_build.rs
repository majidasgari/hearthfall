//! Placement-mode input and the scripted `--demo build` commands.

use hf_core::EntityId;
use hf_sim::Command;
use macroquad::prelude::{KeyCode, MouseButton, is_key_pressed, is_mouse_button_pressed};

use crate::app::{App, Demo};
use crate::setup::{BUILD_BARRACKS_TILE, BUILD_COTTAGE_TILE};
use crate::ui::command_panel;

impl App {
    /// True when a left click at `mouse` would land on a drawn command-panel button,
    /// so the click must not also start a selection or a move order.
    pub(crate) fn panel_pointer_blocked(&self, mouse: (f32, f32), vp: (f32, f32)) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        command_panel::panel_applies(session.world(), session.local_player(), &self.selection)
            && command_panel::button_at(mouse, vp).is_some()
    }

    /// Handles left click (place), right click / Escape (cancel) while placing.
    pub(crate) fn handle_placement_input(&mut self, mouse: (f32, f32), vp: (f32, f32)) {
        let tile = self.camera.tile_under(mouse, vp);
        let in_bounds = self.map.in_bounds(tile);
        self.hover = in_bounds.then_some(tile);
        let Some(def) = self.placement.def else {
            return;
        };
        if let Some(session) = self.session.as_ref() {
            self.placement.update(session.world(), tile);
        }
        if is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right) {
            self.placement.cancel();
            return;
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let units = self.selection.units.clone();
            if in_bounds
                && !units.is_empty()
                && let Some(session) = self.session.as_mut()
            {
                session.submit(vec![Command::Build {
                    units,
                    def,
                    tile,
                    queue: false,
                }]);
            }
            self.placement.cancel();
        }
    }

    /// Submits the build demo's scripted commands at turns 0, 60 and 200.
    pub(crate) fn script_build(&mut self, turn: u32, tick_in_turn: u32) {
        if tick_in_turn != 0 || self.demo != Demo::Build {
            return;
        }
        match self.build_stage {
            0 if turn == 0 => {
                self.selection.add(&self.settler_ids);
                let units: Vec<EntityId> = self.settler_ids.iter().copied().take(3).collect();
                let Some(def) = self
                    .session
                    .as_ref()
                    .and_then(|session| session.world().data.building_key("barracks"))
                else {
                    return;
                };
                if !units.is_empty()
                    && let Some(session) = self.session.as_mut()
                {
                    session.submit(vec![Command::Build {
                        units,
                        def,
                        tile: BUILD_BARRACKS_TILE,
                        queue: false,
                    }]);
                }
                self.build_stage = 1;
            }
            1 if turn == 60 => {
                let settler = self
                    .session
                    .as_ref()
                    .and_then(|session| session.world().data.unit_key("settler"));
                let Some((hall, def)) = self.build_hall.zip(settler) else {
                    return;
                };
                if let Some(session) = self.session.as_mut() {
                    session.submit(vec![Command::Train {
                        building: hall,
                        def,
                        count: 2,
                    }]);
                }
                self.build_stage = 2;
            }
            2 if turn == 200 => {
                let units: Vec<EntityId> =
                    self.settler_ids.iter().copied().skip(3).take(2).collect();
                let Some(def) = self
                    .session
                    .as_ref()
                    .and_then(|session| session.world().data.building_key("cottage"))
                else {
                    return;
                };
                if !units.is_empty()
                    && let Some(session) = self.session.as_mut()
                {
                    session.submit(vec![Command::Build {
                        units,
                        def,
                        tile: BUILD_COTTAGE_TILE,
                        queue: false,
                    }]);
                }
                self.build_stage = 3;
            }
            _ => {}
        }
    }
}
