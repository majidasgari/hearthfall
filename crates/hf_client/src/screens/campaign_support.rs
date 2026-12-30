//! Drawing and input widgets for the campaign mission screen.

use macroquad::prelude::*;

use super::*;
use crate::screens::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, HEADING_FONT, LABEL_FONT, MUTED,
    PANEL, PANEL_HOVER, READY, Rect, TEXT, clip_ellipsis, draw_button, draw_heading, draw_label,
    draw_panel, draw_text_centered, fill_rect, point_in_rect, stroke_rect,
};

const BRIEFING_FONT: u16 = 19;
const LINE_H: f32 = 26.0;
const TITLE_FONT: u16 = 24;
const ROW_FONT: u16 = 20;

fn start_selected(state: &mut CampaignState) -> CampaignAction {
    let Some(mission) = state.mission(state.selected) else {
        state.error = Some("No mission selected".to_owned());
        return CampaignAction::None;
    };
    let mission_id = mission.id.clone();
    match state.load_mission_scenario(state.selected) {
        Ok(scenario) => {
            state.error = None;
            CampaignAction::Start {
                mission: mission_id,
                scenario,
            }
        }
        Err(error) => {
            state.error = Some(error);
            CampaignAction::None
        }
    }
}

/// Draws the campaign screen and handles input, returning the requested action.
#[rustfmt::skip]
pub fn draw_and_input(state: &mut CampaignState, vp: (f32, f32)) -> CampaignAction {
    let count = state.campaign.mission.len();
    state.selected = if count == 0 { 0 } else { state.selected.min(count - 1) };
    let layout = campaign_layout(vp, count, state.selected);
    let mouse = mouse_position();
    let mut action = CampaignAction::None;
    if is_mouse_button_pressed(MouseButton::Left) {
        if let Some(row) = layout.rows.iter().position(|rect| point_in_rect(*rect, mouse)) {
            state.selected = layout.first_mission + row;
            state.error = None;
        } else if point_in_rect(layout.back, mouse) { action = CampaignAction::Back; }
        else if point_in_rect(layout.start, mouse) && count > 0 { action = start_selected(state); }
    }
    if is_key_pressed(KeyCode::Escape) { action = CampaignAction::Back; }
    else if count > 0 && is_key_pressed(KeyCode::Up) { state.selected = state.selected.saturating_sub(1); state.error = None; }
    else if count > 0 && is_key_pressed(KeyCode::Down) { state.selected = (state.selected + 1).min(count - 1); state.error = None; }
    else if count > 0 && is_key_pressed(KeyCode::Enter) { action = start_selected(state); }
    draw(state, &layout, vp, mouse);
    action
}

#[rustfmt::skip]
fn draw(state: &CampaignState, layout: &CampaignLayout, vp: (f32, f32), mouse: (f32, f32)) {
    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    draw_label("CAMPAIGN", layout.heading.0, layout.heading.1 - 32.0, MUTED);
    let max_title = (vp.0 - layout.heading.0 - 18.0).max(120.0);
    let title = clip_ellipsis(&state.campaign.name, max_title, HEADING_FONT);
    draw_heading(&title, layout.heading.0, layout.heading.1);
    let count = state.campaign.mission.len();
    if count == 0 {
        draw_panel(layout.list);
        let cx = layout.list.0 + layout.list.2 / 2.0;
        draw_text_centered("No missions available.", cx, layout.list.1 + layout.list.3 / 2.0, LABEL_FONT, MUTED);
    }
    for (offset, (row, mission)) in layout.rows.iter().zip(state.campaign.mission.iter().skip(layout.first_mission)).enumerate() {
        let index = layout.first_mission + offset;
        draw_mission_row(state, *row, index, mission, index == state.selected, point_in_rect(*row, mouse));
    }
    draw_briefing(state, layout, count);
    let kind = if count == 0 { ButtonKind::Disabled } else { ButtonKind::Primary };
    draw_button(layout.start, "Start Mission", mouse, kind);
    draw_button(layout.back, "Back", mouse, ButtonKind::Normal);
    if let Some(error) = &state.error {
        let width = (layout.start.0 - layout.heading.0 - 16.0).max(120.0);
        draw_label(&clip_ellipsis(error, width, LABEL_FONT), layout.heading.0, layout.error_y, ERROR);
    }
}

