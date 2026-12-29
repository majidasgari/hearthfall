//! Skirmish setup screen: every row cycles through a fixed set of values on click,
//! and the Start / Back buttons return to the caller. Layout, hit testing and the
//! cycle functions are pure so they can be covered by headless tests.

use hf_net::protocol::LobbySettings;
use macroquad::prelude::{Color, MouseButton, draw_text, is_mouse_button_pressed, mouse_position};

use super::common::{
    ACCENT, ACCENT_DIM, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, MUTED, PANEL, PANEL_HOVER,
    Rect, TEXT, draw_button, draw_text_centered, fill_rect, hovered, point_in_rect, stroke_rect,
};

/// Number of settings rows on the screen.
pub const ROW_COUNT: usize = 9;

const TITLE_FONT: u16 = 30;
const ROW_FONT: u16 = 22;
const SMALL_ROW_FONT: u16 = 18;
const HINT_FONT: u16 = 18;

const VALUE_BG: Color = Color::new(0.05, 0.06, 0.09, 1.0);
const VALUE_HOVER: Color = Color::new(0.12, 0.10, 0.06, 1.0);

/// One clickable settings row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupRow {
    Map,
    MapSize,
    StartEra,
    EndEra,
    Mode,
    Population,
    Speed,
    Opponents,
    Difficulty,
}

/// Every setup row in display order (top to bottom).
pub const ROWS: [SetupRow; ROW_COUNT] = [
    SetupRow::Map,
    SetupRow::MapSize,
    SetupRow::StartEra,
    SetupRow::EndEra,
    SetupRow::Mode,
    SetupRow::Population,
    SetupRow::Speed,
    SetupRow::Opponents,
    SetupRow::Difficulty,
];

/// Skirmish setup state: the lobby settings plus the two fields the protocol lacks.
#[derive(Clone, Debug)]
pub struct SetupState {
    /// Settings used once Start is pressed.
    pub settings: LobbySettings,
    /// Number of AI opponents, 1..=7.
    pub opponents: u8,
    /// AI difficulty placeholder, 0..=2 (Easy, Normal, Hard).
    pub ai_difficulty: u8,
}

impl Default for SetupState {
    fn default() -> Self {
        Self {
            settings: LobbySettings::default(),
            opponents: 1,
            ai_difficulty: 0,
        }
    }
}

/// Result of one frame of the setup screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupAction {
    None,
    Start,
    Back,
}

/// Screen rectangles of the setup controls.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupLayout {
    /// One rectangle per row, in [`ROWS`] order.
    pub rows: Vec<Rect>,
    /// "Back" button.
    pub back: Rect,
    /// "Start" button.
    pub start: Rect,
}

/// What a click on the setup screen means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupHit {
    None,
    Row(SetupRow),
    Start,
    Back,
}

/// Lays the setup screen out for viewport `vp`.
pub fn setup_layout(vp: (f32, f32)) -> SetupLayout {
    let margin = 48.0;
    let width = (vp.0 - 2.0 * margin).clamp(420.0, 760.0);
    let left = (vp.0 - width) / 2.0;
    let buttons_y = vp.1 - 88.0;
    let top = 96.0;
    let bottom = buttons_y - 24.0;
    let available = (bottom - top).max(0.0);
    let stride = (available / ROW_COUNT as f32).clamp(28.0, 52.0);
    let row_height = (stride - 8.0).max(20.0);
    let rows = (0..ROW_COUNT)
        .map(|row| (left, top + row as f32 * stride, width, row_height))
        .collect();
    SetupLayout {
        rows,
        back: (left, buttons_y, 140.0, 48.0),
        start: (left + width - 180.0, buttons_y, 180.0, 48.0),
    }
}

/// Maps a click point to the setup control under it.
pub fn hit_test(layout: &SetupLayout, point: (f32, f32)) -> SetupHit {
    for (index, rect) in layout.rows.iter().enumerate() {
        if point_in_rect(*rect, point) {
            return match ROWS.get(index) {
                Some(row) => SetupHit::Row(*row),
                None => SetupHit::None,
            };
        }
    }
    if point_in_rect(layout.start, point) {
        return SetupHit::Start;
    }
    if point_in_rect(layout.back, point) {
        return SetupHit::Back;
    }
    SetupHit::None
}

