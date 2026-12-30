//! Options screen with four pages: Video, Audio, Gameplay and Hotkeys (task 22.1).
//!
//! The screen edits a [`Settings`] value loaded from `~/.config/hearthfall/settings.toml`.
//! Video has fullscreen, UI scale (75%..150% in 25 permille steps) and FPS toggles;
//! Audio has master, music and sfx sliders (0..100% mapped to 0..=1000 permille);
//! Gameplay has colour-blind palette and edge-scroll toggles; Hotkeys keeps the phase 20
//! rebinding page (scrollable action list, capture, conflict display, reset defaults).
//! Save writes the settings file and reports errors; Back returns to the menu.
//!
//! All geometry and hit testing lives in `options_panel.rs` and is pure; drawing lives
//! in `options_draw.rs`; only [`draw_and_input`] and [`handle_capture_keys`] read
//! macroquad input.

use std::path::PathBuf;

use crate::hotkeys::{ACTIONS, KeyChord};
use crate::screens::common::{BACKGROUND, Rect, fill_rect, point_in_rect};
use crate::settings::{MAX_UI_SCALE_PERMILLE, MIN_UI_SCALE_PERMILLE, Settings};
use macroquad::prelude::{
    KeyCode, MouseButton, get_keys_pressed, is_key_down, is_mouse_button_down,
    is_mouse_button_pressed, mouse_position, mouse_wheel,
};

#[cfg(test)]
#[path = "options_action_tests.rs"]
mod action_tests;
#[path = "options_draw.rs"]
mod draw;
#[path = "options_panel.rs"]
mod panel;
#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;

use panel::max_scroll;
pub use panel::{OptionsRects, options_actions, options_rects, volume_at};

const WHEEL_STEP: f32 = 48.0;

/// The four Options pages in tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsPage {
    Video,
    Audio,
    Gameplay,
    Hotkeys,
}

/// The three volume channels shown on the Audio page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Master,
    Music,
    Sfx,
}

impl Volume {
    /// Index `0..=2` into the slider arrays.
    pub fn index(self) -> usize {
        match self {
            Volume::Master => 0,
            Volume::Music => 1,
            Volume::Sfx => 2,
        }
    }

    /// Inverse of [`Volume::index`]; out-of-range indices map to `Master`.
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Volume::Music,
            2 => Volume::Sfx,
            _ => Volume::Master,
        }
    }
}

/// A single click resolved by [`options_actions`] and applied by [`apply_option`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionAction {
    None,
    /// Switch to a page (from a tab click).
    ShowPage(OptionsPage),
    ToggleFullscreen,
    /// Decrease UI scale by 25 permille, not below 750.
    UiScaleDown,
    /// Increase UI scale by 25 permille, not above 1500.
    UiScaleUp,
    ToggleFps,
    /// Set a volume channel in 0..=1000 permille (slider click or drag).
    SetVolume(Volume, u32),
    ToggleColourBlind,
    ToggleEdgeScroll,
    /// Restore default hotkeys and persist the settings file.
    ResetHotkeys,
    /// Begin key capture for `ACTIONS[index]`.
    Capture(usize),
    /// Persist settings; [`apply_option`] returns [`OptionsAction::Save`].
    Save,
    /// Clear capture and leave the screen; returns [`OptionsAction::Back`].
    Back,
}

/// What the Options screen asks the frontend to do after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsAction {
    None,
    Save,
    Back,
}

/// State of the Options screen. Constructed once when the screen is opened.
pub struct OptionsState {
    /// Working copy of the settings; `settings.hotkeys` backs the Hotkeys page.
    pub settings: Settings,
    /// Page currently shown.
    pub page: OptionsPage,
    /// Action id waiting for a key press, if any.
    pub capture: Option<String>,
    /// Vertical scroll offset of the hotkey action list in pixels.
    pub scroll: f32,
    /// Last load/save/rebind error, shown above the bottom bar.
    pub error: Option<String>,
    /// Last successful save message, shown above the bottom bar.
    pub status: Option<String>,
    /// Audio slider currently being dragged, if any.
    pub dragging: Option<Volume>,
    /// Override for the settings file written on Save (tests); `None` uses
    /// [`Settings::save`] (`~/.config/hearthfall/settings.toml`).
    pub save_path: Option<PathBuf>,
}

impl Default for OptionsState {
    fn default() -> Self {
        let (settings, error) = Settings::load();
        OptionsState {
            settings,
            page: OptionsPage::Video,
            capture: None,
            scroll: 0.0,
            error,
            status: None,
            dragging: None,
            save_path: None,
        }
    }
}

impl OptionsState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes `settings` to `save_path` (or the default config file) and records the
    /// outcome in `status`/`error`.
    pub fn persist(&mut self) {
        let result = match &self.save_path {
            Some(path) => self.settings.save_to(path),
            None => self.settings.save(),
        };
        match result {
            Ok(()) => {
                self.error = None;
                self.status = Some("Settings saved".to_owned());
            }
            Err(error) => {
                self.error = Some(error);
                self.status = None;
            }
        }
    }
}

