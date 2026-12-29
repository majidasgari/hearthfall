//! Shared palette, widgets and text helpers for the menu, setup and lobby screens.
//!
//! Everything here is a small pure drawing or hit-testing helper so the three screen
//! modules stay well under the 400-line limit and can share one consistent look.

use hf_net::protocol::{LobbySettings, LobbySlot};
use macroquad::prelude::{Color, draw_rectangle, draw_rectangle_lines, draw_text, measure_text};

/// Axis-aligned screen rectangle `(x, y, width, height)` in pixels.
pub type Rect = (f32, f32, f32, f32);

/// Font size of secondary labels, hints and status lines.
pub const LABEL_FONT: u16 = 18;
/// Font size of button captions.
pub const BUTTON_FONT: u16 = 22;
/// Font size of text inside editable fields.
pub const FIELD_FONT: u16 = 20;
/// Font size of page headings.
pub const HEADING_FONT: u16 = 30;

/// Full-screen background.
pub const BACKGROUND: Color = Color::new(0.05, 0.06, 0.09, 1.0);
/// Resting panel/row/button background.
pub const PANEL: Color = Color::new(0.09, 0.10, 0.14, 0.96);
/// Hovered panel/row/button background.
pub const PANEL_HOVER: Color = Color::new(0.15, 0.17, 0.23, 0.98);
/// Editable field background.
pub const FIELD_BG: Color = Color::new(0.04, 0.05, 0.07, 1.0);
/// Resting border of panels, buttons and fields.
pub const BORDER: Color = Color::new(0.30, 0.34, 0.42, 0.95);
/// Hovered/focused border.
pub const BORDER_HOVER: Color = Color::new(0.78, 0.82, 0.90, 1.0);
/// Gold accent used for titles, focus and primary buttons.
pub const ACCENT: Color = Color::new(0.88, 0.68, 0.30, 1.0);
/// Dim gold used for primary-button outlines at rest.
pub const ACCENT_DIM: Color = Color::new(0.52, 0.40, 0.18, 1.0);
/// Primary text colour.
pub const TEXT: Color = Color::new(0.94, 0.95, 0.98, 1.0);
/// Muted text colour.
pub const MUTED: Color = Color::new(0.58, 0.62, 0.70, 1.0);
/// Error text colour.
pub const ERROR: Color = Color::new(0.95, 0.42, 0.38, 1.0);
/// Positive/ready text colour.
pub const READY: Color = Color::new(0.42, 0.85, 0.48, 1.0);
/// Background of a primary button at rest.
pub const PRIMARY_BG: Color = Color::new(0.30, 0.22, 0.10, 1.0);
/// Background of a primary button under the mouse.
pub const PRIMARY_BG_HOVER: Color = Color::new(0.42, 0.31, 0.14, 1.0);
/// Background of a disabled button.
pub const DISABLED_BG: Color = Color::new(0.07, 0.08, 0.10, 0.90);
/// Caption colour of a disabled button.
pub const DISABLED_TEXT: Color = Color::new(0.44, 0.47, 0.54, 0.95);
/// Drop shadow of the big game title.
pub const TITLE_SHADOW: Color = Color::new(0.0, 0.0, 0.0, 0.55);

/// Button presentation style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// Ordinary dark button.
    Normal,
    /// Gold-outlined call to action.
    Primary,
    /// Greyed-out, non-interactive button.
    Disabled,
}

/// True when `point` lies inside `rect`; edges count as inside.
pub fn point_in_rect(rect: Rect, point: (f32, f32)) -> bool {
    let (x, y, width, height) = rect;
    point.0 >= x && point.0 <= x + width && point.1 >= y && point.1 <= y + height
}

/// True when the mouse position `mouse` is over `rect`.
pub fn hovered(rect: Rect, mouse: (f32, f32)) -> bool {
    point_in_rect(rect, mouse)
}

/// Fills `rect` with `color`.
pub fn fill_rect(rect: Rect, color: Color) {
    let (x, y, width, height) = rect;
    draw_rectangle(x, y, width, height, color);
}

/// Draws a `thickness`-pixel outline around `rect`.
pub fn stroke_rect(rect: Rect, thickness: f32, color: Color) {
    let (x, y, width, height) = rect;
    draw_rectangle_lines(x, y, width, height, thickness, color);
}

/// Draws a label at `(x, y)` in the shared label font.
pub fn draw_label(text: &str, x: f32, y: f32, color: Color) {
    draw_text(text, x, y, f32::from(LABEL_FONT), color);
}

/// Draws a panel background with a thin border.
pub fn draw_panel(rect: Rect) {
    fill_rect(rect, PANEL);
    stroke_rect(rect, 1.0, BORDER);
}

/// Draws a left-aligned page heading in the accent colour.
pub fn draw_heading(text: &str, x: f32, y: f32) {
    draw_text(text, x, y, f32::from(HEADING_FONT), ACCENT);
}

/// Draws a button background, border and centred caption. The hover state is derived
/// from the current mouse position `mouse`.
pub fn draw_button(rect: Rect, label: &str, mouse: (f32, f32), kind: ButtonKind) {
    let hover = point_in_rect(rect, mouse) && kind != ButtonKind::Disabled;
    let (background, border, caption) = match kind {
        ButtonKind::Primary => (
            if hover { PRIMARY_BG_HOVER } else { PRIMARY_BG },
            if hover { ACCENT } else { ACCENT_DIM },
            TEXT,
        ),
        ButtonKind::Normal => (
            if hover { PANEL_HOVER } else { PANEL },
            if hover { BORDER_HOVER } else { BORDER },
            TEXT,
        ),
        ButtonKind::Disabled => (DISABLED_BG, BORDER, DISABLED_TEXT),
    };
    fill_rect(rect, background);
    stroke_rect(rect, 2.0, border);
    draw_text_centered(
        label,
        rect.0 + rect.2 / 2.0,
        rect.1 + rect.3 / 2.0,
        BUTTON_FONT,
        caption,
    );
}

