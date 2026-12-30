//! Persistence glue for the client: save/load helpers, replay recording and
//! the pause overlay with its Save button (phase 21, M20 tasks 20.1-20.2).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use hf_ai::Game;
use hf_core::consts::TURN_TICKS;
use hf_core::{PlayerId, Pos};
use hf_net::replay::{Replay, build_world, write_replay};
use hf_net::save::{SAVE_VERSION, SaveFile, write_save};
use hf_sim::{Command, MatchSettings, SimEvent, World};
use macroquad::prelude::{Color, MouseButton, is_mouse_button_pressed, mouse_position};

use crate::app::{App, Demo};
use crate::client_session::ClientSession;
use crate::screens::common::{
    ACCENT, ButtonKind, MUTED, PANEL, draw_button, draw_text_centered, fill_rect, point_in_rect,
};
use crate::screens::replays::{ReplayBrowserState, ReplayPlayback};

/// Metadata needed to start a [`Replay`] for the current match.
#[derive(Clone, Debug)]
pub struct ReplayMeta {
    pub settings: MatchSettings,
    pub seed: u64,
    pub data_hash: u64,
    pub teams: Vec<u8>,
    /// True only for worlds built by `hf_net::replay::build_world` with these
    /// settings, seed and teams, so replay verification can rebuild them.
    pub can_record: bool,
}

impl ReplayMeta {
    /// Metadata for any world; not replay-recordable by default (custom demo
    /// worlds and save-resumed worlds are not rebuilt by the replay format).
    pub fn from_world(world: &World, seed: u64) -> Self {
        Self {
            settings: world.settings.clone(),
            seed,
            data_hash: data_hash_or_zero(),
            teams: world.settings.teams.clone(),
            can_record: false,
        }
    }

    /// Metadata for a canonical world built by `build_world` (network matches).
    pub fn canonical(world: &World, seed: u64) -> Self {
        Self {
            can_record: true,
            ..Self::from_world(world, seed)
        }
    }
}

fn data_hash_or_zero() -> u64 {
    hf_data::load_default()
        .map(|data| hf_data::data_hash(&data))
        .unwrap_or(0)
}

fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

impl App {
    /// Builds a game view around a loaded save, wrapping the saved world in a
    /// single-player [`crate::client_session::LocalSession`].
    pub fn from_save(save: SaveFile, player: u8) -> Self {
        let mut app = App::new(Demo::Terrain);
        app.map = save.world.map.clone();
        app.camera = center_camera(&app.map);
        let game = Game::from_world(save.world);
        app.session = Some(ClientSession::from(hf_net::LocalSession::new(
            game,
            PlayerId(player),
        )));
        app.replay_meta = ReplayMeta {
            settings: save.settings,
            seed: save.seed,
            data_hash: save.data_hash,
            teams: Vec::new(),
            can_record: false,
        };
        app.selection = Default::default();
        app.selected = None;
        app.hover = None;
        app.selected_building = None;
        app.positions = Default::default();
        app.pings = Default::default();
        app.last_seen = Default::default();
        app.clock = crate::timing::FixedClock::new();
        app
    }

    /// Opens the replay browser, optionally opening `file` straight into the viewer.
    pub fn from_replays(file: Option<PathBuf>) -> Self {
        let mut app = App::new(Demo::Terrain);
        let mut state = ReplayBrowserState::new(Path::new("replays"));
        if let Some(path) = file {
            match hf_net::replay::read_replay(&path).and_then(ReplayPlayback::new) {
                Ok(playback) => state.playback = Some(playback),
                Err(error) => state.error = Some(format!("Cannot open replay: {error}")),
            }
        } else if state.entries.is_empty() {
            match sample_playback() {
                Ok(playback) => state.playback = Some(playback),
                Err(error) => state.error = Some(error),
            }
        } else if let Some(entry) = state.entries.first()
            && let Ok(playback) =
                hf_net::replay::read_replay(&entry.path).and_then(ReplayPlayback::new)
        {
            state.playback = Some(playback);
        }
        app.replay_ui = Some(state);
        app.sync_replay_map();
        app
    }

