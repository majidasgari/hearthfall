//! Load-game browser screen (phase 21, M20 persistence).
//!
//! [`list_saves`] scans a saves directory through [`hf_net::save::read_save`],
//! skipping anything missing or corrupt. Layout and hit testing are pure helpers
//! ([`load_layout`], [`row_at`]); only [`draw_and_input`] touches macroquad.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hf_net::save::read_save;
use macroquad::prelude::{
    KeyCode, MouseButton, is_key_pressed, is_mouse_button_pressed, measure_text, mouse_position,
};
use macroquad::time::get_time;

use super::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, LABEL_FONT, MUTED, PANEL,
    PANEL_HOVER, Rect, TEXT, clip_ellipsis, draw_button, draw_heading, draw_label, draw_panel,
    draw_text_centered, fill_rect, point_in_rect, stroke_rect,
};

const SAVE_EXT: &str = "hfsave";
const ROW_H: f32 = 44.0;
const ROW_GAP: f32 = 6.0;
/// Maximum time between two clicks on the same row that counts as a double-click.
const DOUBLE_CLICK_MS: u64 = 400;
/// Packed `(row index << 32) | timestamp ms` of the last row click.
static LAST_CLICK: AtomicU64 = AtomicU64::new(0);

/// One readable save file shown in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveEntry {
    pub path: PathBuf,
    /// File stem (or file name when there is no stem).
    pub file_name: String,
    pub map: String,
    pub tick: u32,
}

/// Lists readable `*.hfsave` files in `dir`, sorted by display name. A missing
/// directory yields an empty list and corrupt files are skipped.
#[rustfmt::skip]
pub fn list_saves(dir: &Path) -> Vec<SaveEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else { return Vec::new(); };
    let mut saves = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some(SAVE_EXT) || !path.is_file() { continue; }
        let Ok(save) = read_save(&path) else { continue; };
        let file_name = path.file_stem().or_else(|| path.file_name())
            .map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        saves.push(SaveEntry { path, file_name, map: save.settings.map, tick: save.saved_at_tick });
    }
    saves.sort_by(|a, b| a.file_name.cmp(&b.file_name).then_with(|| a.path.cmp(&b.path)));
    saves
}

/// State of the load screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadState {
    pub saves: Vec<SaveEntry>,
    pub selected: Option<usize>,
    /// Error line shown above the buttons.
    pub error: Option<String>,
}

impl LoadState {
    /// Creates the screen state and scans `dir` for saves.
    pub fn new(dir: &Path) -> Self {
        let mut state = Self::default();
        state.refresh(dir);
        state
    }

    /// Rescans `dir`, dropping the selection and any previous error.
    pub fn refresh(&mut self, dir: &Path) {
        self.saves = list_saves(dir);
        self.selected = None;
        self.error = None;
    }
}

/// What the load screen asks the frontend to do after a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadAction {
    None,
    Back,
    /// Load the save at this path.
    Load(PathBuf),
}

/// Screen rectangles of the load screen; `rows` holds only the clickable rows
/// that fit inside `list`.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadLayout {
    /// Left x and baseline y of the heading.
    pub heading: (f32, f32),
    pub list: Rect,
    pub rows: Vec<Rect>,
    /// Saves that did not fit in the list panel.
    pub hidden: usize,
    pub load: Rect,
    pub back: Rect,
    /// Baseline y of the error line.
    pub error_y: f32,
}

/// Pure layout of the load screen.
#[rustfmt::skip]
pub fn load_layout(vp: (f32, f32), count: usize) -> LoadLayout {
    let margin = if vp.0 >= 640.0 { 48.0 } else { 16.0 };
    let content = (vp.0 - 2.0 * margin).clamp(160.0, 960.0);
    let left = ((vp.0 - content) / 2.0).max(0.0);
    let list_top = 76.0;
    let buttons_y = (vp.1 - 60.0).max(list_top + 80.0);
    let list = (left, list_top, content, (buttons_y - 34.0 - list_top).max(0.0));
    let pitch = ROW_H + ROW_GAP;
    let capacity = if list.3 >= ROW_H { ((list.3 + ROW_GAP) / pitch).floor() as usize } else { 0 };
    let shown = capacity.min(count);
    let rows = (0..shown).map(|i| (left, list_top + i as f32 * pitch, content, ROW_H)).collect();
    let button_w = 160.0_f32.min((content - 12.0) / 2.0).max(40.0);
    LoadLayout {
        heading: (left + 8.0, 56.0), list, rows, hidden: count - shown,
        load: (left + content - button_w, buttons_y, button_w, 44.0),
        back: (left, buttons_y, button_w, 44.0), error_y: buttons_y - 12.0,
    }
}

/// Index of the save row under `point`, if any.
pub fn row_at(layout: &LoadLayout, point: (f32, f32)) -> Option<usize> {
    layout
        .rows
        .iter()
        .position(|row| point_in_rect(*row, point))
}

