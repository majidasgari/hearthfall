//! Top-level flow between the editor, the campaign screen and scenario games.

use crate::app::{App, Demo};
use crate::frontend::Launch;
use crate::screens::campaign::{self, CampaignState};
use crate::screens::editor::{self, EditorState};
use hf_sim::GameState;

/// True when the frame loop must exit the running match: replay Back, pause-menu
/// exit, or Escape leaving a scenario game.
pub fn exit_match(replay_back: bool, leave_match: bool, leave_scenario: bool) -> bool {
    replay_back || leave_match || leave_scenario
}

/// Where the currently running game came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    None,
    Editor,
    Campaign(String),
}

/// Editor/campaign screens and the state needed to return to them after a game.
pub struct ScenarioScreens {
    pub editor: Option<EditorState>,
    pub campaign: Option<CampaignState>,
    pub editor_saved: Option<EditorState>,
    pub campaign_saved: Option<CampaignState>,
    pub origin: Origin,
    mission_recorded: bool,
}

impl ScenarioScreens {
    /// Initializes from `--demo editor` or `--demo campaign`.
    pub fn new(demo: Option<Demo>) -> Self {
        Self {
            editor: (demo == Some(Demo::Editor)).then(EditorState::demo),
            campaign: (demo == Some(Demo::Campaign)).then(CampaignState::new),
            editor_saved: None,
            campaign_saved: None,
            origin: Origin::None,
            mission_recorded: false,
        }
    }

    /// Drops editor/campaign state when `--replay` takes over.
    pub fn clear_for_replay(&mut self) {
        self.editor = None;
        self.campaign = None;
    }

    /// True while an editor or campaign screen owns the frame.
    pub fn active(&self) -> bool {
        self.editor.is_some() || self.campaign.is_some()
    }

    /// True when the running app is a scenario game.
    pub fn is_scenario(&self) -> bool {
        !matches!(self.origin, Origin::None)
    }

    /// Mission id of the running campaign game, if any.
    pub fn campaign_mission(&self) -> Option<String> {
        match &self.origin {
            Origin::Campaign(mission) => Some(mission.clone()),
            _ => None,
        }
    }

    /// True when the running scenario game came from editor Test Play.
    pub fn editor_origin(&self) -> bool {
        matches!(self.origin, Origin::Editor)
    }

    /// Caption for the post-game back button of an editor/campaign scenario.
    pub fn scenario_back_label(&self) -> Option<&'static str> {
        match &self.origin {
            Origin::Editor => Some("Back to editor"),
            Origin::Campaign(_) => Some("Back to campaign"),
            Origin::None => None,
        }
    }

    /// True when Escape leaves a scenario game, including its post-game screen,
    /// unless a building placement is in progress.
    pub fn escape_leaves_scenario(&self, placing: bool, escape_pressed: bool) -> bool {
        !placing && self.is_scenario() && escape_pressed
    }

    /// Opens the screen requested by the main menu.
    pub fn open_menu_launch(&mut self, launch: Launch) {
        match launch {
            Launch::Editor => self.editor = Some(EditorState::new()),
            Launch::Campaign => self.campaign = Some(CampaignState::new()),
        }
    }

    /// Draws the active editor/campaign screen; returns an app when a scenario starts.
    pub fn draw(&mut self, vp: (f32, f32)) -> Option<App> {
        if let Some(state) = self.editor.as_mut() {
            match editor::draw_and_input(state, vp) {
                editor::EditorAction::Back => {
                    self.editor = None;
                    self.editor_saved = None;
                }
                editor::EditorAction::TestPlay(scenario) => {
                    let saved = self.editor.take();
                    if let Some(built) = App::from_scenario(&scenario) {
                        self.editor_saved = saved;
                        self.origin = Origin::Editor;
                        return Some(built);
                    }
                    self.editor = saved;
                }
                editor::EditorAction::None => {}
            }
        } else if let Some(state) = self.campaign.as_mut() {
            match campaign::draw_and_input(state, vp) {
                campaign::CampaignAction::Back => self.campaign = None,
                campaign::CampaignAction::Start { mission, scenario } => {
                    let saved = self.campaign.take();
                    if let Some(built) = App::from_scenario(&scenario) {
                        self.campaign_saved = saved;
                        self.origin = Origin::Campaign(mission);
                        self.mission_recorded = false;
                        return Some(built);
                    }
                    self.campaign = saved;
                    if let Some(state) = self.campaign.as_mut() {
                        state.error = Some("cannot build scenario".to_owned());
                    }
                }
                campaign::CampaignAction::None => {}
            }
        }
        None
    }

    /// Records the running campaign mission when the local player has won.
    pub fn record_completion(&mut self, app: &App) {
        let Origin::Campaign(mission) = &self.origin else {
            return;
        };
        if self.mission_recorded || app.postgame.is_none() {
            return;
        }
        let won = app.session.as_ref().is_some_and(|session| {
            matches!(
                session.world().state,
                GameState::Ended {
                    winner: Some(player),
                    ..
                } if player.0 == 0
            )
        });
        if !won {
            return;
        }
        self.mission_recorded = true;
        let mission = mission.clone();
        if let Some(state) = self.campaign_saved.as_mut() {
            state.mark_completed(&mission);
        }
    }

    /// Returns from a scenario game to its editor or campaign screen.
    pub fn leave_restore(&mut self) {
        match std::mem::replace(&mut self.origin, Origin::None) {
            Origin::Editor => {
                self.editor = self.editor_saved.take();
            }
            Origin::Campaign(_) => {
                if let Some(mut state) = self.campaign_saved.take() {
                    state.reload_progress();
                    self.campaign = Some(state);
                } else {
                    self.campaign = Some(CampaignState::new());
                }
            }
            Origin::None => {}
        }
        self.mission_recorded = false;
    }

    /// Clears the scenario origin after a normal match.
    pub fn clear_origin(&mut self) {
        self.origin = Origin::None;
        self.mission_recorded = false;
    }

    /// Applies the match exit: restore the editor/campaign for a scenario exit,
    /// otherwise clear the origin. Returns true when a screen was restored.
    pub fn finish_scenario_exit(&mut self, leave_scenario: bool) -> bool {
        if leave_scenario {
            self.leave_restore();
            true
        } else {
            self.clear_origin();
            false
        }
    }
}
