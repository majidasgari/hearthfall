//! Placement-mode input and the scripted `--demo build` commands.

use hf_core::{EntityId, PlayerId, Pos, TILE_POS, Tile, clamp_i32};
use hf_sim::Command;
use macroquad::prelude::{
    MouseButton, is_key_down, is_mouse_button_pressed, is_mouse_button_released,
};

use crate::app::{App, Demo};
use crate::iso::iso_to_pos;
use crate::setup::{BUILD_BARRACKS_TILE, BUILD_COTTAGE_TILE};
use crate::ui::command_panel;

impl App {
    /// Right click: order the selected units to the ground position under the
    /// cursor, clamped to the map bounds.
    pub(crate) fn order_move(&mut self, mouse: (f32, f32), vp: (f32, f32)) {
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
        let queue = is_key_down(macroquad::prelude::KeyCode::LeftShift)
            || is_key_down(macroquad::prelude::KeyCode::RightShift);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.submit(vec![Command::Move { units, to, queue }]);
    }

    /// Left click on the map with no unit under the cursor: select an own
    /// building, or clear the selection on empty ground (unless shift is held).
    pub(crate) fn click_select_building(&mut self, tile: Tile, owner: PlayerId, shift: bool) {
        let building = self.session.as_ref().and_then(|session| {
            let world = session.world();
            world.building_at(tile).filter(|&id| {
                world
                    .entities
                    .get(id)
                    .is_some_and(|entity| entity.owner == owner && entity.hp > 0)
            })
        });
        if let Some(id) = building {
            self.selection.clear();
            let primary = self.selected_building;
            let same = primary.is_some_and(|primary| {
                self.session.as_ref().is_some_and(|session| {
                    let world = session.world();
                    let a = world.entities.get(primary).map(|entity| entity.def);
                    let b = world.entities.get(id).map(|entity| entity.def);
                    a.is_some() && a == b
                })
            });
            if shift && same {
                if !self.selected_buildings.contains(&id) {
                    self.selected_buildings.push(id);
                }
            } else {
                self.selected_building = Some(id);
                self.selected_buildings = vec![id];
            }
        } else if !shift {
            self.selection.clear();
            self.selected_building = None;
            self.selected_buildings.clear();
        }
    }

    /// Drops selected buildings that no longer exist.
    pub(crate) fn retain_selected_building(&mut self) {
        self.selected_building = self.selected_building.filter(|id| {
            self.session
                .as_ref()
                .and_then(|session| session.world().entities.get(*id))
                .is_some_and(|entity| entity.building.is_some())
        });
        let Some(primary) = self.selected_building else {
            self.selected_buildings.clear();
            return;
        };
        let primary_def = self
            .session
            .as_ref()
            .and_then(|session| session.world().entities.get(primary))
            .map(|entity| entity.def);
        let world_ids: Vec<EntityId> = self
            .selected_buildings
            .iter()
            .copied()
            .filter(|id| {
                self.session.as_ref().is_some_and(|session| {
                    let world = session.world();
                    world.entities.get(*id).is_some_and(|entity| {
                        entity.building.is_some() && Some(entity.def) == primary_def
                    })
                })
            })
            .collect();
        self.selected_buildings = world_ids;
    }

    /// True when a left click at `mouse` would land on a drawn command-panel button,
    /// so the click must not also start a selection or a move order.
    pub(crate) fn panel_pointer_blocked(&self, mouse: (f32, f32), vp: (f32, f32)) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        command_panel::pointer_over_scaled(
            session.world(),
            session.local_player(),
            &self.selection,
            self.selected_building,
            mouse,
            vp,
            &self.settings,
        )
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
        let cancel =
            self.hotkeys.pressed("cancel_build") || is_mouse_button_pressed(MouseButton::Right);
        if cancel {
            self.placement.cancel();
            return;
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            self.placement.press(tile);
        }
        if is_mouse_button_released(MouseButton::Left) {
            let units = self.selection.units.clone();
            let tiles = self
                .session
                .as_ref()
                .and_then(|session| self.placement.release(tile, &session.world().data));
            if let Some(tiles) = tiles
                && !units.is_empty()
                && let Some(session) = self.session.as_mut()
            {
                // Wall drags produce one Build per tile; gates and other
                // buildings produce a single Build at the clicked tile.
                let commands: Vec<Command> = tiles
                    .into_iter()
                    .map(|tile| Command::Build {
                        units: units.clone(),
                        def,
                        tile,
                        queue: false,
                    })
                    .collect();
                session.submit(commands);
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