/// Applies one clicked action to `state` and returns the frontend-facing result.
/// Pure apart from `persist` (Save, ResetHotkeys, and successful hotkey rebinds).
pub fn apply_option(state: &mut OptionsState, action: OptionAction) -> OptionsAction {
    match action {
        OptionAction::None => OptionsAction::None,
        OptionAction::ShowPage(page) => {
            state.page = page;
            state.capture = None;
            state.dragging = None;
            OptionsAction::None
        }
        OptionAction::ToggleFullscreen => {
            state.settings.fullscreen = !state.settings.fullscreen;
            OptionsAction::None
        }
        OptionAction::UiScaleDown => {
            state.settings.ui_scale_permille = state
                .settings
                .ui_scale_permille
                .saturating_sub(25)
                .max(MIN_UI_SCALE_PERMILLE);
            OptionsAction::None
        }
        OptionAction::UiScaleUp => {
            state.settings.ui_scale_permille = state
                .settings
                .ui_scale_permille
                .saturating_add(25)
                .min(MAX_UI_SCALE_PERMILLE);
            OptionsAction::None
        }
        OptionAction::ToggleFps => {
            state.settings.show_fps = !state.settings.show_fps;
            OptionsAction::None
        }
        OptionAction::SetVolume(volume, permille) => {
            let value = permille.min(1000);
            match volume {
                Volume::Master => state.settings.master_volume_permille = value,
                Volume::Music => state.settings.music_volume_permille = value,
                Volume::Sfx => state.settings.sfx_volume_permille = value,
            }
            OptionsAction::None
        }
        OptionAction::ToggleColourBlind => {
            state.settings.colour_blind_palette = !state.settings.colour_blind_palette;
            OptionsAction::None
        }
        OptionAction::ToggleEdgeScroll => {
            state.settings.edge_scroll = !state.settings.edge_scroll;
            OptionsAction::None
        }
        OptionAction::ResetHotkeys => {
            state.settings.hotkeys.reset_defaults();
            state.capture = None;
            state.error = None;
            state.persist();
            OptionsAction::None
        }
        OptionAction::Capture(index) => {
            if state.capture.is_none()
                && let Some((id, _)) = ACTIONS.get(index)
            {
                state.capture = Some((*id).to_owned());
                state.error = None;
            }
            OptionsAction::None
        }
        OptionAction::Save => {
            state.persist();
            OptionsAction::Save
        }
        OptionAction::Back => {
            state.capture = None;
            state.dragging = None;
            OptionsAction::Back
        }
    }
}

/// Handles a pending key capture. Escape cancels without binding; modifier-only presses
/// are ignored; the first bindable key rebinds the action through [`Hotkeys::set`] and
/// persists the settings file. Conflicts leave the binding unchanged and show the error.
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
    match state.settings.hotkeys.set(&action, chord) {
        Ok(()) => state.persist(),
        Err(message) => {
            state.error = Some(message);
            state.status = None;
        }
    }
}

/// Draws the Options screen and processes its input for one frame. Left clicks go
/// through the pure [`options_actions`] resolver; dragging on an Audio slider keeps
/// updating that volume until the mouse button is released.
pub fn draw_and_input(state: &mut OptionsState, vp: (f32, f32)) -> OptionsAction {
    let mouse = mouse_position();
    if state.capture.is_some() {
        handle_capture_keys(state);
    }
    let mut rects = options_rects(vp, &state.settings, state.page, state.scroll);
    let limit = max_scroll(rects.list, ACTIONS.len(), rects.scale);
    let wheel = mouse_wheel().1;
    if state.page == OptionsPage::Hotkeys && wheel != 0.0 && point_in_rect(rects.list, mouse) {
        state.scroll = (state.scroll - wheel * WHEEL_STEP * rects.scale).clamp(0.0, limit);
        rects = options_rects(vp, &state.settings, state.page, state.scroll);
    } else if state.page == OptionsPage::Hotkeys {
        state.scroll = state.scroll.clamp(0.0, limit);
    }

    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    draw::draw_screen(state, &rects, mouse);

    let left_down = is_mouse_button_down(MouseButton::Left);
    let left_pressed = is_mouse_button_pressed(MouseButton::Left);
    if !left_down {
        state.dragging = None;
    }
    if left_pressed {
        let Some(action) = options_actions(&rects, mouse) else {
            return OptionsAction::None;
        };
        if let OptionAction::SetVolume(volume, _) = action {
            state.dragging = Some(volume);
        }
        apply_option(state, action)
    } else if left_down {
        if let Some(volume) = state.dragging {
            let track: Rect = rects.sliders[volume.index()].1;
            let value = panel::volume_at(track, mouse.0);
            apply_option(state, OptionAction::SetVolume(volume, value));
        }
        OptionsAction::None
    } else {
        OptionsAction::None
    }
}
