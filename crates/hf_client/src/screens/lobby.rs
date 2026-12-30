//! Multiplayer lobby screen: slot table, settings summary, chat log and input line,
//! and the Ready / Start / Leave buttons. Layout, hit testing, the chat window and
//! the text helpers are pure so they stay testable without a window.

use hf_net::protocol::{LobbySettings, LobbySlot, LobbyState};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, get_char_pressed, is_key_pressed, is_mouse_button_pressed,
    mouse_position,
};

use crate::hotkeys::Hotkeys;

use super::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, LABEL_FONT, MUTED, PANEL, PANEL_HOVER,
    READY, Rect, TEXT, append_printable, clip_ellipsis, draw_button, draw_field, draw_heading,
    draw_label, draw_panel, draw_text_centered, fill_rect, hovered, point_in_rect, pop_char,
    settings_lines, slot_label, stroke_rect,
};

/// Number of seat rows drawn (one per protocol slot).
pub const SLOT_COUNT: usize = 8;
/// Number of chat log lines visible at once.
pub const CHAT_VISIBLE_LINES: usize = 8;
/// Longest chat message accepted from the input line (characters).
pub const CHAT_MAX_CHARS: usize = 200;

const CHAT_LINE_HEIGHT: f32 = 20.0;

const OWN_BG: Color = Color::new(0.13, 0.12, 0.08, 0.98);
const EMPTY_BG: Color = Color::new(0.06, 0.07, 0.10, 0.95);

/// Player colour palette indexed by `LobbySlot::colour`, wrapping after eight.
const SLOT_PALETTE: [Color; 8] = [
    Color::new(0.35, 0.62, 0.95, 1.0),
    Color::new(0.92, 0.38, 0.34, 1.0),
    Color::new(0.42, 0.80, 0.45, 1.0),
    Color::new(0.93, 0.80, 0.32, 1.0),
    Color::new(0.72, 0.48, 0.93, 1.0),
    Color::new(0.95, 0.60, 0.28, 1.0),
    Color::new(0.35, 0.82, 0.86, 1.0),
    Color::new(0.93, 0.52, 0.75, 1.0),
];

/// One action the lobby returns to the frontend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyAction {
    None,
    Ready(bool),
    SetSlot(u8),
    Start,
    Leave,
    Chat(String),
}

/// Everything the lobby screen reads and the chat input it edits.
pub struct LobbyView<'a> {
    /// Current lobby snapshot from the relay.
    pub state: &'a LobbyState,
    /// Seat of the local player.
    pub me: u8,
    /// Full chat log; the screen shows the last [`CHAT_VISIBLE_LINES`] entries.
    pub chat: &'a [String],
    /// Chat input line contents, edited in place while focused.
    pub input: &'a mut String,
    /// Whether the chat input owns the keyboard.
    pub focused: bool,
    /// Active key bindings; chat submission reads the `chat` action.
    pub hotkeys: &'a Hotkeys,
}

/// Screen rectangles of the lobby controls.
#[derive(Clone, Debug, PartialEq)]
pub struct LobbyLayout {
    /// One rectangle per seat row, in slot order.
    pub slot_rows: Vec<Rect>,
    /// Settings summary panel.
    pub settings: Rect,
    /// Chat log area.
    pub chat: Rect,
    /// Chat input line.
    pub input: Rect,
    /// "Ready" / "Unready" toggle.
    pub ready: Rect,
    /// "Start" button (only hit when the local player is the host).
    pub start: Rect,
    /// "Leave" button.
    pub leave: Rect,
}

/// What a click on the lobby means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyHit {
    None,
    Ready,
    Start,
    Leave,
    Slot(usize),
}

/// Lays the lobby out for viewport `vp`. Slot rows shrink when the viewport is short.
pub fn lobby_layout(vp: (f32, f32)) -> LobbyLayout {
    let margin = 40.0;
    let width = (vp.0 - 2.0 * margin).clamp(560.0, 1200.0);
    let left = (vp.0 - width) / 2.0;

    let buttons_y = vp.1 - 82.0;
    let input_y = buttons_y - 42.0;
    let chat_height = CHAT_VISIBLE_LINES as f32 * CHAT_LINE_HEIGHT;
    let chat_top = input_y - 8.0 - chat_height;

    let top = 84.0;
    let rows_bottom = chat_top - 16.0;
    let stride = ((rows_bottom - top) / SLOT_COUNT as f32).clamp(22.0, 38.0);
    let row_height = (stride - 4.0).clamp(18.0, 34.0);
    let slot_width = width * 0.56;
    let slot_rows = (0..SLOT_COUNT)
        .map(|row| (left, top + row as f32 * stride, slot_width, row_height))
        .collect();

    LobbyLayout {
        slot_rows,
        settings: (
            left + slot_width + 24.0,
            top,
            width - slot_width - 24.0,
            (SLOT_COUNT as f32 * stride - 4.0).max(0.0),
        ),
        chat: (left, chat_top, width, chat_height),
        input: (left, input_y, width, 32.0),
        ready: (left, buttons_y, 170.0, 42.0),
        start: (left + 186.0, buttons_y, 170.0, 42.0),
        leave: (left + width - 170.0, buttons_y, 170.0, 42.0),
    }
}

