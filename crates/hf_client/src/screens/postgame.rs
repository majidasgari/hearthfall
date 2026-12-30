//! Post-game score screen (phase 19, task 18.3).
//!
//! The player table layout is pure so it can be tested headlessly; `draw` renders the
//! winner banner, the table, the score timeline graph and two placeholder buttons.

use hf_sim::PlayerStats;
use macroquad::prelude::{Color, draw_circle, draw_line, draw_text, screen_height, screen_width};

use super::common::{
    ACCENT, BACKGROUND, BORDER, ButtonKind, MUTED, PANEL, TEXT, draw_button, draw_panel,
    draw_text_centered, fill_rect,
};

/// Number of player columns in the score table.
const PLAYERS: usize = 8;
/// First table line baseline (header).
const TOP_MARGIN: f32 = 120.0;
/// Vertical spacing between table lines, large enough for the row font.
const ROW_HEIGHT: f32 = 30.0;
/// Left margin of every table line.
const LEFT_MARGIN: f32 = 24.0;

const NAME_MIN: usize = 8;
const NAME_MAX: usize = 18;
/// Fixed width of the five numeric columns (8 + 7 + 10 + 7 + 6) plus the five
/// two-space separators.
const FIXED_CHARS: usize = 48;

/// Player colour palette, matching `LobbySlot::colour` in the lobby screen.
const PLAYER_COLORS: [Color; PLAYERS] = [
    Color::new(0.35, 0.62, 0.95, 1.0),
    Color::new(0.92, 0.38, 0.34, 1.0),
    Color::new(0.42, 0.80, 0.45, 1.0),
    Color::new(0.93, 0.80, 0.32, 1.0),
    Color::new(0.72, 0.48, 0.93, 1.0),
    Color::new(0.95, 0.60, 0.28, 1.0),
    Color::new(0.35, 0.82, 0.86, 1.0),
    Color::new(0.93, 0.52, 0.75, 1.0),
];

/// Data shown on the post-game screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PostGameData {
    pub stats: [PlayerStats; 8],
    pub names: Vec<String>,
    pub score: [u32; 8],
    pub timeline: Vec<(u32, [u32; 8])>,
}

/// Deterministic colour of player `index` (wraps after eight; never panics).
fn player_color(index: usize) -> Color {
    PLAYER_COLORS.get(index % PLAYERS).copied().unwrap_or(TEXT)
}

/// Number of characters available for the name column at `width`.
fn name_width(width: f32) -> usize {
    let budget = if width.is_finite() && width > 0.0 {
        (width / 9.0).floor() as usize
    } else {
        0
    };
    budget.saturating_sub(FIXED_CHARS).clamp(NAME_MIN, NAME_MAX)
}

/// Display name of player `index`, falling back to `Player n` when absent or blank.
fn player_name(data: &PostGameData, index: usize) -> String {
    let raw = data.names.get(index).map(String::as_str).unwrap_or("");
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        format!("Player {}", index + 1)
    } else {
        trimmed.to_owned()
    }
}

/// Truncates `name` to `width` characters (with `..`) and left-pads it with spaces.
fn fit_name(name: &str, width: usize) -> String {
    let mut out: String = if name.chars().count() <= width {
        name.to_owned()
    } else if width > 2 {
        let mut short: String = name.chars().take(width - 2).collect();
        short.push_str("..");
        short
    } else {
        name.chars().take(width).collect()
    };
    let count = out.chars().count();
    for _ in count..width {
        out.push(' ');
    }
    out
}

fn header_line(name_w: usize) -> String {
    format!(
        "{}  {:>8}  {:>7}  {:>10}  {:>7}  {:>6}",
        fit_name("Player", name_w),
        "Military",
        "Economy",
        "Technology",
        "Society",
        "Score",
    )
}

fn player_line(name: &str, cols: [u32; 5], name_w: usize) -> String {
    format!(
        "{}  {:>8}  {:>7}  {:>10}  {:>7}  {:>6}",
        fit_name(name, name_w),
        cols[0],
        cols[1],
        cols[2],
        cols[3],
        cols[4],
    )
}

