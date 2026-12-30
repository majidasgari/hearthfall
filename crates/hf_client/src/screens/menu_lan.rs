//! LAN host list drawing for the main menu.

use macroquad::prelude::measure_text;

use super::super::common::{
    BORDER, BORDER_HOVER, LABEL_FONT, MUTED, PANEL, PANEL_HOVER, Rect, TEXT, clip_ellipsis,
    draw_label, fill_rect, hovered, stroke_rect,
};
use super::{MenuLayout, MenuState};

pub(crate) fn draw_lan_list(layout: &MenuLayout, state: &MenuState, mouse: (f32, f32)) {
    if state.lan.is_empty() {
        draw_label(
            "No LAN hosts yet - press Refresh LAN.",
            layout.lan_area.0,
            layout.lan_area.1 + 4.0,
            MUTED,
        );
        return;
    }
    for (index, row) in layout.lan_rows.iter().enumerate() {
        let Some((label, address)) = state.lan.get(index) else {
            break;
        };
        draw_lan_row(*row, label, address, hovered(*row, mouse));
    }
    if layout.lan_hidden > 0 {
        let y = layout
            .lan_rows
            .last()
            .map_or(layout.lan_area.1, |row| row.1 + row.3)
            + 4.0;
        let more = format!("+{} more", layout.lan_hidden);
        draw_label(&more, layout.lan_area.0, y, MUTED);
    }
}

fn draw_lan_row(rect: Rect, label: &str, address: &str, hover: bool) {
    fill_rect(rect, if hover { PANEL_HOVER } else { PANEL });
    stroke_rect(rect, 1.0, if hover { BORDER_HOVER } else { BORDER });
    let label = clip_ellipsis(label, rect.2 * 0.55, LABEL_FONT);
    draw_label(&label, rect.0 + 10.0, rect.1 + 7.0, TEXT);
    let address = clip_ellipsis(address, rect.2 * 0.42, LABEL_FONT);
    let width = measure_text(&address, None, LABEL_FONT, 1.0).width;
    draw_label(
        &address,
        rect.0 + rect.2 - width - 10.0,
        rect.1 + 7.0,
        MUTED,
    );
}