/// Draws the load screen and handles input, returning the requested action.
#[rustfmt::skip]
pub fn draw_and_input(state: &mut LoadState, vp: (f32, f32)) -> LoadAction {
    let layout = load_layout(vp, state.saves.len());
    let mouse = mouse_position();
    let mut action = LoadAction::None;
    if is_mouse_button_pressed(MouseButton::Left) {
        if let Some(index) = row_at(&layout, mouse) {
            if let Some(path) = on_row_click(state, index) { action = LoadAction::Load(path); }
        } else if point_in_rect(layout.load, mouse) {
            if let Some(path) = selected_path(state) { action = LoadAction::Load(path); }
        } else if point_in_rect(layout.back, mouse) {
            action = LoadAction::Back;
        }
    }
    if is_key_pressed(KeyCode::Escape) {
        action = LoadAction::Back;
    } else if is_key_pressed(KeyCode::Enter) && let Some(path) = selected_path(state) {
        action = LoadAction::Load(path);
    }
    draw_screen(state, vp, &layout, mouse);
    action
}

/// Selects row `index`; a second click on the already selected row within
/// [`DOUBLE_CLICK_MS`] returns its path for loading.
#[rustfmt::skip]
fn on_row_click(state: &mut LoadState, index: usize) -> Option<PathBuf> {
    let now_ms = (get_time() * 1000.0).max(0.0) as u64;
    let packed = (index as u64) << 32 | (now_ms & 0xffff_ffff);
    let prev = LAST_CLICK.swap(packed, Ordering::Relaxed);
    let prev_ms = prev & 0xffff_ffff;
    let is_double = state.selected == Some(index) && prev >> 32 == index as u64
        && now_ms >= prev_ms && now_ms - prev_ms <= DOUBLE_CLICK_MS;
    if is_double && let Some(entry) = state.saves.get(index) { return Some(entry.path.clone()); }
    state.selected = Some(index);
    None
}

/// Path of the currently selected save, if the selection is still valid.
fn selected_path(state: &LoadState) -> Option<PathBuf> {
    state
        .selected
        .and_then(|index| state.saves.get(index))
        .map(|entry| entry.path.clone())
}

#[rustfmt::skip]
fn draw_screen(state: &LoadState, vp: (f32, f32), layout: &LoadLayout, mouse: (f32, f32)) {
    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    draw_heading("Load Game", layout.heading.0, layout.heading.1);
    if layout.hidden > 0 {
        let more = format!("+{} more", layout.hidden);
        let width = measure_text(&more, None, LABEL_FONT, 1.0).width;
        draw_label(&more, layout.list.0 + layout.list.2 - width, layout.heading.1, MUTED);
    }
    draw_panel(layout.list);
    if state.saves.is_empty() {
        let (cx, cy) = (layout.list.0 + layout.list.2 / 2.0, layout.list.1 + layout.list.3 / 2.0);
        draw_text_centered("No saved games found.", cx, cy, LABEL_FONT, MUTED);
    }
    for (index, row) in layout.rows.iter().enumerate() {
        let Some(entry) = state.saves.get(index) else { break; };
        draw_row(*row, entry, state.selected == Some(index), mouse);
    }
    if let Some(error) = &state.error {
        let shown = clip_ellipsis(error, layout.list.2, LABEL_FONT);
        draw_label(&shown, layout.list.0, layout.error_y, ERROR);
    }
    let kind = if state.selected.is_some() { ButtonKind::Primary } else { ButtonKind::Disabled };
    draw_button(layout.load, "Load", mouse, kind);
    draw_button(layout.back, "Back", mouse, ButtonKind::Normal);
}

#[rustfmt::skip]
fn draw_row(rect: Rect, entry: &SaveEntry, selected: bool, mouse: (f32, f32)) {
    let hover = point_in_rect(rect, mouse);
    fill_rect(rect, if selected || hover { PANEL_HOVER } else { PANEL });
    let border = if selected { ACCENT } else if hover { BORDER_HOVER } else { BORDER };
    stroke_rect(rect, if selected { 2.0 } else { 1.0 }, border);
    let baseline = rect.1 + rect.3 / 2.0 + 6.0;
    let left_x = rect.0 + 10.0;
    let right = format!("{}   tick {}", entry.map, entry.tick);
    let right_w = measure_text(&right, None, LABEL_FONT, 1.0).width;
    let right_x = rect.0 + rect.2 - 10.0 - right_w;
    draw_label(&right, right_x, baseline, MUTED);
    let name = clip_ellipsis(&entry.file_name, (right_x - 12.0 - left_x).max(20.0), LABEL_FONT);
    draw_label(&name, left_x, baseline, if selected { ACCENT } else { TEXT });
}