/// Label shown on the left of a row.
pub fn row_label(row: SetupRow) -> &'static str {
    match row {
        SetupRow::Map => "Map",
        SetupRow::MapSize => "Map size",
        SetupRow::StartEra => "Start era",
        SetupRow::EndEra => "End era",
        SetupRow::Mode => "Mode",
        SetupRow::Population => "Population",
        SetupRow::Speed => "Game speed",
        SetupRow::Opponents => "Opponents",
        SetupRow::Difficulty => "AI difficulty",
    }
}

/// Current value shown on the right of a row.
pub fn row_value(state: &SetupState, row: SetupRow) -> String {
    match row {
        SetupRow::Map => state.settings.map.clone(),
        SetupRow::MapSize => format!("{} x {}", state.settings.map_size, state.settings.map_size),
        SetupRow::StartEra => format!("Era {}", state.settings.start_era),
        SetupRow::EndEra => format!("Era {}", state.settings.end_era),
        SetupRow::Mode => state.settings.mode.clone(),
        SetupRow::Population => state.settings.population.to_string(),
        SetupRow::Speed => format!("{}%", state.settings.speed_permille / 10),
        SetupRow::Opponents => state.opponents.to_string(),
        SetupRow::Difficulty => difficulty_label(state.ai_difficulty).to_owned(),
    }
}

/// Name of an AI difficulty placeholder (0 = Easy, 1 = Normal, 2 = Hard).
pub fn difficulty_label(difficulty: u8) -> &'static str {
    match difficulty {
        0 => "Easy",
        1 => "Normal",
        _ => "Hard",
    }
}

/// Next map name in the placeholder cycle.
pub fn next_map(map: &str) -> &'static str {
    if map == "default" {
        "open_grass"
    } else {
        "default"
    }
}

/// Next map edge length in tiles (48, 64, 96).
pub fn next_map_size(size: u16) -> u16 {
    match size {
        48 => 64,
        64 => 96,
        _ => 48,
    }
}

/// Next starting era (1, 2, 3).
pub fn next_start_era(era: u8) -> u8 {
    if (1..=2).contains(&era) { era + 1 } else { 1 }
}

/// Next ending era in `start_era..=4`.
pub fn next_end_era(start_era: u8, end_era: u8) -> u8 {
    let start = start_era.clamp(1, 4);
    if (1..=4).contains(&end_era) && end_era >= start && end_era < 4 {
        end_era + 1
    } else {
        start
    }
}

/// Next mode name in the placeholder cycle.
pub fn next_mode(mode: &str) -> &'static str {
    if mode == "standard" {
        "deathmatch"
    } else {
        "standard"
    }
}

/// Next population cap (50, 100, 200, 300).
pub fn next_population(population: u16) -> u16 {
    match population {
        50 => 100,
        100 => 200,
        200 => 300,
        _ => 50,
    }
}

/// Next game speed in permille (500, 750, 1000, 1500).
pub fn next_speed(speed_permille: u32) -> u32 {
    match speed_permille {
        500 => 750,
        750 => 1000,
        1000 => 1500,
        _ => 500,
    }
}

/// Next opponent count (1..=7, wrapping).
pub fn next_opponents(opponents: u8) -> u8 {
    if (1..=6).contains(&opponents) {
        opponents + 1
    } else {
        1
    }
}

/// Next AI difficulty placeholder (0..=2, wrapping).
pub fn next_difficulty(difficulty: u8) -> u8 {
    if difficulty < 2 { difficulty + 1 } else { 0 }
}

