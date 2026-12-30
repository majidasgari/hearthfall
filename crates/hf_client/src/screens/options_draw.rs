//! Drawing for the Options screen (task 22.1). All pixel sizes and font sizes are
//! multiplied by the UI scale from `OptionsRects::scale`.

use macroquad::prelude::{Color, draw_text, measure_text};

use crate::hotkeys::ACTIONS;
use crate::screens::common::{
    self, ACCENT, ACCENT_DIM, BORDER, BORDER_HOVER, ButtonKind, ERROR, FIELD_BG, LABEL_FONT, MUTED,
    PANEL, PANEL_HOVER, PRIMARY_BG, PRIMARY_BG_HOVER, READY, Rect, TEXT,
};

use super::panel::{OptionsRects, PAGES, ROW_HEIGHT, TAB_NAMES, row_rect};
use super::{OptionsPage, OptionsState};

const HEADING_FONT: u16 = 30;
const BUTTON_FONT: u16 = 22;
const ROW_FONT: u16 = 20;
const FOOTER_RESET: &str = "Reset to defaults";
const SAVE_HINT: &str = "Adjust the options, then press Save.";
const HOTKEY_HINT: &str = "Click an action, then press a new key. Escape cancels.";

fn text_size(base: u16, s: f32) -> u16 {
    (f32::from(base) * s).round().max(8.0) as u16
}

fn text_width(text: &str, base: u16, s: f32) -> f32 {
    measure_text(text, None, text_size(base, s), 1.0).width
}

fn draw_line(text: &str, x: f32, baseline: f32, base: u16, color: Color, s: f32) {
    draw_text(text, x, baseline, f32::from(text_size(base, s)), color);
}

fn center_text(text: &str, cx: f32, cy: f32, base: u16, color: Color, s: f32) {
    let size = text_size(base, s);
    let dims = measure_text(text, None, size, 1.0);
    draw_text(
        text,
        cx - dims.width / 2.0,
        cy + dims.offset_y - dims.height / 2.0,
        f32::from(size),
        color,
    );
}

fn draw_button(rect: Rect, caption: &str, mouse: (f32, f32), kind: ButtonKind, s: f32) {
    let hover = common::point_in_rect(rect, mouse) && kind != ButtonKind::Disabled;
    let (background, border, caption_color) = match kind {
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
        ButtonKind::Disabled => (FIELD_BG, BORDER, MUTED),
    };
    common::fill_rect(rect, background);
    common::stroke_rect(rect, 2.0 * s, border);
    center_text(
        caption,
        rect.0 + rect.2 / 2.0,
        rect.1 + rect.3 / 2.0,
        BUTTON_FONT,
        caption_color,
        s,
    );
}

fn row_baseline(rect: Rect, s: f32) -> f32 {
    rect.1 + rect.3 * 0.5 + f32::from(LABEL_FONT) * 0.35 * s
}

fn row_text_baseline(rect: Rect, s: f32) -> f32 {
    rect.1 + ROW_HEIGHT * s * 0.5 + f32::from(LABEL_FONT) * 0.35 * s
}

fn draw_row(rect: Rect, mouse: (f32, f32), s: f32) {
    let hover = common::point_in_rect(rect, mouse);
    common::fill_rect(rect, if hover { PANEL_HOVER } else { PANEL });
    common::stroke_rect(rect, 1.5 * s, if hover { BORDER_HOVER } else { BORDER });
}

fn draw_toggle(rect: Rect, label: &str, on: bool, mouse: (f32, f32), s: f32) {
    draw_row(rect, mouse, s);
    draw_line(
        label,
        rect.0 + 12.0 * s,
        row_baseline(rect, s),
        ROW_FONT,
        TEXT,
        s,
    );
    let pill_w = 84.0 * s;
    let pill_h = 28.0 * s;
    let pill = (
        rect.0 + rect.2 - 12.0 * s - pill_w,
        rect.1 + (rect.3 - pill_h) / 2.0,
        pill_w,
        pill_h,
    );
    let (bg, edge, caption) = if on {
        (PRIMARY_BG, ACCENT, ACCENT)
    } else {
        (FIELD_BG, BORDER, MUTED)
    };
    common::fill_rect(pill, bg);
    common::stroke_rect(pill, 1.0 * s, edge);
    center_text(
        if on { "On" } else { "Off" },
        pill.0 + pill.2 / 2.0,
        pill.1 + pill.3 / 2.0,
        LABEL_FONT,
        caption,
        s,
    );
}