/// Players tied for the highest score, in seat order.
fn leaders(data: &PostGameData) -> Vec<usize> {
    let best = data.score.iter().copied().max().unwrap_or(0);
    (0..PLAYERS)
        .filter(|&index| data.score[index] == best)
        .collect()
}

/// Lays out the table rows as `(line, x, y)`: one header line plus one line per
/// player (always nine lines), with strictly increasing, non-overlapping `y`.
pub fn layout(data: &PostGameData, width: f32) -> Vec<(String, f32, f32)> {
    let name_w = name_width(width);
    let x = if width.is_finite() {
        LEFT_MARGIN.min((width - 1.0).max(0.0))
    } else {
        LEFT_MARGIN
    };
    let mut rows = Vec::with_capacity(PLAYERS + 1);
    rows.push((header_line(name_w), x, TOP_MARGIN));
    for index in 0..PLAYERS {
        let stats = &data.stats[index];
        let cols = [
            stats.military(),
            stats.economy(),
            stats.technology(),
            stats.society(),
            data.score[index],
        ];
        let line = player_line(&player_name(data, index), cols, name_w);
        let y = TOP_MARGIN + ROW_HEIGHT * (index as f32 + 1.0);
        rows.push((line, x, y));
    }
    rows
}

impl PostGameData {
    /// Draws the post-game screen: winner banner, score table, timeline graph and
    /// the two placeholder buttons. `hover` highlights the button under the pointer.
    pub fn draw(&self, hover: Option<(f32, f32)>) {
        draw(self, hover);
    }
}

/// Screen rectangle of the post-game back button.
pub fn back_rect(vp: (f32, f32)) -> (f32, f32, f32, f32) {
    let button_w = 200.0_f32.min((vp.0 - 26.0).max(40.0));
    let button_h = 44.0;
    let table_end = TOP_MARGIN + ROW_HEIGHT * (PLAYERS as f32 + 1.0);
    let buttons_y = (vp.1 - 30.0 - button_h).max(table_end + 10.0);
    let back_x = (vp.0 - 30.0 - button_w).max(10.0);
    (back_x, buttons_y, button_w, button_h)
}

/// Draws the post-game screen: winner banner, score table, timeline graph and the
/// two placeholder buttons. `hover` highlights the button under the pointer.
pub fn draw(data: &PostGameData, hover: Option<(f32, f32)>) {
    draw_labeled(data, hover, "Back to menu");
}

