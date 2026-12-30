//! Drawing for the production queue overlay (split for the line limit).

use super::*;
use macroquad::prelude::{draw_rectangle, draw_rectangle_lines, draw_text};

impl QueuePanel {
    /// Draws the overlay in the upper-right at the default UI scale.
    pub fn draw(&self, world: &World, player: PlayerId, vp: (f32, f32)) {
        self.draw_scaled(world, player, vp, 1.0);
    }

    /// Draws the overlay in the upper-right scaled by `scale` (task 22.1).
    pub fn draw_scaled(&self, world: &World, player: PlayerId, vp: (f32, f32), scale: f32) {
        if !self.open {
            return;
        }
        let rows = entries(world, player);
        let line_count: usize = rows
            .iter()
            .map(|row| 1 + row.items.len() + usize::from(row.research.is_some()))
            .sum::<usize>()
            .max(1);
        let pad = PAD * scale;
        let title_font = TITLE_FONT * scale;
        let line_font = LINE_FONT * scale;
        let line_h = LINE_H * scale;
        let panel_w = PANEL_W * scale;
        let x = (vp.0 - PANEL_RIGHT_INSET * scale - panel_w).max(4.0);
        let y = PANEL_TOP * scale;
        let height = pad * 2.0 + title_font + line_count as f32 * line_h;
        draw_rectangle(x, y, panel_w, height, PANEL_BG);
        draw_rectangle_lines(x, y, panel_w, height, scale, PANEL_BORDER);
        draw_text(
            "Production",
            x + pad,
            y + pad + title_font,
            title_font,
            TITLE_COLOR,
        );
        let text_x = x + pad;
        let mut baseline = y + pad + title_font + line_h;
        if rows.is_empty() {
            draw_text("No production", text_x, baseline, line_font, EMPTY_COLOR);
            return;
        }
        for row in &rows {
            draw_text(&row.name, text_x, baseline, line_font, BUILDING_COLOR);
            baseline += line_h;
            for (name, ticks) in &row.items {
                let line = format!("  {name}  {ticks}t");
                draw_text(&line, text_x, baseline, line_font, ITEM_COLOR);
                baseline += line_h;
            }
            if let Some((name, ticks)) = &row.research {
                let line = format!("  Research: {name}  {ticks}t");
                draw_text(&line, text_x, baseline, line_font, RESEARCH_COLOR);
                baseline += line_h;
            }
        }
    }
}