    /// Keeps the app map and camera in sync with the open replay playback.
    pub fn sync_replay_map(&mut self) {
        let Some(playback) = self
            .replay_ui
            .as_ref()
            .and_then(|state| state.playback.as_ref())
        else {
            return;
        };
        if self.map.width() != playback.world.map.width()
            || self.map.height() != playback.world.map.height()
        {
            self.map = playback.world.map.clone();
            self.camera = center_camera(&self.map);
        }
    }

    /// Records periodic checksums and, once a recordable match ended, returns
    /// the finished replay without writing it. The turn in which the match
    /// ended is finished on the live session first so the live world and the
    /// replay's 4-ticks-per-turn verification agree at the final checksum.
    pub(crate) fn update_replay_recording(&mut self, events: &mut Vec<SimEvent>) -> Option<Replay> {
        if self.replay_saved {
            return None;
        }
        let tick = self.session.as_ref()?.world().tick;
        if tick.is_multiple_of(TURN_TICKS)
            && tick >= TURN_TICKS
            && (tick / TURN_TICKS - 1).is_multiple_of(hf_net::protocol::CHECKSUM_EVERY_TURNS)
        {
            let turn = tick / TURN_TICKS - 1;
            let hash = self.session.as_ref()?.world().checksum();
            if self.replay_checksums.last() != Some(&(turn, hash)) {
                self.replay_checksums.push((turn, hash));
            }
        }
        if matches!(
            self.session.as_ref()?.world().state,
            hf_sim::GameState::Running
        ) {
            return None;
        }
        self.replay_saved = true;
        if !self.replay_meta.can_record {
            return None;
        }
        while self.session.as_ref()?.tick_in_turn() != 0 {
            self.session.as_mut()?.step_tick(events);
        }
        let session = self.session.as_ref()?;
        let completed_turns = session.world().tick / TURN_TICKS;
        if completed_turns == 0 {
            return None;
        }
        let history: Vec<_> = session
            .history()
            .iter()
            .filter(|(turn, _)| *turn < completed_turns)
            .cloned()
            .collect();
        if history.is_empty() {
            return None;
        }
        let last_turn = completed_turns - 1;
        let hash = session.world().checksum();
        if self.replay_checksums.last() != Some(&(last_turn, hash)) {
            self.replay_checksums.push((last_turn, hash));
        }
        let meta = self.replay_meta.clone();
        let mut replay = Replay::new(meta.settings, meta.seed, meta.data_hash, meta.teams);
        for (turn, cmds) in history {
            replay.record_turn(turn, cmds);
        }
        for &(turn, hash) in &self.replay_checksums {
            replay.record_checksum(turn, hash);
        }
        Some(replay)
    }

    /// Records periodic checksums and writes the replay once the match ended.
    pub(crate) fn record_persistence_tick(&mut self, events: &mut Vec<SimEvent>) {
        let Some(replay) = self.update_replay_recording(events) else {
            return;
        };
        let dir = Path::new("replays");
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let path = dir.join(format!("{}.hfr", timestamp()));
        let _ = write_replay(&path, &replay);
    }

    /// Writes the current session world to `saves/<timestamp>.hfsave`.
    pub fn save_game(&mut self) -> Result<PathBuf, String> {
        let Some(session) = self.session.as_ref() else {
            return Err("no active match to save".to_owned());
        };
        let world = session.world().clone();
        let save = SaveFile {
            version: SAVE_VERSION,
            settings: world.settings.clone(),
            seed: self.replay_meta.seed,
            data_hash: self.replay_meta.data_hash,
            saved_at_tick: world.tick,
            world,
        };
        let dir = Path::new("saves");
        std::fs::create_dir_all(dir).map_err(|err| format!("cannot create saves: {err}"))?;
        let path = dir.join(format!("{}.hfsave", timestamp()));
        write_save(&path, &save).map_err(|err| format!("cannot write save: {err}"))?;
        Ok(path)
    }

