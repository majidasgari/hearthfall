//! Options screen with the Hotkeys page (M19 controls, task 19.3).
//!
//! The page lists every action from [`crate::hotkeys::ACTIONS`] in a scrollable column
//! with its current chord. Clicking a row enters capture mode ("Press a key..."); the
//! next non-modifier key press rebinds it through [`Hotkeys::set`] and saves the table.
//! Escape cancels capture, and a Reset to defaults button restores the default table.

use crate::hotkeys::{ACTIONS, Hotkeys, KeyChord};
use crate::screens::common::{
    self, ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, FIELD_BG, LABEL_FONT, MUTED,
    PANEL, PANEL_HOVER, PRIMARY_BG, Rect, TEXT,
};
use macroquad::prelude::{
    KeyCode, MouseButton, get_keys_pressed, is_key_down, is_mouse_button_pressed, measure_text,
    mouse_position, mouse_wheel,
};

const MARGIN: f32 = 32.0;
const ROW_H: f32 = 36.0;
const ROW_GAP: f32 = 4.0;
const ROW_PITCH: f32 = ROW_H + ROW_GAP;
const WHEEL_STEP: f32 = 48.0;
const TAB_W: f32 = 112.0;
const TAB_H: f32 = 34.0;
const TAB_GAP: f32 = 8.0;
const TABS: [&str; 4] = ["Video", "Audio", "Hotkeys", "Gameplay"];
const ACTIVE_TAB: usize = 2;
const HINT: &str = "Click an action, then press a new key. Escape cancels.";

/// State of the Options screen. Constructed once when the screen is opened.
pub struct OptionsState {
    pub hotkeys: Hotkeys,
    /// Action id waiting for a key press, if any.
    pub capture: Option<String>,
    /// Vertical scroll offset of the action list in pixels.
    pub scroll: f32,
    /// Last load/save/rebind error, shown above the bottom bar.
    pub error: Option<String>,
}

/// What the Options screen asks the frontend to do after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsAction {
    None,
    Back,
}

impl Default for OptionsState {
    fn default() -> Self {
        let (hotkeys, error) = Hotkeys::load();
        OptionsState {
            hotkeys,
            capture: None,
            scroll: 0.0,
            error,
        }
    }
}

impl OptionsState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Clone, Copy, Debug)]
struct Layout {
    list: Rect,
    reset: Rect,
    back: Rect,
    tabs: [Rect; 4],
    hint_x: f32,
    hint_max_w: f32,
    error_y: f32,
}

fn layout(vp: (f32, f32)) -> Layout {
    let (width, height) = vp;
    let mut tabs = [(0.0, 0.0, 0.0, 0.0); 4];
    for (index, rect) in tabs.iter_mut().enumerate() {
        *rect = (
            MARGIN + index as f32 * (TAB_W + TAB_GAP),
            62.0,
            TAB_W,
            TAB_H,
        );
    }
    let list_w = (width - 2.0 * MARGIN).max(0.0);
    let list_h = (height - 112.0 - 88.0).max(0.0);
    let hint_x = MARGIN + 4.0 * (TAB_W + TAB_GAP) + 16.0;
    Layout {
        list: (MARGIN, 112.0, list_w, list_h),
        reset: (MARGIN, height - 54.0, 220.0, 38.0),
        back: (width - MARGIN - 160.0, height - 54.0, 160.0, 38.0),
        tabs,
        hint_x,
        hint_max_w: (width - MARGIN - hint_x).max(0.0),
        error_y: height - 64.0,
    }
}

fn max_scroll(list: Rect, rows: usize) -> f32 {
    let content = rows as f32 * ROW_PITCH - ROW_GAP;
    (content - list.3).max(0.0)
}

fn row_rect(list: Rect, index: usize, scroll: f32) -> Rect {
    (
        list.0,
        list.1 + index as f32 * ROW_PITCH - scroll,
        list.2,
        ROW_H,
    )
}

fn row_at(list: Rect, scroll: f32, point: (f32, f32)) -> Option<usize> {
    if !common::point_in_rect(list, point) {
        return None;
    }
    let offset = point.1 - list.1 + scroll;
    if offset < 0.0 {
        return None;
    }
    let index = (offset / ROW_PITCH).floor() as usize;
    if index >= ACTIONS.len() || offset - index as f32 * ROW_PITCH > ROW_H {
        return None;
    }
    Some(index)
}