fn draw_video(state: &OptionsState, rects: &OptionsRects, mouse: (f32, f32)) {
    let s = rects.scale;
    let settings = &state.settings;
    draw_toggle(
        rects.video_rows[0],
        "Fullscreen",
        settings.fullscreen,
        mouse,
        s,
    );
    let row = rects.video_rows[1];
    draw_row(row, mouse, s);
    draw_line(
        "UI scale",
        row.0 + 12.0 * s,
        row_baseline(row, s),
        ROW_FONT,
        TEXT,
        s,
    );
    draw_button(rects.scale_down, "-", mouse, ButtonKind::Normal, s);
    draw_button(rects.scale_up, "+", mouse, ButtonKind::Normal, s);
    let value = format!("{:.1}%", settings.ui_scale_permille as f32 / 10.0);
    let cx = (rects.scale_down.0 + rects.scale_down.2 + rects.scale_up.0) / 2.0;
    center_text(&value, cx, row.1 + row.3 / 2.0, ROW_FONT, ACCENT, s);
    draw_toggle(rects.video_rows[2], "Show FPS", settings.show_fps, mouse, s);
}

fn draw_audio(state: &OptionsState, rects: &OptionsRects, mouse: (f32, f32)) {
    let s = rects.scale;
    let settings = &state.settings;
    let names = ["Master volume", "Music volume", "SFX volume"];
    let values = [
        settings.master_volume_permille,
        settings.music_volume_permille,
        settings.sfx_volume_permille,
    ];
    for index in 0..3 {
        let row = rects.audio_rows[index];
        let (_, track) = rects.sliders[index];
        draw_row(row, mouse, s);
        let baseline = row_baseline(row, s);
        draw_line(names[index], row.0 + 12.0 * s, baseline, ROW_FONT, TEXT, s);
        common::fill_rect(track, FIELD_BG);
        common::stroke_rect(track, 1.0 * s, BORDER);
        let fraction = values[index].min(1000) as f32 / 1000.0;
        if fraction > 0.0 {
            common::fill_rect((track.0, track.1, track.2 * fraction, track.3), ACCENT);
        }
        let text = format!("{}%", values[index] / 10);
        let w = text_width(&text, ROW_FONT, s);
        draw_line(
            &text,
            row.0 + row.2 - 12.0 * s - w,
            baseline,
            ROW_FONT,
            ACCENT,
            s,
        );
    }
}

fn draw_gameplay(state: &OptionsState, rects: &OptionsRects, mouse: (f32, f32)) {
    let s = rects.scale;
    draw_toggle(
        rects.gameplay_rows[0],
        "Colour-blind palette",
        state.settings.colour_blind_palette,
        mouse,
        s,
    );
    draw_toggle(
        rects.gameplay_rows[1],
        "Edge scroll",
        state.settings.edge_scroll,
        mouse,
        s,
    );
}

fn chord_conflict(state: &OptionsState, action: &str) -> bool {
    let hotkeys = &state.settings.hotkeys;
    let Some(chord) = hotkeys.chord_for(action) else {
        return false;
    };
    hotkeys
        .bindings
        .iter()
        .any(|(id, other)| id != action && *other == chord)
}