#[rustfmt::skip]
fn draw_mission_row(state: &CampaignState, row: Rect, index: usize, mission: &CampaignMission, selected: bool, hover: bool) {
    fill_rect(row, if selected || hover { PANEL_HOVER } else { PANEL });
    let border = if selected { ACCENT } else if hover { BORDER_HOVER } else { BORDER };
    stroke_rect(row, if selected { 2.0 } else { 1.0 }, border);
    let baseline = row.1 + row.3 / 2.0 + 6.0;
    let done = state.completed.contains(&mission.id);
    let mut right = row.0 + row.2 - 12.0;
    if done {
        let label = "DONE";
        let width = measure_text(label, None, LABEL_FONT, 1.0).width;
        right -= width;
        draw_label(label, right, baseline, READY);
        right -= 10.0;
    }
    draw_label(&format!("{:02}", index + 1), row.0 + 12.0, baseline, if selected { ACCENT } else { MUTED });
    let name_w = (right - (row.0 + 44.0)).max(40.0);
    let name = clip_ellipsis(&mission.name, name_w, ROW_FONT);
    draw_text(&name, row.0 + 44.0, baseline, f32::from(ROW_FONT), if selected { ACCENT } else { TEXT });
}

#[rustfmt::skip]
fn draw_briefing(state: &CampaignState, layout: &CampaignLayout, count: usize) {
    let panel = layout.briefing;
    draw_panel(panel);
    let text_x = panel.0 + 18.0;
    let text_w = (panel.2 - 36.0).max(40.0);
    let hidden = layout.hidden_before + layout.hidden_after;
    let Some(mission) = state.mission(state.selected) else {
        draw_text_centered("Select a mission.", panel.0 + panel.2 / 2.0, panel.1 + panel.3 / 2.0, LABEL_FONT, MUTED);
        return;
    };
    let done = state.completed.contains(&mission.id);
    let status = if done { "Completed" } else { "Not completed" };
    let status_w = measure_text(status, None, LABEL_FONT, 1.0).width;
    draw_label(status, panel.0 + panel.2 - 18.0 - status_w, layout.briefing_title_y, if done { READY } else { MUTED });
    let title_w = (text_w - status_w - 14.0).max(60.0);
    let title = clip_ellipsis(&mission.name, title_w, TITLE_FONT);
    draw_text(&title, text_x, layout.briefing_title_y, f32::from(TITLE_FONT), ACCENT);
    let divider_y = layout.briefing_title_y + 12.0;
    draw_line(text_x, divider_y, panel.0 + panel.2 - 18.0, divider_y, 1.0, BORDER);
    let reserve = if hidden > 0 { 38.0 } else { 22.0 };
    let available = panel.1 + panel.3 - reserve - layout.briefing_text_y;
    let max_lines = (available / LINE_H).floor().max(0.0) as usize;
    let briefing = if mission.briefing.trim().is_empty() { "No briefing." } else { mission.briefing.as_str() };
    for (i, line) in wrap_text(briefing, text_w, BRIEFING_FONT, max_lines).iter().enumerate() {
        draw_text(line, text_x, layout.briefing_text_y + i as f32 * LINE_H, f32::from(BRIEFING_FONT), TEXT);
    }
    if hidden > 0 {
        let first = layout.first_mission + 1;
        let last = layout.first_mission + layout.rows.len();
        let line = format!("Missions {first}-{last} of {count} ({hidden} hidden)");
        let shown = clip_ellipsis(&line, text_w, LABEL_FONT);
        draw_label(&shown, text_x, panel.1 + panel.3 - 12.0, MUTED);
    }
}

#[rustfmt::skip]
fn wrap_text(text: &str, width: f32, size: u16, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut overflow = false;
    if max_lines == 0 || width <= 8.0 { return lines; }
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if current.is_empty() || measure_text(&candidate, None, size, 1.0).width <= width {
            if lines.len() < max_lines { current = candidate; } else { overflow = true; break; }
        } else {
            lines.push(std::mem::take(&mut current));
            if lines.len() >= max_lines { overflow = true; break; }
            current = word.to_owned();
        }
    }
    if !current.is_empty() && lines.len() < max_lines { lines.push(current); }
    if overflow && let Some(last) = lines.last_mut() {
        let with = format!("{last} ...");
        *last = clip_ellipsis(&with, width, size);
    }
    lines.into_iter().map(|line| clip_ellipsis(&line, width, size)).collect()
}