fn chord_conflict(hotkeys: &Hotkeys, action: &str) -> bool {
    let Some(chord) = hotkeys.chord_for(action) else {
        return false;
    };
    hotkeys
        .bindings
        .iter()
        .any(|(id, other)| id != action && *other == chord)
}

/// Handles a pending key capture. Escape cancels without binding; modifier-only presses
/// are ignored; the first bindable key rebinds the action and saves the table.
fn handle_capture_keys(state: &mut OptionsState) {
    let Some(action) = state.capture.clone() else {
        return;
    };
    let pressed = get_keys_pressed();
    if pressed.contains(&KeyCode::Escape) {
        state.capture = None;
        state.error = None;
        return;
    }
    let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
    let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
    let mut keys: Vec<KeyCode> = pressed.into_iter().collect();
    keys.sort_by_key(|key| *key as u32);
    let Some(chord) = keys
        .into_iter()
        .find_map(|key| KeyChord::from_keycode(key, ctrl, shift, alt))
    else {
        return;
    };
    state.capture = None;
    match state.hotkeys.set(&action, chord) {
        Ok(()) => state.error = state.hotkeys.save().err(),
        Err(message) => state.error = Some(message),
    }
}

fn row_text_baseline(rect: Rect) -> f32 {
    rect.1 + ROW_H * 0.5 + f32::from(LABEL_FONT) * 0.35
}

fn draw_rows(state: &OptionsState, lay: &Layout, mouse: (f32, f32)) {
    common::fill_rect(lay.list, FIELD_BG);
    common::stroke_rect(lay.list, 1.0, BORDER);
    if lay.list.3 <= 0.0 || lay.list.2 <= 0.0 {
        return;
    }
    let hovered = row_at(lay.list, state.scroll, mouse);
    let list_top = lay.list.1;
    let list_bottom = lay.list.1 + lay.list.3;
    for (index, (id, label)) in ACTIONS.iter().enumerate() {
        let rect = row_rect(lay.list, index, state.scroll);
        let top = rect.1.max(list_top);
        let bottom = (rect.1 + rect.3).min(list_bottom);
        if bottom - top < ROW_H * 0.6 {
            continue;
        }
        let capturing = state.capture.as_deref() == Some(*id);
        let hover = hovered == Some(index);
        let background = if capturing {
            PRIMARY_BG
        } else if hover {
            PANEL_HOVER
        } else {
            PANEL
        };
        let border = if capturing {
            ACCENT
        } else if hover {
            BORDER_HOVER
        } else {
            BORDER
        };
        common::fill_rect((rect.0, top, rect.2, bottom - top), background);
        if bottom - top >= ROW_H - 0.5 {
            common::stroke_rect(rect, 1.5, border);
        }
        let baseline = row_text_baseline(rect);
        common::draw_label(
            label,
            rect.0 + 12.0,
            baseline,
            if capturing { ACCENT } else { TEXT },
        );
        let (chord_text, chord_color) = if capturing {
            ("Press a key...".to_owned(), ACCENT)
        } else {
            let text = state
                .hotkeys
                .label(id)
                .unwrap_or_else(|| "Unbound".to_owned());
            let color = if chord_conflict(&state.hotkeys, id) {
                ERROR
            } else {
                TEXT
            };
            (text, color)
        };
        let shown = common::clip_ellipsis(&chord_text, rect.2 * 0.5, LABEL_FONT);
        let shown_w = measure_text(&shown, None, LABEL_FONT, 1.0).width;
        let right = rect.0 + rect.2 - 12.0;
        common::draw_label(&shown, right - shown_w, baseline, chord_color);
    }
}