/// Draws an editable text field with an optional label above it. When `focused` is
/// true the border is gold and a cursor is drawn after the (tail-fitted) text.
pub fn draw_field(rect: Rect, label: Option<&str>, text: &str, placeholder: &str, focused: bool) {
    let (x, y, width, height) = rect;
    if let Some(label) = label {
        draw_label(label, x, y - 28.0, if focused { ACCENT } else { MUTED });
    }
    fill_rect(rect, FIELD_BG);
    stroke_rect(rect, 2.0, if focused { ACCENT } else { BORDER });
    let text_y = y + (height - f32::from(FIELD_FONT)) / 2.0;
    if text.is_empty() && !focused {
        draw_text(placeholder, x + 8.0, text_y, f32::from(FIELD_FONT), MUTED);
        return;
    }
    let shown = tail_fit(text, width - 16.0, FIELD_FONT);
    draw_text(&shown, x + 8.0, text_y, f32::from(FIELD_FONT), TEXT);
    if focused {
        let end = x + 8.0 + measure_text(&shown, None, FIELD_FONT, 1.0).width + 2.0;
        draw_text("|", end, text_y, f32::from(FIELD_FONT), ACCENT);
    }
}

/// Draws `text` with its visual centre at `(cx, cy)`.
pub fn draw_text_centered(text: &str, cx: f32, cy: f32, size: u16, color: Color) {
    let dims = measure_text(text, None, size, 1.0);
    let x = cx - dims.width / 2.0;
    let y = cy + dims.offset_y - dims.height / 2.0;
    draw_text(text, x, y, f32::from(size), color);
}

/// Appends `c` when it is ASCII, allowed by `allowed` and the text has fewer than
/// `max_chars` characters. Returns whether the character was appended.
pub fn append_ascii(
    text: &mut String,
    c: char,
    allowed: fn(char) -> bool,
    max_chars: usize,
) -> bool {
    if c.is_ascii() && allowed(c) && text.chars().count() < max_chars {
        text.push(c);
        true
    } else {
        false
    }
}

/// Appends any non-control character (including non-ASCII) while the text is shorter
/// than `max_chars` characters. Returns whether the character was appended.
pub fn append_printable(text: &mut String, c: char, max_chars: usize) -> bool {
    if c.is_control() || text.chars().count() >= max_chars {
        return false;
    }
    text.push(c);
    true
}

/// Removes the last character of `text`; multibyte characters are removed whole.
pub fn pop_char(text: &mut String) -> bool {
    text.pop().is_some()
}

/// Shortens `text` from the front until it fits `max_width`, keeping the end visible.
pub fn tail_fit(text: &str, max_width: f32, size: u16) -> String {
    if measure_text(text, None, size, 1.0).width <= max_width {
        return text.to_owned();
    }
    let mut candidate = text;
    while measure_text(candidate, None, size, 1.0).width > max_width {
        let mut chars = candidate.chars();
        match chars.next() {
            Some(_) => candidate = chars.as_str(),
            None => break,
        }
    }
    candidate.to_owned()
}

/// Shortens `text` from the end and appends `...` until it fits `max_width`.
pub fn clip_ellipsis(text: &str, max_width: f32, size: u16) -> String {
    if measure_text(text, None, size, 1.0).width <= max_width {
        return text.to_owned();
    }
    let mut end = 0;
    for (index, ch) in text.char_indices() {
        let next = index + ch.len_utf8();
        let candidate = format!("{}...", &text[..next]);
        if measure_text(&candidate, None, size, 1.0).width > max_width {
            break;
        }
        end = next;
    }
    format!("{}...", &text[..end])
}

/// Display text of a seat: `"empty"`, a player name, or the name (or `"AI"`) of an AI seat.
pub fn slot_label(slot: Option<&LobbySlot>) -> String {
    match slot {
        Some(slot) if slot.occupied && slot.ai => {
            if slot.name.is_empty() {
                "AI".to_owned()
            } else {
                format!("{} (AI)", slot.name)
            }
        }
        Some(slot) if slot.occupied => {
            if slot.name.is_empty() {
                "Player".to_owned()
            } else {
                slot.name.clone()
            }
        }
        _ => "empty".to_owned(),
    }
}

/// Settings summary lines shown in the lobby's right-hand panel.
pub fn settings_lines(settings: &LobbySettings) -> Vec<String> {
    vec![
        format!(
            "Map: {} ({} x {})",
            settings.map, settings.map_size, settings.map_size
        ),
        format!("Eras: {} to {}", settings.start_era, settings.end_era),
        format!("Mode: {}", settings.mode),
        format!("Population: {}", settings.population),
        format!("Speed: {}%", settings.speed_permille / 10),
        format!("Treaty: {} min", settings.treaty_minutes),
        format!("Cheats: {}", on_off(settings.cheats)),
        format!("Reveal map: {}", on_off(settings.reveal_map)),
        format!("Lock teams: {}", on_off(settings.lock_teams)),
    ]
}

fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}