/// Maps a click point to the lobby control under it. `Start` is only reachable when
/// `is_host`; the input line is handled by the parent (Enter / Escape), so clicks on
/// it report [`LobbyHit::None`].
pub fn hit_test(layout: &LobbyLayout, point: (f32, f32), is_host: bool) -> LobbyHit {
    for (index, row) in layout.slot_rows.iter().enumerate() {
        if point_in_rect(*row, point) {
            return LobbyHit::Slot(index);
        }
    }
    if point_in_rect(layout.ready, point) {
        return LobbyHit::Ready;
    }
    if is_host && point_in_rect(layout.start, point) {
        return LobbyHit::Start;
    }
    if point_in_rect(layout.leave, point) {
        return LobbyHit::Leave;
    }
    LobbyHit::None
}

/// Last [`CHAT_VISIBLE_LINES`] entries of the chat log (an empty slice for an empty log).
pub fn recent_chat(chat: &[String]) -> &[String] {
    let start = chat.len().saturating_sub(CHAT_VISIBLE_LINES);
    &chat[start..]
}

/// Appends a typed character to the chat input unless it is a control character or the
/// input already holds [`CHAT_MAX_CHARS`] characters.
pub fn append_chat_char(input: &mut String, c: char) -> bool {
    append_printable(input, c, CHAT_MAX_CHARS)
}

/// Trims the chat input; when the trimmed text is non-empty the input is cleared and
/// the message is returned. Whitespace-only input leaves the input untouched.
pub fn take_chat_input(input: &mut String) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let message = text.to_owned();
    input.clear();
    Some(message)
}

/// Draws the lobby and handles input, returning the action for the frontend.
pub fn draw_and_input(view: LobbyView<'_>, vp: (f32, f32)) -> LobbyAction {
    let LobbyView {
        state,
        me,
        chat,
        input,
        focused,
        hotkeys,
    } = view;
    let is_host = me == state.host;
    let me_slot = state.slots.get(usize::from(me));
    let layout = lobby_layout(vp);
    let mouse = mouse_position();
    let mut action = LobbyAction::None;

    if is_mouse_button_pressed(MouseButton::Left) {
        action = match hit_test(&layout, mouse, is_host) {
            LobbyHit::Slot(index) => LobbyAction::SetSlot(index as u8),
            LobbyHit::Ready => match me_slot {
                Some(slot) => LobbyAction::Ready(!slot.ready),
                None => LobbyAction::None,
            },
            LobbyHit::Start => LobbyAction::Start,
            LobbyHit::Leave => LobbyAction::Leave,
            LobbyHit::None => LobbyAction::None,
        };
    }

    // Keyboard input is only read while the parent says the input line is focused.
    // Unfocused keys stay unread so the game's own hotkeys keep working.
    if matches!(action, LobbyAction::None) && focused {
        while let Some(c) = get_char_pressed() {
            append_chat_char(input, c);
        }
        if is_key_pressed(KeyCode::Backspace) {
            pop_char(input);
        }
        if hotkeys.pressed("chat")
            && let Some(text) = take_chat_input(input)
        {
            action = LobbyAction::Chat(text);
        }
    }

    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    draw_columns(&layout, state, me, mouse);
    draw_settings_panel(&layout, &state.settings);
    draw_chat_area(&layout, chat, input, focused);
    draw_buttons(&layout, mouse, is_host, me_slot);
    action
}

fn draw_columns(layout: &LobbyLayout, state: &LobbyState, me: u8, mouse: (f32, f32)) {
    draw_heading("MULTIPLAYER LOBBY", layout.chat.0, 20.0);

    let Some(first) = layout.slot_rows.first().copied() else {
        return;
    };
    let header_y = first.1 - 26.0;
    draw_label("Slot  Player", first.0 + 10.0, header_y, MUTED);
    draw_label("Ready", column_x(first, 0.58), header_y, MUTED);
    draw_label("Team", column_x(first, 0.71), header_y, MUTED);
    draw_label("Colour", column_x(first, 0.82), header_y, MUTED);
    draw_label("Ping", column_x(first, 0.90), header_y, MUTED);

    for (index, row) in layout.slot_rows.iter().enumerate() {
        let slot = state.slots.get(index);
        draw_slot(
            *row,
            index,
            slot,
            index as u8 == state.host,
            index == usize::from(me),
            hovered(*row, mouse),
        );
    }
}