/// Draws the Options screen and processes its input for one frame.
pub fn draw_and_input(state: &mut OptionsState, vp: (f32, f32)) -> OptionsAction {
    let lay = layout(vp);
    let mouse = mouse_position();
    if state.capture.is_some() {
        handle_capture_keys(state);
    }
    let limit = max_scroll(lay.list, ACTIONS.len());
    let wheel = mouse_wheel().1;
    if wheel != 0.0 && common::point_in_rect(lay.list, mouse) {
        state.scroll = (state.scroll - wheel * WHEEL_STEP).clamp(0.0, limit);
    } else {
        state.scroll = state.scroll.clamp(0.0, limit);
    }

    common::fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    common::draw_heading("Options", MARGIN, 42.0);
    for (index, name) in TABS.iter().enumerate() {
        let kind = if index == ACTIVE_TAB {
            ButtonKind::Primary
        } else {
            ButtonKind::Normal
        };
        common::draw_button(lay.tabs[index], name, mouse, kind);
    }
    if lay.hint_max_w > 60.0 {
        let hint = common::clip_ellipsis(HINT, lay.hint_max_w, LABEL_FONT);
        common::draw_label(&hint, lay.hint_x, 84.0, MUTED);
    }
    draw_rows(state, &lay, mouse);

    if let Some(error) = &state.error {
        let shown = common::clip_ellipsis(error, lay.list.2, LABEL_FONT);
        common::draw_label(&shown, MARGIN, lay.error_y, ERROR);
    }
    common::draw_button(lay.reset, "Reset to defaults", mouse, ButtonKind::Normal);
    common::draw_button(lay.back, "Back", mouse, ButtonKind::Primary);

    if !is_mouse_button_pressed(MouseButton::Left) {
        return OptionsAction::None;
    }
    if common::point_in_rect(lay.back, mouse) {
        state.capture = None;
        return OptionsAction::Back;
    }
    if common::point_in_rect(lay.reset, mouse) {
        state.hotkeys.reset_defaults();
        state.capture = None;
        state.error = state.hotkeys.save().err();
        return OptionsAction::None;
    }
    if state.capture.is_none()
        && let Some(index) = row_at(lay.list, state.scroll, mouse)
    {
        state.capture = Some(ACTIONS[index].0.to_owned());
        state.error = None;
    }
    OptionsAction::None
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: Rect = (32.0, 112.0, 1216.0, 528.0);

    #[test]
    fn scroll_is_clamped_to_content() {
        let limit = max_scroll(LIST, ACTIONS.len());
        assert!(limit > 0.0);
        assert_eq!(limit, ACTIONS.len() as f32 * ROW_PITCH - ROW_GAP - LIST.3);
        assert_eq!(max_scroll(LIST, 1), 0.0);
        assert_eq!(
            max_scroll((0.0, 0.0, 100.0, 0.0), ACTIONS.len()),
            ACTIONS.len() as f32 * ROW_PITCH - ROW_GAP
        );
    }

    #[test]
    fn row_hit_testing_accounts_for_scroll_and_gaps() {
        let first = row_rect(LIST, 0, 0.0);
        assert_eq!(row_at(LIST, 0.0, (first.0 + 10.0, first.1 + 5.0)), Some(0));
        assert_eq!(
            row_at(LIST, 0.0, (first.0 + 10.0, first.1 + ROW_H + 1.0)),
            None
        );
        let second = row_rect(LIST, 1, 0.0);
        assert_eq!(
            row_at(LIST, 0.0, (second.0 + 10.0, second.1 + 5.0)),
            Some(1)
        );
        // Scrolled down: the top of row 0 leaves the list. A point at the top edge of
        // the list still hits row 0, while scrolled-out rows cannot be hit.
        assert_eq!(row_at(LIST, 20.0, (first.0 + 10.0, LIST.1 + 5.0)), Some(0));
        assert_eq!(row_at(LIST, 0.0, (first.0 + 10.0, LIST.1 - 1.0)), None);
        assert_eq!(
            row_at(LIST, 0.0, (first.0 + 10.0, row_rect(LIST, 0, 20.0).1 - 1.0)),
            None
        );
    }

    #[test]
    fn layout_stays_inside_viewport() {
        for vp in [(1280.0, 720.0), (800.0, 600.0), (1920.0, 1080.0)] {
            let lay = layout(vp);
            for rect in [lay.list, lay.reset, lay.back, lay.tabs[0], lay.tabs[3]] {
                assert!(rect.0 >= 0.0 && rect.1 >= 0.0);
                assert!(rect.0 + rect.2 <= vp.0 + 0.001, "{rect:?} in {vp:?}");
                assert!(rect.1 + rect.3 <= vp.1 + 0.001, "{rect:?} in {vp:?}");
            }
            assert!(lay.list.2 > 0.0 && lay.list.3 > 0.0);
        }
    }
}