fn draw_hotkeys(state: &OptionsState, rects: &OptionsRects, mouse: (f32, f32)) {
    let s = rects.scale;
    let list = rects.list;
    common::fill_rect(list, FIELD_BG);
    common::stroke_rect(list, 1.0 * s, BORDER);
    if list.3 <= 0.0 || list.2 <= 0.0 {
        return;
    }
    let row_h = ROW_HEIGHT * s;
    let hovered = rects
        .hotkeys
        .iter()
        .find(|(_, rect)| common::point_in_rect(*rect, mouse))
        .map(|(index, _)| *index);
    let list_top = list.1;
    let list_bottom = list.1 + list.3;
    for (index, (id, label)) in ACTIONS.iter().enumerate() {
        let rect = row_rect(list, index, state.scroll, s);
        let top = rect.1.max(list_top);
        let bottom = (rect.1 + rect.3).min(list_bottom);
        if bottom - top < row_h * 0.6 {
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
        if bottom - top >= row_h - 0.5 {
            common::stroke_rect(rect, 1.5 * s, border);
        }
        let baseline = row_text_baseline(rect, s);
        draw_line(
            label,
            rect.0 + 12.0 * s,
            baseline,
            LABEL_FONT,
            if capturing { ACCENT } else { TEXT },
            s,
        );
        let (chord_text, chord_color) = if capturing {
            ("Press a key...".to_owned(), ACCENT)
        } else {
            let text = state
                .settings
                .hotkeys
                .label(id)
                .unwrap_or_else(|| "Unbound".to_owned());
            let color = if chord_conflict(state, id) {
                ERROR
            } else {
                TEXT
            };
            (text, color)
        };
        let font = text_size(LABEL_FONT, s);
        let shown = common::clip_ellipsis(&chord_text, rect.2 * 0.5, font);
        let shown_w = measure_text(&shown, None, font, 1.0).width;
        let right = rect.0 + rect.2 - 12.0 * s;
        draw_text(
            &shown,
            right - shown_w,
            baseline,
            f32::from(font),
            chord_color,
        );
    }
}

/// Draws the whole Options screen from the geometry computed for this frame.
pub fn draw_screen(state: &OptionsState, rects: &OptionsRects, mouse: (f32, f32)) {
    let s = rects.scale;
    draw_line(
        "Options",
        rects.tabs[0].0,
        42.0 * s,
        HEADING_FONT,
        ACCENT,
        s,
    );
    for (index, tab) in rects.tabs.iter().enumerate() {
        let kind = if PAGES[index] == state.page {
            ButtonKind::Primary
        } else {
            ButtonKind::Normal
        };
        draw_button(*tab, TAB_NAMES[index], mouse, kind, s);
    }
    let hint = if state.page == OptionsPage::Hotkeys {
        HOTKEY_HINT
    } else {
        SAVE_HINT
    };
    if rects.hint.2 > 60.0 * s {
        let font = text_size(LABEL_FONT, s);
        let shown = common::clip_ellipsis(hint, rects.hint.2, font);
        draw_text(&shown, rects.hint.0, rects.hint.1, f32::from(font), MUTED);
    }
    match state.page {
        OptionsPage::Video => draw_video(state, rects, mouse),
        OptionsPage::Audio => draw_audio(state, rects, mouse),
        OptionsPage::Gameplay => draw_gameplay(state, rects, mouse),
        OptionsPage::Hotkeys => draw_hotkeys(state, rects, mouse),
    }
    if let Some(error) = &state.error {
        let font = text_size(LABEL_FONT, s);
        let shown = common::clip_ellipsis(error, rects.content.2.max(0.0), font);
        draw_text(
            &shown,
            rects.content.0,
            rects.error_y,
            f32::from(font),
            ERROR,
        );
    } else if let Some(status) = &state.status {
        let font = text_size(LABEL_FONT, s);
        let shown = common::clip_ellipsis(status, rects.content.2.max(0.0), font);
        draw_text(
            &shown,
            rects.content.0,
            rects.error_y,
            f32::from(font),
            READY,
        );
    }
    if let Some(reset) = rects.reset {
        draw_button(reset, FOOTER_RESET, mouse, ButtonKind::Normal, s);
    }
    draw_button(rects.save, "Save", mouse, ButtonKind::Primary, s);
    draw_button(rects.back, "Back", mouse, ButtonKind::Normal, s);
}
