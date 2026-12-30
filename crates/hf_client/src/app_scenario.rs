//! Client glue for playing a scenario (campaign missions and editor test play).

use crate::app::{App, Demo};
use crate::client_session::ClientSession;
use crate::screens::common::{ACCENT, MUTED, PANEL, draw_text_centered, fill_rect, point_in_rect};
use hf_ai::AiDifficulty;
use hf_core::PlayerId;
use hf_data::scenario::Scenario;
use hf_net::session::LocalSession;

impl App {
    /// Builds a single-player game view from a scenario, with AI slots from its player rows.
    pub fn from_scenario(scenario: &Scenario) -> Option<Self> {
        let data = hf_data::load_default().ok()?;
        let world = hf_sim::scenario::build_world(&data, scenario);
        let ais: Vec<(PlayerId, AiDifficulty)> = scenario
            .player
            .iter()
            .filter(|row| row.slot < 8)
            .filter_map(|row| {
                AiDifficulty::from_key(row.ai.trim())
                    .map(|difficulty| (PlayerId(row.slot), difficulty))
            })
            .collect();
        let game = hf_ai::Game::from_world(world).with_ais(ais);
        let map = game.world.map.clone();
        let mut app = App::new(Demo::Terrain);
        app.map = map;
        app.camera = hf_client_camera(&app.map, &game.world);
        app.session = Some(ClientSession::from(LocalSession::new(game, PlayerId(0))));
        app.replay_meta = crate::app_persist::ReplayMeta::from_world(
            app.session.as_ref()?.world(),
            scenario.seed,
        );
        app.selection = Default::default();
        app.selected = None;
        app.hover = None;
        app.selected_building = None;
        app.positions = Default::default();
        app.pings = Default::default();
        app.last_seen = Default::default();
        app.clock = crate::timing::FixedClock::new();
        let mut names = vec![String::new(); 8];
        for row in &scenario.player {
            if let Some(slot) = names.get_mut(usize::from(row.slot)) {
                *slot = row.name.clone();
            }
        }
        app.net_names = names;
        app.messages.push(scenario.briefing.clone());
        Some(app)
    }

    /// Summary line for scenario games printed by headless runs.
    pub fn scenario_summary(&self) -> Option<String> {
        let world = self.session.as_ref()?.world();
        let winner = match &world.state {
            hf_sim::GameState::Running => "running".to_owned(),
            hf_sim::GameState::Ended { winner, .. } => match winner {
                Some(player) => format!("winner p{}", player.0),
                None => "winner none".to_owned(),
            },
        };
        Some(format!(
            "scenario {}: tick {} {}",
            world.settings.map, world.tick, winner
        ))
    }

    /// Draws the latest trigger messages over the HUD.
    pub fn draw_messages(&self, vp: (f32, f32)) {
        if self.messages.is_empty() {
            return;
        }
        let lines: Vec<&String> = self.messages.iter().rev().take(2).rev().collect();
        let width = (vp.0 - 48.0).clamp(240.0, 720.0);
        let height = 26.0 * lines.len() as f32 + 12.0;
        let x = (vp.0 - width) / 2.0;
        let y = 44.0;
        fill_rect((x, y, width, height), PANEL);
        for (index, line) in lines.iter().enumerate() {
            draw_text_centered(line, vp.0 / 2.0, y + 20.0 + index as f32 * 26.0, 18, ACCENT);
        }
    }

    /// Scenario post-game overlay; returns true when its back button is clicked.
    pub fn scenario_postgame_frame(
        &mut self,
        vp: (f32, f32),
        label: &str,
        mission: Option<&str>,
    ) -> bool {
        let Some(data) = self.postgame.as_ref() else {
            return false;
        };
        let mouse = macroquad::prelude::mouse_position();
        crate::screens::postgame::draw_labeled(data, Some(mouse), label);
        if let Some(mission) = mission {
            draw_text_centered(
                &format!("Mission: {mission}"),
                vp.0 / 2.0,
                vp.1 - 44.0,
                18,
                MUTED,
            );
        }
        postgame_back_clicked(
            macroquad::prelude::is_mouse_button_pressed(macroquad::prelude::MouseButton::Left),
            mouse,
            vp,
        )
    }
}

/// True when a left click at `mouse` lands on the post-game back button for `vp`.
pub fn postgame_back_clicked(clicked: bool, mouse: (f32, f32), vp: (f32, f32)) -> bool {
    let rect = crate::screens::postgame::back_rect(vp);
    clicked && point_in_rect(rect, mouse)
}

fn hf_client_camera(map: &hf_sim::Map, world: &hf_sim::World) -> crate::camera::Camera {
    let mut camera = crate::camera::Camera::new(0.0, 0.0);
    let focus = world
        .entities
        .iter()
        .find(|entity| entity.owner == PlayerId(0) && entity.building.is_some())
        .or_else(|| {
            world
                .entities
                .iter()
                .find(|entity| entity.owner == PlayerId(0))
        })
        .map(|entity| entity.pos.tile())
        .unwrap_or(hf_core::Tile {
            x: map.width() / 2,
            y: map.height() / 2,
        });
    camera.focus_tile(focus);
    camera
}
