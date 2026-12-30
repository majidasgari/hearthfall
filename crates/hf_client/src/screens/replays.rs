//! Replay browser and viewer controls: lists `replays/*.hfr`, rebuilds a [`World`] from a replay and steps it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hf_core::PlayerId;
use hf_core::consts::TURN_TICKS;
use hf_net::replay::{self, Replay};
use hf_sim::{Command, World};
use macroquad::prelude::*;
use macroquad::time::get_time;

use super::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, LABEL_FONT, MUTED, PANEL,
    PANEL_HOVER, Rect, TEXT, clip_ellipsis, draw_button, draw_heading, draw_label, draw_panel,
    draw_text_centered, fill_rect, point_in_rect, stroke_rect,
};

/// Playback speeds in permille: 0.5x, 1x, 2x and 4x.
pub const SPEEDS: [u32; 4] = [500, 1000, 2000, 4000];
const SPEED_LABELS: [&str; 4] = ["0.5x", "1x", "2x", "4x"];
const MAX_PLAYERS: usize = 8;
const ROW_H: f32 = 44.0;
const PITCH: f32 = 50.0;
const PAD: f32 = 12.0;
const GAP: f32 = 6.0;
const CTRL_H: f32 = 34.0;
const DOUBLE_CLICK_MS: u64 = 400;
const BAR_BG: Color = Color::new(0.04, 0.05, 0.08, 0.88);
/// Packed `(row index << 32) | timestamp ms` of the last replay row click.
static LAST_CLICK: AtomicU64 = AtomicU64::new(0);

/// One readable replay shown in the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayEntry {
    pub path: PathBuf,
    /// File stem (or file name when there is no stem).
    pub file_name: String,
    pub map: String,
    pub ticks: u32,
    pub size: u64,
}

/// Lists readable `*.hfr` files in `dir`, sorted by display name; corrupt files
/// are skipped and a missing directory yields an empty list.
#[rustfmt::skip]
pub fn list_replays(dir: &Path) -> Vec<ReplayEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else { return Vec::new(); };
    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("hfr") || !path.is_file() { continue; }
        let Ok(replay) = replay::read_replay(&path) else { continue; };
        let file_name = path.file_stem().or_else(|| path.file_name())
            .map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        let ticks = replay.final_turn();
        entries.push(ReplayEntry { file_name, map: replay.settings.map, ticks, size, path });
    }
    entries.sort_by(|a, b| a.file_name.cmp(&b.file_name).then_with(|| a.path.cmp(&b.path)));
    entries
}

/// A replay being played back into a rebuilt world.
pub struct ReplayPlayback {
    pub replay: Replay,
    pub world: World,
    /// Current turn (four ticks per turn, `tick_in_turn` in `0..TURN_TICKS`).
    pub turn: u32,
    pub tick_in_turn: u32,
    pub paused: bool,
    /// Playback speed in permille (see [`SPEEDS`]).
    pub speed_permille: u32,
    /// Player slot whose side and fog are shown.
    pub viewed_player: u8,
    acc_ms: u32,
}

#[rustfmt::skip]
impl ReplayPlayback {
    /// Rebuilds the starting world and starts playing at turn 0 and speed 1x.
    pub fn new(replay: Replay) -> Result<Self, String> {
        let world = replay::build_world(&replay.settings, replay.seed, &replay.teams);
        Ok(Self {
            replay, world, turn: 0, tick_in_turn: 0, paused: false,
            speed_permille: 1000, viewed_player: 0, acc_ms: 0,
        })
    }