/// Same as [`draw`] with a custom caption for the primary back button.
pub fn draw_labeled(data: &PostGameData, hover: Option<(f32, f32)>, back_label: &str) {
    let width = screen_width();
    let height = screen_height();
    fill_rect((0.0, 0.0, width, height), BACKGROUND);

    // Winner banner: a unique top score wins, any tie is a draw.
    let tied = leaders(data);
    let winner = if tied.len() == 1 {
        tied.first().copied()
    } else {
        None
    };
    let title = if winner.is_some() { "VICTORY" } else { "DRAW" };
    draw_text_centered(title, width / 2.0, 42.0, 46, ACCENT);
    let subtitle = match winner {
        Some(index) => format!("Winner: {}", short_name(data, index, 22)),
        None => {
            let names: Vec<String> = tied
                .iter()
                .map(|&index| short_name(data, index, 14))
                .collect();
            format!("Tied: {}", names.join(", "))
        }
    };
    draw_text_centered(&subtitle, width / 2.0, 84.0, 22, TEXT);

    // Score table.
    let rows = layout(data, width);
    let table_end = TOP_MARGIN + ROW_HEIGHT * (PLAYERS as f32 + 1.0);
    for (line_index, (line, x, y)) in rows.iter().enumerate() {
        if line_index == 0 {
            draw_text(line, *x, *y, 18.0, ACCENT);
            continue;
        }
        let player = line_index - 1;
        if winner == Some(player) {
            let panel_x = (x - 20.0).max(0.0);
            fill_rect(
                (
                    panel_x,
                    y - 20.0,
                    (width - 2.0 * panel_x).max(0.0),
                    ROW_HEIGHT - 2.0,
                ),
                PANEL,
            );
        }
        let color = player_color(player);
        fill_rect((x - 16.0, y - 13.0, 10.0, 10.0), color);
        let text_color = if winner == Some(player) { ACCENT } else { TEXT };
        draw_text(line, *x, *y, 18.0, text_color);
    }

    // Placeholder buttons along the bottom.
    let button_w = 200.0_f32.min((width - 26.0).max(40.0));
    let button_h = 44.0;
    let buttons_y = (height - 30.0 - button_h).max(table_end + 10.0);
    let back_x = (width - 30.0 - button_w).max(10.0);
    let save_x = (back_x - 16.0 - button_w).max(10.0);
    let mouse = hover.unwrap_or((-1.0, -1.0));
    draw_button(
        (save_x, buttons_y, button_w, button_h),
        "Save replay",
        mouse,
        ButtonKind::Normal,
    );
    draw_button(
        (back_x, buttons_y, button_w, button_h),
        back_label,
        mouse,
        ButtonKind::Primary,
    );

    // Timeline graph box.
    let graph_x = 40.0_f32.min(width * 0.05);
    let graph_w = (width - 2.0 * graph_x).max(0.0);
    let graph_y = table_end + 14.0;
    let graph_bottom = (buttons_y - 24.0).max(graph_y + 60.0);
    let graph_h = (graph_bottom - graph_y).max(60.0);
    draw_panel((graph_x, graph_y, graph_w, graph_h));
    draw_text(
        "Score over time",
        graph_x + 12.0,
        graph_y + 22.0,
        18.0,
        MUTED,
    );
    if data.timeline.is_empty() {
        draw_text_centered(
            "No timeline data",
            graph_x + graph_w / 2.0,
            graph_y + graph_h / 2.0,
            20,
            MUTED,
        );
        return;
    }

    let plot_x = graph_x + 28.0;
    let plot_y = graph_y + 34.0;
    let plot_w = (graph_w - 44.0).max(0.0);
    let plot_h = (graph_h - 52.0).max(0.0);
    let t_min = data.timeline.iter().map(|(t, _)| *t).min().unwrap_or(0);
    let t_max = data.timeline.iter().map(|(t, _)| *t).max().unwrap_or(0);
    let max_score = data
        .timeline
        .iter()
        .flat_map(|(_, scores)| scores.iter().copied())
        .max()
        .unwrap_or(0)
        .max(1);
    draw_line(plot_x, plot_y, plot_x, plot_y + plot_h, 1.0, BORDER);
    draw_line(
        plot_x,
        plot_y + plot_h,
        plot_x + plot_w,
        plot_y + plot_h,
        1.0,
        BORDER,
    );
    draw_text(
        format!("{max_score}"),
        graph_x + 4.0,
        plot_y + 6.0,
        14.0,
        MUTED,
    );
    draw_text("0", graph_x + 4.0, plot_y + plot_h, 14.0, MUTED);

    for player in 0..PLAYERS {
        let color = player_color(player);
        let mut previous: Option<(f32, f32)> = None;
        for (time, scores) in &data.timeline {
            let fx = if t_max > t_min {
                (time.saturating_sub(t_min) as f32) / ((t_max - t_min) as f32)
            } else {
                0.5
            };
            let fy = (scores[player] as f32 / max_score as f32).clamp(0.0, 1.0);
            let point = (plot_x + fx * plot_w, plot_y + plot_h - fy * plot_h);
            match previous {
                Some((px, py)) => {
                    draw_line(px, py, point.0, point.1, 2.0, color);
                }
                None => {
                    draw_circle(point.0, point.1, 2.5, color);
                }
            }
            previous = Some(point);
        }
    }
}

/// Truncates a player display name for the banner.
fn short_name(data: &PostGameData, index: usize, max_chars: usize) -> String {
    let name = player_name(data, index);
    if name.chars().count() <= max_chars {
        name
    } else if max_chars > 2 {
        let mut short: String = name.chars().take(max_chars - 2).collect();
        short.push_str("..");
        short
    } else {
        name.chars().take(max_chars).collect()
    }
}