fn draw_slot(
    rect: Rect,
    index: usize,
    slot: Option<&LobbySlot>,
    is_host: bool,
    own: bool,
    hover: bool,
) {
    let occupied = slot.is_some_and(|slot| slot.occupied);
    let background = match (hover, own, occupied) {
        (true, _, _) => PANEL_HOVER,
        (false, true, _) => OWN_BG,
        (false, false, true) => PANEL,
        (false, false, false) => EMPTY_BG,
    };
    fill_rect(rect, background);
    let border = if own {
        ACCENT
    } else if hover {
        BORDER_HOVER
    } else {
        BORDER
    };
    stroke_rect(rect, if own { 2.0 } else { 1.0 }, border);

    let text_y = rect.1 + (rect.3 - f32::from(LABEL_FONT)) / 2.0;
    draw_label(&format!("{}", index + 1), rect.0 + 10.0, text_y, MUTED);
    if is_host {
        draw_label("*", rect.0 + 28.0, text_y, ACCENT);
    }

    let name_x = rect.0 + 44.0;
    let name_width = column_x(rect, 0.58) - name_x - 8.0;
    if name_width > 20.0 {
        let name = clip_ellipsis(&slot_label(slot), name_width, LABEL_FONT);
        let colour = if occupied { TEXT } else { MUTED };
        draw_label(&name, name_x, text_y, colour);
    }

    let (ready_text, ready_colour) = match slot {
        Some(slot) if slot.occupied && slot.ready => ("READY", READY),
        Some(slot) if slot.occupied => ("not ready", MUTED),
        _ => ("-", MUTED),
    };
    draw_label(ready_text, column_x(rect, 0.58), text_y, ready_colour);

    let team = slot
        .filter(|slot| slot.occupied)
        .map_or_else(|| "-".to_owned(), |slot| slot.team.to_string());
    draw_label(&team, column_x(rect, 0.71), text_y, TEXT);

    if let Some(slot) = slot.filter(|slot| slot.occupied) {
        let size = (rect.3 - 8.0).clamp(8.0, 18.0);
        let swatch = (
            column_x(rect, 0.82),
            rect.1 + (rect.3 - size) / 2.0,
            size,
            size,
        );
        fill_rect(swatch, slot_colour(slot.colour));
        stroke_rect(swatch, 1.0, BORDER);
    }

    let ping = slot
        .filter(|slot| slot.occupied && slot.ping_ms > 0)
        .map_or_else(|| "-".to_owned(), |slot| format!("{} ms", slot.ping_ms));
    draw_label(&ping, column_x(rect, 0.90), text_y, MUTED);
}

fn draw_settings_panel(layout: &LobbyLayout, settings: &LobbySettings) {
    let panel = layout.settings;
    draw_panel(panel);
    draw_label("Settings", panel.0 + 12.0, panel.1 + 6.0, ACCENT);

    let lines = settings_lines(settings);
    let count = lines.len().max(1) as f32;
    let line_height = ((panel.3 - 36.0) / count).clamp(18.0, 24.0);
    for (index, line) in lines.iter().enumerate() {
        let y = panel.1 + 36.0 + index as f32 * line_height;
        if y + line_height > panel.1 + panel.3 + 1.0 {
            break;
        }
        let clipped = clip_ellipsis(line, panel.2 - 24.0, LABEL_FONT);
        draw_label(&clipped, panel.0 + 12.0, y, TEXT);
    }
}

fn draw_chat_area(layout: &LobbyLayout, chat: &[String], input: &str, focused: bool) {
    let area = layout.chat;
    draw_panel(area);

    let recent = recent_chat(chat);
    let offset = (CHAT_VISIBLE_LINES - recent.len()) as f32 * CHAT_LINE_HEIGHT;
    for (index, line) in recent.iter().enumerate() {
        let y = area.1 + offset + index as f32 * CHAT_LINE_HEIGHT + 2.0;
        let clipped = clip_ellipsis(line, area.2 - 20.0, LABEL_FONT);
        draw_label(&clipped, area.0 + 10.0, y, TEXT);
    }
    if recent.is_empty() {
        draw_label("No messages yet.", area.0 + 10.0, area.1 + 4.0, MUTED);
    }
    draw_field(layout.input, None, input, "Press Enter to chat", focused);
}

fn draw_buttons(layout: &LobbyLayout, mouse: (f32, f32), is_host: bool, me: Option<&LobbySlot>) {
    let (ready_label, ready_kind) = match me {
        Some(slot) if slot.ready => ("Unready", ButtonKind::Normal),
        Some(_) => ("Ready", ButtonKind::Normal),
        None => ("Ready", ButtonKind::Disabled),
    };
    draw_button(layout.ready, ready_label, mouse, ready_kind);

    if is_host {
        draw_button(layout.start, "Start", mouse, ButtonKind::Primary);
    } else {
        draw_text_centered(
            "Waiting for host",
            layout.start.0 + layout.start.2 / 2.0,
            layout.start.1 + layout.start.3 / 2.0,
            LABEL_FONT,
            MUTED,
        );
    }
    draw_button(layout.leave, "Leave", mouse, ButtonKind::Normal);
}

fn column_x(rect: Rect, fraction: f32) -> f32 {
    rect.0 + rect.2 * fraction
}

fn slot_colour(index: u8) -> Color {
    SLOT_PALETTE
        .get(usize::from(index) % SLOT_PALETTE.len())
        .copied()
        .unwrap_or(TEXT)
}