    /// Advances one tick: the turn's recorded commands run on its first tick and
    /// the other ticks are empty. The world is unchanged once finished.
    pub fn step_tick(&mut self) {
        if self.finished() { return; }
        let mut events = Vec::new();
        let cmds: Vec<(PlayerId, Command)> = if self.tick_in_turn == 0 {
            self.replay.turns.iter().find(|(turn, _)| *turn == self.turn)
                .map(|(_, list)| list.iter().map(|(slot, cmd)| (PlayerId(*slot), cmd.clone())).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        self.world.step(&cmds, &mut events);
        self.tick_in_turn += 1;
        if self.tick_in_turn >= TURN_TICKS {
            self.tick_in_turn = 0;
            self.turn = self.turn.saturating_add(1);
        }
    }

    /// Adds `dt_ms` scaled by the playback speed, emits up to four 50 ms ticks and
    /// returns how many ran. Returns 0 while paused or finished.
    pub fn advance_ms(&mut self, dt_ms: u32) -> u32 {
        if self.paused || self.finished() { return 0; }
        let gained = u64::from(dt_ms) * u64::from(self.speed_permille) / 1000;
        let total = (u64::from(self.acc_ms) + gained).min(u64::from(u32::MAX));
        self.acc_ms = total as u32;
        // Fixed 50 ms ticks, at most four per call, accumulated time capped below 200 ms.
        let due = (self.acc_ms / 50).min(4);
        self.acc_ms = (self.acc_ms - due * 50).min(199);
        let mut ran = 0;
        while ran < due && !self.finished() {
            self.step_tick();
            ran += 1;
        }
        ran
    }

    /// Toggles between paused and playing.
    pub fn toggle_pause(&mut self) { self.paused = !self.paused; }
    /// Sets the playback speed in permille.
    pub fn set_speed(&mut self, permille: u32) { self.speed_permille = permille; }
    /// Sets the viewed player slot.
    pub fn set_viewed_player(&mut self, player: u8) { self.viewed_player = player; }
    /// Simulation tick of the rebuilt world.
    pub fn tick(&self) -> u32 { self.world.tick }
    /// True once the playback has run through the replay's final turn.
    pub fn finished(&self) -> bool { self.turn >= self.replay.final_turn() }
}

/// State of the replay browser and optional open viewer.
#[derive(Default)]
pub struct ReplayBrowserState {
    pub entries: Vec<ReplayEntry>,
    pub selected: Option<usize>,
    /// Error line shown in the browser.
    pub error: Option<String>,
    /// Open playback, `Some` while the viewer is showing.
    pub playback: Option<ReplayPlayback>,
}

#[rustfmt::skip]
impl ReplayBrowserState {
    /// Creates the browser state and scans `dir` for replays.
    pub fn new(dir: &Path) -> Self {
        let mut state = Self::default();
        state.refresh(dir);
        state
    }

    /// Rescans `dir`, clearing the selection and any previous error.
    pub fn refresh(&mut self, dir: &Path) {
        self.entries = list_replays(dir);
        self.selected = None;
        self.error = None;
    }
}

/// What the replay screen asks the frontend to do after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayAction {
    None,
    Back,
}

/// Viewer player buttons: highest slot in teams/commands + 1, clamped to 2..=8.
pub fn player_count(replay: &Replay) -> usize {
    let hi = replay
        .teams
        .iter()
        .copied()
        .chain(
            replay
                .turns
                .iter()
                .flat_map(|(_, cmds)| cmds.iter().map(|(slot, _)| *slot)),
        )
        .map(|slot| usize::from(slot.min(7)) + 1)
        .max()
        .unwrap_or(0);
    hi.clamp(2, MAX_PLAYERS)
}

/// Screen rectangles of the viewer control overlay; `speed` is parallel to [`SPEEDS`].
#[derive(Clone, Debug, PartialEq)]
pub struct ViewerLayout {
    pub bar: Rect,
    pub list: Rect,
    pub pause: Rect,
    pub speed: [Rect; 4],
    pub players: Vec<Rect>,
    pub status: Rect,
}

/// Pure layout of the viewer control overlay for `player_count` player buttons.
#[rustfmt::skip]
pub fn viewer_layout(vp: (f32, f32), player_count: usize) -> ViewerLayout {
    let count = player_count.clamp(1, MAX_PLAYERS);
    let avail = (vp.0 - 2.0 * PAD).max(1.0);
    let (row2, row3) = (PAD + 40.0, PAD + 80.0);
    let list = (PAD, PAD, 84.0, CTRL_H);
    let pause = (PAD + 84.0 + GAP, PAD, 116.0, CTRL_H);
    let sx = pause.0 + 116.0 + GAP + 4.0;
    let sw = ((avail - 3.0 * GAP) / 4.0).max(1.0).floor();
    let pw = ((avail - GAP * count.saturating_sub(1) as f32) / count as f32).max(1.0).floor().min(72.0);
    let speed = std::array::from_fn(|i| (PAD + i as f32 * (sw + GAP), row2, sw, CTRL_H));
    let players = (0..count).map(|i| (PAD + i as f32 * (pw + GAP), row3, pw, CTRL_H)).collect();
    ViewerLayout {
        bar: (0.0, 0.0, vp.0, row3 + CTRL_H + PAD), list, pause,
        status: (sx, PAD, (vp.0 - PAD - sx).max(0.0), CTRL_H), speed, players,
    }
}

#[rustfmt::skip]
fn draw_viewer(playback: &ReplayPlayback, layout: &ViewerLayout, mouse: (f32, f32)) {
    fill_rect(layout.bar, BAR_BG);
    fill_rect((0.0, layout.bar.3 - 1.0, layout.bar.2, 1.0), BORDER);
    draw_button(layout.list, "List", mouse, ButtonKind::Normal);
    let pause = if playback.paused { ("Resume", ButtonKind::Primary) } else { ("Pause", ButtonKind::Normal) };
    draw_button(layout.pause, pause.0, mouse, pause.1);
    if layout.status.2 >= 24.0 {
        let total = playback.replay.final_turn();
        let mut line = format!("Turn {}/{}  Tick {}", playback.turn.min(total), total, playback.tick());
        if playback.paused { line.push_str("  [PAUSED]"); }
        if playback.finished() { line.push_str("  [END]"); }
        let shown = clip_ellipsis(&line, layout.status.2, LABEL_FONT);
        let color = if playback.finished() { ACCENT } else { TEXT };
        draw_label(&shown, layout.status.0, layout.status.1 + layout.status.3 / 2.0 + 6.0, color);
    }
    for (index, rect) in layout.speed.iter().enumerate() {
        let active = playback.speed_permille == SPEEDS[index];
        let kind = if active { ButtonKind::Primary } else { ButtonKind::Normal };
        draw_button(*rect, SPEED_LABELS[index], mouse, kind);
    }
    for (index, rect) in layout.players.iter().enumerate() {
        let active = usize::from(playback.viewed_player) == index;
        let kind = if active { ButtonKind::Primary } else { ButtonKind::Normal };
        draw_button(*rect, &format!("P{index}"), mouse, kind);
    }
}

/// Draws the viewer control overlay for the open playback, without input handling
/// (redundant when [`draw_and_input`] is called, which already draws it).
pub fn draw_viewer_hud(state: &ReplayBrowserState, vp: (f32, f32)) {
    if let Some(playback) = state.playback.as_ref() {
        let layout = viewer_layout(vp, player_count(&playback.replay));
        draw_viewer(playback, &layout, mouse_position());
    }
}

/// Draws the browser or viewer overlay and handles input. While a playback is open
/// the caller draws `state.playback.world()` underneath; Space pauses, the speed
/// buttons select 0.5x..4x, the P buttons switch the viewed player and List
/// (or Escape) returns to the replay list.
#[rustfmt::skip]
pub fn draw_and_input(state: &mut ReplayBrowserState, vp: (f32, f32)) -> ReplayAction {
    let mouse = mouse_position();
    let click = is_mouse_button_pressed(MouseButton::Left);
    if state.playback.is_some() {
        let Some(playback) = state.playback.as_mut() else { return ReplayAction::None; };
        let mut leave = is_key_pressed(KeyCode::Escape);
        if is_key_pressed(KeyCode::Space) { playback.toggle_pause(); }
        let layout = viewer_layout(vp, player_count(&playback.replay));
        if click {
            leave |= point_in_rect(layout.list, mouse);
            if point_in_rect(layout.pause, mouse) { playback.toggle_pause(); }
            for (index, rect) in layout.speed.iter().enumerate() {
                if point_in_rect(*rect, mouse) { playback.set_speed(SPEEDS[index]); }
            }
            for (index, rect) in layout.players.iter().enumerate() {
                if point_in_rect(*rect, mouse) { playback.set_viewed_player(index as u8); }
            }
        }
        draw_viewer(playback, &layout, mouse);
        if leave { state.playback = None; }
        return ReplayAction::None;
    }

    let margin = if vp.0 >= 640.0 { 48.0 } else { 16.0 };
    let content = (vp.0 - 2.0 * margin).clamp(160.0, 960.0);
    let left = ((vp.0 - content) / 2.0).max(0.0);
    let button_y = (vp.1 - 60.0).max(156.0);
    let list = (left, 76.0, content, (button_y - 110.0).max(0.0));
    let fit = if list.3 >= ROW_H { ((list.3 + PITCH - ROW_H) / PITCH).floor() as usize } else { 0 };
    let rows: Vec<Rect> = (0..fit.min(state.entries.len())).map(|i| (left, 76.0 + i as f32 * PITCH, content, ROW_H)).collect();
    let bw = 160.0_f32.min((content - 12.0) / 2.0).max(40.0);
    let play = (left + content - bw, button_y, bw, 44.0);
    let back = (left, button_y, bw, 44.0);
    let mut action = ReplayAction::None;
    let mut open: Option<usize> = None;
    if click {
        if let Some(index) = rows.iter().position(|row| point_in_rect(*row, mouse)) {
            let now_ms = (get_time() * 1000.0).max(0.0) as u64;
            let packed = (index as u64) << 32 | (now_ms & 0xffff_ffff);
            let prev = LAST_CLICK.swap(packed, Ordering::Relaxed);
            let prev_ms = prev & 0xffff_ffff;
            let double = state.selected == Some(index) && prev >> 32 == index as u64
                && now_ms >= prev_ms && now_ms - prev_ms <= DOUBLE_CLICK_MS;
            if double { open = Some(index); } else { state.selected = Some(index); }
        } else if point_in_rect(play, mouse) {
            open = state.selected;
        } else if point_in_rect(back, mouse) {
            action = ReplayAction::Back;
        }
    }
    if is_key_pressed(KeyCode::Escape) {
        action = ReplayAction::Back;
    } else if open.is_none() && action == ReplayAction::None && is_key_pressed(KeyCode::Enter) {
        open = state.selected;
    }
    if let Some(index) = open && let Some(entry) = state.entries.get(index).cloned() {
        match replay::read_replay(&entry.path).and_then(ReplayPlayback::new) {
            Ok(playback) => { state.playback = Some(playback); state.error = None; }
            Err(error) => state.error = Some(format!("Cannot open {}: {error}", entry.file_name)),
        }
    }
    if state.playback.is_some() { return action; }

    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    draw_heading("Replays", list.0 + 8.0, 56.0);
    draw_panel(list);
    if state.entries.is_empty() {
        let (cx, cy) = (list.0 + list.2 / 2.0, list.1 + list.3 / 2.0);
        draw_text_centered("No replays found.", cx, cy, LABEL_FONT, MUTED);
    }
    for (index, row) in rows.iter().enumerate() {
        let Some(entry) = state.entries.get(index) else { break; };
        let selected = state.selected == Some(index);
        let hover = point_in_rect(*row, mouse);
        fill_rect(*row, if selected || hover { PANEL_HOVER } else { PANEL });
        let border = if selected { ACCENT } else if hover { BORDER_HOVER } else { BORDER };
        stroke_rect(*row, if selected { 2.0 } else { 1.0 }, border);
        let size = if entry.size < 1024 {
            format!("{} B", entry.size)
        } else if entry.size < 1024 * 1024 {
            format!("{:.1} KB", entry.size as f32 / 1024.0)
        } else {
            format!("{:.1} MB", entry.size as f32 / (1024.0 * 1024.0))
        };
        let line = format!("{}   {}   tick {}   {size}", entry.file_name, entry.map, entry.ticks);
        let shown = clip_ellipsis(&line, (row.2 - 20.0).max(20.0), LABEL_FONT);
        let y = row.1 + row.3 / 2.0 + 6.0;
        draw_label(&shown, row.0 + 10.0, y, if selected { ACCENT } else { TEXT });
    }
    if let Some(error) = &state.error {
        let shown = clip_ellipsis(error, list.2, LABEL_FONT);
        draw_label(&shown, list.0, play.1 - 12.0, ERROR);
    }
    let kind = if state.selected.is_some() { ButtonKind::Primary } else { ButtonKind::Disabled };
    draw_button(play, "Play", mouse, kind);
    draw_button(back, "Back", mouse, ButtonKind::Normal);
    action
}

#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use super::*;