/// Advances the field of `row` to its next value.
pub fn apply_row(state: &mut SetupState, row: SetupRow) {
    match row {
        SetupRow::Map => state.settings.map = next_map(&state.settings.map).to_owned(),
        SetupRow::MapSize => state.settings.map_size = next_map_size(state.settings.map_size),
        SetupRow::StartEra => {
            state.settings.start_era = next_start_era(state.settings.start_era);
            state.settings.end_era = state.settings.end_era.max(state.settings.start_era);
        }
        SetupRow::EndEra => {
            state.settings.end_era = next_end_era(state.settings.start_era, state.settings.end_era);
        }
        SetupRow::Mode => state.settings.mode = next_mode(&state.settings.mode).to_owned(),
        SetupRow::Population => {
            state.settings.population = next_population(state.settings.population);
        }
        SetupRow::Speed => {
            state.settings.speed_permille = next_speed(state.settings.speed_permille);
        }
        SetupRow::Opponents => state.opponents = next_opponents(state.opponents),
        SetupRow::Difficulty => state.ai_difficulty = next_difficulty(state.ai_difficulty),
    }
}

/// Draws the setup screen and handles input, returning the action for the frontend.
pub fn draw_and_input(state: &mut SetupState, vp: (f32, f32)) -> SetupAction {
    let layout = setup_layout(vp);
    let mouse = mouse_position();
    let mut action = SetupAction::None;

    if is_mouse_button_pressed(MouseButton::Left) {
        action = match hit_test(&layout, mouse) {
            SetupHit::Row(row) => {
                apply_row(state, row);
                SetupAction::None
            }
            SetupHit::Start => SetupAction::Start,
            SetupHit::Back => SetupAction::Back,
            SetupHit::None => SetupAction::None,
        };
    }

    draw_screen(state, vp, &layout, mouse);
    action
}

fn draw_screen(state: &SetupState, vp: (f32, f32), layout: &SetupLayout, mouse: (f32, f32)) {
    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);

    let row_height = layout.rows.first().map_or(36.0, |row| row.3);
    let font = if row_height >= 38.0 {
        ROW_FONT
    } else {
        SMALL_ROW_FONT
    };
    let title_center = layout.rows.first().map_or(52.0, |row| row.1 - 44.0);
    draw_text_centered(
        "SKIRMISH SETUP",
        vp.0 / 2.0,
        title_center,
        TITLE_FONT,
        ACCENT,
    );

    for (index, rect) in layout.rows.iter().enumerate() {
        let Some(row) = ROWS.get(index) else {
            continue;
        };
        let value = row_value(state, *row);
        draw_row(*rect, *row, &value, font, hovered(*rect, mouse));
    }

    let hint_fits = layout
        .rows
        .last()
        .is_some_and(|row| row.1 + row.3 + 44.0 < layout.start.1);
    if hint_fits {
        draw_text_centered(
            "Click a row to cycle its value.",
            vp.0 / 2.0,
            layout.start.1 - 26.0,
            HINT_FONT,
            MUTED,
        );
    }

    draw_button(layout.back, "Back", mouse, ButtonKind::Normal);
    draw_button(layout.start, "Start", mouse, ButtonKind::Primary);
}

fn draw_row(rect: Rect, row: SetupRow, value: &str, font: u16, hover: bool) {
    fill_rect(rect, if hover { PANEL_HOVER } else { PANEL });
    stroke_rect(rect, 1.5, if hover { BORDER_HOVER } else { BORDER });
    let text_y = rect.1 + (rect.3 - f32::from(font)) / 2.0;
    draw_text(row_label(row), rect.0 + 16.0, text_y, f32::from(font), TEXT);

    let value_width = (rect.2 * 0.36).clamp(120.0, 300.0);
    let value_rect = (
        rect.0 + rect.2 - value_width - 8.0,
        rect.1 + 4.0,
        value_width,
        rect.3 - 8.0,
    );
    fill_rect(value_rect, if hover { VALUE_HOVER } else { VALUE_BG });
    stroke_rect(value_rect, 1.5, if hover { ACCENT } else { ACCENT_DIM });
    draw_text_centered(
        value,
        value_rect.0 + value_rect.2 / 2.0,
        value_rect.1 + value_rect.3 / 2.0,
        font,
        TEXT,
    );
}
