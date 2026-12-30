//! Skirmish setup screen: rows cycle real map, mode, size and AI values on click,
//! and Start / Back return to the caller. Pure layout, hit testing and cycle
//! functions keep the screen headless-testable.

use hf_ai::AiDifficulty;
use hf_net::protocol::LobbySettings;
use macroquad::prelude::{Color, MouseButton, draw_text, is_mouse_button_pressed, mouse_position};

use super::common::{
    ACCENT, ACCENT_DIM, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, MUTED, PANEL, PANEL_HOVER,
    Rect, TEXT, draw_button, draw_text_centered, fill_rect, hovered, point_in_rect, stroke_rect,
};

/// Number of settings rows on the screen.
pub const ROW_COUNT: usize = 10;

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
    Faction,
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
    SetupRow::Faction,
];
/// One faction choice shown in the setup selector, derived from game data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactionChoice {
    pub key: String,
    pub name: String,
}
/// Skirmish setup state: the lobby settings plus the extra fields the protocol lacks.
#[derive(Clone, Debug)]
pub struct SetupState {
    /// Settings used once Start is pressed.
    pub settings: LobbySettings,
    /// Number of AI opponents, 0..=7.
    pub opponents: u8,
    /// An [`AiDifficulty::key`] accepted by [`AiDifficulty::from_key`].
    pub ai_difficulty: String,
    /// Factions in data order.
    pub factions: Vec<FactionChoice>,
    /// Selected faction key from [`Self::factions`].
    pub faction: String,
}

impl SetupState {
    /// Builds setup state using the factions listed in `data`.
    pub fn from_data(data: &hf_data::GameData) -> Self {
        let mut state = Self::empty();
        for f in data.factions() {
            state.factions.push(FactionChoice {
                key: f.key.clone(),
                name: f.name.clone(),
            });
        }
        let faction = state.factions.first().map(|f| f.key.clone());
        state.faction = faction.unwrap_or_default();
        state
    }

    fn empty() -> Self {
        let settings = LobbySettings {
            map: "open_plains".to_owned(),
            map_size: 144,
            mode: "skirmish".to_owned(),
            ..LobbySettings::default()
        };
        Self {
            settings,
            opponents: 1,
            ai_difficulty: "easy".to_owned(),
            factions: Vec::new(),
            faction: String::new(),
        }
    }
}