    #[test]
    fn missing_and_corrupt_replays_are_skipped() {
        let dir = std::env::temp_dir().join(format!("hf_replays_ui_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("broken.hfr"), b"nope").expect("write");
        std::fs::write(dir.join("notes.txt"), b"hello").expect("write");
        assert!(list_replays(&dir).is_empty());
        assert!(list_replays(&std::env::temp_dir().join("hf_replays_ui_missing_zz")).is_empty());
        let state = ReplayBrowserState::new(&dir);
        assert!(state.entries.is_empty() && state.selected.is_none() && state.playback.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layouts_stay_inside_desktop_and_phone_viewports() {
        assert_eq!(SPEEDS, [500, 1000, 2000, 4000]);
        assert_eq!(player_count(&Replay::new(Default::default(), 1, 0, Vec::new())), 2);
        for vp in [(1280.0, 720.0), (480.0, 800.0), (320.0, 480.0)] {
            for n in [2usize, 8] {
                let v = viewer_layout(vp, n);
                assert_eq!(v.players.len(), n);
                let all = [&[v.list, v.pause, v.status][..], &v.speed[..], &v.players[..]].concat();
                assert!(all.iter().all(|r| r.0 >= 0.0 && r.0 + r.2 <= vp.0 + 0.01 && r.1 + r.3 <= v.bar.3 + 0.01));
                assert!(v.bar.3 <= vp.1);
                assert!(v.players.windows(2).all(|p| p[0].0 + p[0].2 <= p[1].0));
                assert!(v.speed.windows(2).all(|p| p[0].0 + p[0].2 <= p[1].0));
            }
        }
    }
}