#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use super::*;

    #[test]
    fn missing_corrupt_and_foreign_saves_are_skipped() {
        let missing = std::env::temp_dir().join("hf_load_ui_does_not_exist_zz");
        assert!(list_saves(&missing).is_empty());
        assert!(LoadState::new(&missing).saves.is_empty());
        let dir = std::env::temp_dir().join(format!("hf_load_ui_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("broken.hfsave"), b"not a save").expect("write");
        std::fs::write(dir.join("notes.txt"), b"hello").expect("write");
        std::fs::create_dir_all(dir.join("folder.hfsave")).expect("dir named like save");
        assert!(list_saves(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_and_row_hit_test_fit_phone_and_desktop_viewports() {
        for vp in [(1280.0, 720.0), (390.0, 844.0), (320.0, 480.0)] {
            let layout = load_layout(vp, 3);
            assert_eq!(layout.rows.len(), 3);
            assert_eq!(layout.hidden, 0);
            let inside = |r: Rect, w: f32| r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= w + 0.01 && r.1 + r.3 <= vp.1 + 0.01;
            assert!(layout.rows.iter().all(|row| inside(*row, vp.0) && row.1 + row.3 <= layout.list.1 + layout.list.3 + 0.01));
            assert!(inside(layout.load, vp.0) && inside(layout.back, vp.0));
            assert!(layout.load.0 >= layout.back.0 + layout.back.2);
        }
        let layout = load_layout((800.0, 400.0), 50);
        assert!(layout.rows.len() < 50);
        assert_eq!(layout.hidden, 50 - layout.rows.len());
        assert!(layout.rows.windows(2).all(|p| p[0].1 + p[0].3 <= p[1].1));
        let (first, list) = (layout.rows[0], layout.list);
        assert_eq!(row_at(&layout, (first.0 + 5.0, first.1 + 5.0)), Some(0));
        assert_eq!(row_at(&layout, (list.0 + 5.0, list.1 + list.3 + 5.0)), None);
    }

    #[test]
    fn readable_saves_are_listed_sorted_with_map_and_tick() {
        use hf_net::save::{SAVE_VERSION, SaveFile, write_save};
        let dir = std::env::temp_dir().join(format!("hf_load_ui_real_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        for (name, tick) in [("late.hfsave", 47u32), ("early.hfsave", 3u32)] {
            let world = hf_net::replay::build_world(&Default::default(), 7, &[0, 1]);
            let save = SaveFile {
                version: SAVE_VERSION,
                settings: Default::default(),
                seed: 7,
                data_hash: 0,
                world,
                saved_at_tick: tick,
            };
            write_save(&dir.join(name), &save).expect("write save");
        }
        let state = LoadState::new(&dir);
        let names: Vec<&str> = state.saves.iter().map(|s| s.file_name.as_str()).collect();
        assert_eq!(names, ["early", "late"]);
        assert_eq!(state.saves[0].tick, 3);
        assert_eq!(state.saves[1].tick, 47);
        assert_eq!(state.saves[0].map, "default");
        assert!(state.selected.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replay_files_list_and_play_back_to_the_final_turn() {
        use crate::screens::replays::{ReplayPlayback, list_replays};
        use hf_net::replay::{Replay, write_replay};
        let dir = std::env::temp_dir().join(format!("hf_replays_ui_real_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut replay = Replay::new(Default::default(), 7, 0, vec![0, 1]);
        replay.record_turn(0, Vec::new());
        replay.record_turn(1, Vec::new());
        let path = dir.join("match.hfr");
        write_replay(&path, &replay).expect("write replay");
        let entries = list_replays(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].file_name, "match");
        assert_eq!(entries[0].ticks, 2);
        assert_eq!(entries[0].map, "default");
        let size = std::fs::metadata(&path).expect("metadata").len();
        assert_eq!(entries[0].size, size);
        let _ = std::fs::remove_dir_all(&dir);

        let mut playback = ReplayPlayback::new(replay).expect("playback");
        assert_eq!(playback.tick(), 0);
        assert_eq!(playback.advance_ms(25), 0);
        assert_eq!(playback.advance_ms(25), 1);
        assert_eq!((playback.turn, playback.tick_in_turn), (0, 1));
        playback.set_speed(2000);
        assert_eq!(playback.advance_ms(500), 4);
        assert_eq!(playback.tick(), 5);
        playback.set_speed(4000);
        assert_eq!(playback.advance_ms(2000), 3);
        assert_eq!(playback.tick(), 8);
        assert!(playback.finished());
        assert_eq!(playback.advance_ms(2000), 0);
        playback.step_tick();
        assert_eq!(playback.tick(), 8);
        playback.toggle_pause();
        playback.set_viewed_player(1);
        assert!(playback.paused);
        assert_eq!(playback.viewed_player, 1);
    }
}