impl Default for SetupState {
    fn default() -> Self {
        hf_data::load_default().map_or_else(|_| Self::empty(), |data| Self::from_data(&data))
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

pub fn hit_test(layout: &SetupLayout, point: (f32, f32)) -> SetupHit {
    for (index, rect) in layout.rows.iter().enumerate() {
        if point_in_rect(*rect, point) {
            return ROWS
                .get(index)
                .copied()
                .map_or(SetupHit::None, SetupHit::Row);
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
        SetupRow::Faction => "Faction",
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
        SetupRow::Difficulty => difficulty_label(&state.ai_difficulty).to_owned(),
        SetupRow::Faction => faction_name(state).to_owned(),
    }
}

pub fn faction_name(state: &SetupState) -> &str {
    let first = state.factions.first();
    let index = state.factions.iter().position(|c| c.key == state.faction);
    let choice = index.and_then(|i| state.factions.get(i)).or(first);
    choice.map_or("", |c| c.name.as_str())
}

pub fn next_faction(state: &SetupState) -> String {
    let len = state.factions.len();
    let current = state.factions.iter().position(|c| c.key == state.faction);
    let next = current.map_or(0, |index| (index + 1) % len.max(1));
    match state.factions.get(next) {
        Some(choice) => choice.key.clone(),
        None => String::new(),
    }
}

/// Selected AI difficulty key, ready for [`AiDifficulty::from_key`].
pub fn difficulty_key(state: &SetupState) -> &str {
    &state.ai_difficulty
}
/// Display label for an [`AiDifficulty`] key; unknown keys read as `"Easy"`.
pub fn difficulty_label(difficulty: &str) -> &'static str {
    match AiDifficulty::from_key(difficulty) {
        Some(AiDifficulty::Novice) => "Novice",
        Some(AiDifficulty::Easy) | None => "Easy",
        Some(AiDifficulty::Standard) => "Standard",
        Some(AiDifficulty::Hard) => "Hard",
        Some(AiDifficulty::Brutal) => "Brutal",
    }
}
/// Next map name in [`hf_mapgen::MAP_NAMES`]; unknown names start at the first.
pub fn next_map(map: &str) -> &'static str {
    let names = hf_mapgen::MAP_NAMES;
    names[names
        .iter()
        .position(|n| *n == map)
        .map_or(0, |i| (i + 1) % names.len())]
}
/// Next map edge length in [`hf_mapgen::SIZES`]; unknown sizes start at 144.
pub fn next_map_size(size: u16) -> u16 {
    let sizes = hf_mapgen::SIZES;
    sizes[sizes
        .iter()
        .position(|s| *s == size)
        .map_or(1, |i| (i + 1) % sizes.len())]
}
pub fn next_start_era(era: u8) -> u8 {
    if (1..=2).contains(&era) { era + 1 } else { 1 }
}
pub fn next_end_era(start_era: u8, end_era: u8) -> u8 {
    let start = start_era.clamp(1, 4);
    if (1..=4).contains(&end_era) && end_era >= start && end_era < 4 {
        end_era + 1
    } else {
        start
    }
}
/// Next real game mode key; unknown modes start at `"skirmish"`.
pub fn next_mode(mode: &str) -> &'static str {
    const MODES: [&str; 5] = ["skirmish", "abundance", "head_start", "nomad", "crown"];
    MODES[MODES
        .iter()
        .position(|m| *m == mode)
        .map_or(0, |i| (i + 1) % MODES.len())]
}
pub fn next_population(population: u16) -> u16 {
    match population {
        50 => 100,
        100 => 200,
        200 => 300,
        _ => 50,
    }
}
pub fn next_speed(speed_permille: u32) -> u32 {
    match speed_permille {
        500 => 750,
        750 => 1000,
        1000 => 1500,
        _ => 500,
    }
}

pub fn next_opponents(opponents: u8) -> u8 {
    if opponents < 7 { opponents + 1 } else { 0 }
}
pub fn next_difficulty(key: &str) -> &'static str {
    let all = AiDifficulty::ALL;
    let current = AiDifficulty::from_key(key).unwrap_or(AiDifficulty::Easy);
    let index = all.iter().position(|d| *d == current).unwrap_or(1);
    all[(index + 1) % all.len()].key()
}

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
        SetupRow::Difficulty => {
            state.ai_difficulty = next_difficulty(&state.ai_difficulty).to_owned()
        }
        SetupRow::Faction => state.faction = next_faction(state),
    }
}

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

    let h = layout.rows.first().map_or(36.0, |row| row.3);
    let font = if h >= 38.0 { ROW_FONT } else { SMALL_ROW_FONT };
    let title_center = layout.rows.first().map_or(52.0, |row| row.1 - 44.0);
    draw_text_centered(
        "SKIRMISH SETUP",
        vp.0 / 2.0,
        title_center,
        TITLE_FONT,
        ACCENT,
    );

    for (row, rect) in ROWS.iter().zip(&layout.rows) {
        let value = row_value(state, *row);
        draw_row(*rect, *row, &value, font, hovered(*rect, mouse));
    }

    let last = layout.rows.last();
    if last.is_some_and(|row| row.1 + row.3 + 44.0 < layout.start.1) {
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
    let x = rect.0 + rect.2 - value_width - 8.0;
    let value_rect = (x, rect.1 + 4.0, value_width, rect.3 - 8.0);
    fill_rect(value_rect, if hover { VALUE_HOVER } else { VALUE_BG });
    stroke_rect(value_rect, 1.5, if hover { ACCENT } else { ACCENT_DIM });
    let cx = value_rect.0 + value_rect.2 / 2.0;
    let cy = value_rect.1 + value_rect.3 / 2.0;
    draw_text_centered(value, cx, cy, font, TEXT);
}
