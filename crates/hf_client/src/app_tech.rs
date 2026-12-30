//! The `--demo tech` script and panel-action translation.

use hf_core::DefId;
use hf_sim::Command;

use crate::app::{App, Demo};
use crate::ui::command_panel::PanelAction;
use crate::ui::queue_panel;

impl App {
    /// Submits the tech demo's scripted research commands at turns 0, 250 and 300.
    pub(crate) fn script_tech(&mut self, turn: u32, tick_in_turn: u32) {
        if tick_in_turn != 0 || self.demo != Demo::Tech {
            return;
        }
        let Some(hall) = self.tech_hall else {
            return;
        };
        let Some(session) = self.session.as_mut() else {
            return;
        };
        match self.tech_stage {
            0 if turn == 0 => {
                if let Some(def) = session.world().data.tech_key("era_2") {
                    session.submit(vec![Command::Research {
                        building: hall,
                        def,
                    }]);
                }
                self.tech_stage = 1;
            }
            1 if turn == 250 => {
                if let Some(def) = session.world().data.tech_key("shoulder_packs") {
                    session.submit(vec![Command::Research {
                        building: hall,
                        def,
                    }]);
                }
                self.tech_stage = 2;
            }
            2 if turn == 300 => {
                let player = session.local_player();
                let era = session.world().player(player).map(|player| player.era);
                if era == Some(2)
                    && let Some(def) = session.world().data.tech_key("era_3")
                {
                    session.submit(vec![Command::Research {
                        building: hall,
                        def,
                    }]);
                }
                self.tech_stage = 3;
            }
            _ => {}
        }
    }

    /// Translates command-panel actions into queued commands. Returns a building
    /// definition when the caller should start placement mode.
    pub fn apply_panel_actions(&mut self, actions: Vec<PanelAction>) -> Option<DefId> {
        let building = self.selected_building;
        let buildings = self.selected_buildings.clone();
        let units = self.selection.units.clone();
        let shift = macroquad::input::is_key_down(macroquad::prelude::KeyCode::LeftShift)
            || macroquad::input::is_key_down(macroquad::prelude::KeyCode::RightShift);
        let session = self.session.as_mut()?;
        let mut placement = None;
        for action in actions {
            match action {
                PanelAction::Build(def) => placement = Some(def),
                PanelAction::Train(def) => {
                    if let Some(building) = building {
                        let commands = if shift && buildings.len() > 1 {
                            queue_panel::spread_train_commands(
                                session.world(),
                                session.local_player(),
                                &buildings,
                                building,
                                def,
                                1,
                            )
                        } else {
                            vec![Command::Train {
                                building,
                                def,
                                count: 1,
                            }]
                        };
                        session.submit(commands);
                    }
                }
                PanelAction::Research(def) => {
                    if let Some(building) = building {
                        session.submit(vec![Command::Research { building, def }]);
                    }
                }
                PanelAction::CancelQueue(slot) => {
                    if let Some(building) = building {
                        session.submit(vec![Command::CancelQueue { building, slot }]);
                    }
                }
                PanelAction::SetStance(stance) => {
                    if !units.is_empty() {
                        session.submit(vec![Command::SetStance {
                            units: units.clone(),
                            stance,
                        }]);
                    }
                }
                PanelAction::Stop => {
                    if !units.is_empty() {
                        session.submit(vec![Command::Stop {
                            units: units.clone(),
                        }]);
                    }
                }
            }
        }
        placement
    }
}
