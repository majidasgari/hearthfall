//! In-game chat input and overlay for network matches.

use macroquad::prelude::*;

use crate::app::App;

/// Maximum number of chat lines drawn at once over the game view.
const MAX_LINES: usize = 6;
/// Longest accepted chat line, in bytes.
const MAX_INPUT: usize = 240;

/// Whether the current session is a network lockstep session.
pub fn is_net(app: &App) -> bool {
    app.session
        .as_ref()
        .is_some_and(|session| session.as_net().is_some())
}

/// Enter opens chat, Escape closes it, Enter again sends the trimmed line.
pub fn handle_chat_input(app: &mut App, input: &mut String, focused: &mut bool) {
    if !is_net(app) {
        *focused = false;
        input.clear();
        return;
    }
    if !*focused {
        if is_key_pressed(KeyCode::Enter) {
            *focused = true;
        }
        return;
    }
    if is_key_pressed(KeyCode::Escape) {
        *focused = false;
        input.clear();
        return;
    }
    while let Some(ch) = get_char_pressed() {
        if !ch.is_control() && input.len() < MAX_INPUT {
            input.push(ch);
        }
    }
    if is_key_pressed(KeyCode::Backspace) {
        input.pop();
    }
    if is_key_pressed(KeyCode::Enter) {
        let text = input.trim().to_owned();
        input.clear();
        *focused = false;
        if !text.is_empty() {
            app.send_chat(&text);
        }
    }
}

/// Draws the last few chat lines and, while focused, the input line.
pub fn draw_chat(app: &App, vp: (f32, f32), input: &str, focused: bool) {
    if !is_net(app) || (app.net_chat.is_empty() && !focused) {
        return;
    }
    let lines: Vec<&String> = app
        .net_chat
        .iter()
        .rev()
        .take(MAX_LINES)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let line_height = 18.0;
    let x = 14.0;
    let count = lines.len() + usize::from(focused);
    let bottom = vp.1 - 30.0;
    let top = bottom - count as f32 * line_height - 10.0;
    draw_rectangle(
        x - 8.0,
        top,
        540.0,
        count as f32 * line_height + 14.0,
        Color::new(0.0, 0.0, 0.0, 0.55),
    );
    let mut y = top + 18.0;
    for line in lines {
        draw_text(line, x, y, 16.0, Color::new(0.92, 0.92, 0.88, 1.0));
        y += line_height;
    }
    if focused {
        let prompt = format!("> {input}_");
        draw_text(&prompt, x, y, 16.0, Color::new(1.0, 0.9, 0.5, 1.0));
    }
}