    /// Draws the pause overlay and handles its buttons. Returns true when the
    /// player asked to leave the match.
    pub fn pause_frame(&mut self, vp: (f32, f32)) -> bool {
        let (width, height) = vp;
        fill_rect((0.0, 0.0, width, height), Color::new(0.0, 0.0, 0.0, 0.55));
        let panel_w = 320.0_f32.min((width - 32.0).max(120.0));
        let panel_h = 286.0_f32.min((height - 32.0).max(120.0));
        let x = (width - panel_w) / 2.0;
        let y = (height - panel_h) / 2.0;
        fill_rect((x, y, panel_w, panel_h), PANEL);
        draw_text_centered("PAUSED", width / 2.0, y + 44.0, 30, ACCENT);
        let bw = (panel_w - 48.0).max(80.0);
        let resume = (x + 24.0, y + 74.0, bw, 42.0);
        let save = (x + 24.0, y + 128.0, bw, 42.0);
        let back = (x + 24.0, y + 182.0, bw, 42.0);
        let mouse = mouse_position();
        draw_button(resume, "Resume", mouse, ButtonKind::Primary);
        draw_button(save, "Save game", mouse, ButtonKind::Normal);
        draw_button(back, "Main menu", mouse, ButtonKind::Normal);
        if let Some(line) = self.pause_message.as_ref() {
            draw_text_centered(line, width / 2.0, y + 250.0, 16, MUTED);
        }
        if !is_mouse_button_pressed(MouseButton::Left) {
            return false;
        }
        if point_in_rect(resume, mouse) {
            self.paused = false;
            false
        } else if point_in_rect(save, mouse) {
            match self.save_game() {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.pause_message = Some(format!("Saved {name}"));
                }
                Err(error) => self.pause_message = Some(error),
            }
            false
        } else if point_in_rect(back, mouse) {
            self.paused = false;
            true
        } else {
            false
        }
    }
}

fn center_camera(map: &hf_sim::Map) -> crate::camera::Camera {
    let mut camera = crate::camera::Camera::new(0.0, 0.0);
    camera.focus_tile(hf_core::Tile {
        x: map.width() / 2,
        y: map.height() / 2,
    });
    camera
}

/// Deterministic sample replay used by `--demo replay` when no files exist.
fn sample_playback() -> Result<ReplayPlayback, String> {
    let settings = MatchSettings::default();
    let mut world = build_world(&settings, 21, &[]);
    let own: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.owner == PlayerId(0) && e.unit.is_some())
        .map(|e| e.id)
        .collect();
    let mut replay = Replay::new(settings, 21, data_hash_or_zero(), Vec::new());
    let mut events = Vec::new();
    for turn in 0..80u32 {
        let cmds: Vec<(u8, Command)> = if turn % 10 == 0 {
            let step = i32::try_from((turn / 10) % 6).unwrap_or(0);
            let row = i32::try_from((turn / 10) % 4).unwrap_or(0);
            vec![(
                0,
                Command::Move {
                    units: own.clone(),
                    to: Pos::new((8 + step * 2) * 1000 + 500, (14 + row) * 1000 + 500),
                    queue: false,
                },
            )]
        } else {
            Vec::new()
        };
        replay.record_turn(turn, cmds.clone());
        let world_cmds: Vec<_> = cmds
            .iter()
            .map(|(slot, cmd)| (PlayerId(*slot), cmd.clone()))
            .collect();
        world.step(&world_cmds, &mut events);
        for _ in 1..TURN_TICKS {
            world.step(&[], &mut events);
        }
        if turn.is_multiple_of(20) {
            replay.record_checksum(turn, world.checksum());
        }
    }
    ReplayPlayback::new(replay)
}

#[cfg(test)]
#[path = "app_persist_tests.rs"]
mod tests;
