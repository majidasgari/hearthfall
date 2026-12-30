//! Drawing, layout and input widgets for the scenario editor screen.

use macroquad::prelude::*;

use super::*;
use crate::iso::tile_center_iso;
use crate::render::minimap::{MARGIN, MINIMAP_SIZE};
use crate::screens::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, LABEL_FONT, MUTED, PANEL,
    PANEL_HOVER, PRIMARY_BG_HOVER, Rect, TEXT, append_printable, clip_ellipsis, draw_button,
    draw_field, draw_label, draw_panel, draw_text_centered, fill_rect, point_in_rect, pop_char,
    stroke_rect,
};

const BAR_H: f32 = 44.0;
const PANEL_X: f32 = 8.0;
const PANEL_Y: f32 = 52.0;
const PANEL_W: f32 = 232.0;
const OBJECT_LIST_ROWS: usize = 7;
const TRIGGER_LIST_ROWS: usize = 5;
const FIELD_COLOR: Color = Color::new(0.04, 0.05, 0.07, 1.0);
const ROW_COLOR: Color = Color::new(0.07, 0.08, 0.11, 1.0);
const NATURE_COLOR: Color = Color::new(0.62, 0.86, 0.44, 1.0);
const MARKER_OUTLINE: Color = Color::new(0.03, 0.04, 0.06, 0.9);
const TAB_LABELS: [&str; 5] = ["Terrain", "Elevation", "Objects", "Players", "Triggers"];
const TAB_WIDTHS: [f32; 5] = [78.0, 88.0, 78.0, 78.0, 84.0];
const KIND_LABELS: [&str; 3] = ["Unit", "Building", "Node"];
#[rustfmt::skip]
const TERRAIN_LABELS: [&str; 8] = ["Grass", "Dirt", "Sand", "Snow", "Shallows", "Deep Water", "Road", "Cliff"];
#[rustfmt::skip]
const MODES: [EditorMode; 5] = [EditorMode::Terrain, EditorMode::Elevation, EditorMode::Objects, EditorMode::Players, EditorMode::Triggers];
#[rustfmt::skip]
const KINDS: [ObjectKind; 3] = [ObjectKind::Unit, ObjectKind::Building, ObjectKind::Node];
#[rustfmt::skip]
const PLAYER_COLORS: [Color; 8] = [
    Color::new(0.35, 0.62, 0.95, 1.0), Color::new(0.92, 0.38, 0.34, 1.0),
    Color::new(0.42, 0.80, 0.45, 1.0), Color::new(0.93, 0.80, 0.32, 1.0),
    Color::new(0.72, 0.48, 0.93, 1.0), Color::new(0.95, 0.60, 0.28, 1.0),
    Color::new(0.35, 0.82, 0.86, 1.0), Color::new(0.93, 0.52, 0.75, 1.0),
];

#[rustfmt::skip]
mod geo {
    use super::*;

    pub fn palette_row(p: Rect, i: usize) -> Rect { (p.0 + 10.0, p.1 + 34.0 + i as f32 * 32.0, p.2 - 20.0, 28.0) }
    pub fn elev_button(p: Rect, i: usize) -> Rect { (p.0 + 10.0, p.1 + 36.0 + i as f32 * 40.0, p.2 - 20.0, 34.0) }
    pub fn kind_tab(p: Rect, i: usize) -> Rect { let w = (p.2 - 24.0) / 3.0; (p.0 + 10.0 + i as f32 * (w + 2.0), p.1 + 34.0, w, 30.0) }
    pub fn object_arrows(p: Rect) -> (Rect, Rect) { let y = p.1 + 76.0; ((p.0 + 10.0, y, 34.0, 32.0), (p.0 + p.2 - 44.0, y, 34.0, 32.0)) }
    pub fn object_key_box(p: Rect) -> Rect { let (left, right) = object_arrows(p); (left.0 + 38.0, left.1, right.0 - left.0 - 42.0, 32.0) }
    pub fn key_list_row(p: Rect, row: usize) -> Rect { (p.0 + 10.0, p.1 + 118.0 + row as f32 * 30.0, p.2 - 20.0, 27.0) }
    pub fn key_window_start(index: usize, len: usize) -> usize { index.saturating_sub(3).min(len.saturating_sub(OBJECT_LIST_ROWS)) }
    pub fn player_arrows(p: Rect) -> [Rect; 4] {
        let (left, right, y1, y2) = (p.0 + 10.0, p.0 + p.2 - 44.0, p.1 + 54.0, p.1 + 120.0);
        [(left, y1, 34.0, 32.0), (right, y1, 34.0, 32.0), (left, y2, 34.0, 32.0), (right, y2, 34.0, 32.0)]
    }
    pub fn trigger_row_y(p: Rect, row: usize) -> f32 { p.1 + 44.0 + row as f32 * 20.0 }
    pub fn trigger_kind_rect(p: Rect, i: usize) -> Rect { let w = (p.2 - 26.0) / 2.0; (p.0 + 10.0 + i as f32 * (w + 6.0), p.1 + 150.0, w, 30.0) }
    pub fn trigger_seconds_rect(p: Rect) -> Rect { (p.0 + 10.0, p.1 + 224.0, 84.0, 30.0) }
    pub fn trigger_text_rect(p: Rect) -> Rect { (p.0 + 10.0, p.1 + 298.0, p.2 - 20.0, 30.0) }
    pub fn trigger_add_rect(p: Rect) -> Rect { (p.0 + 10.0, p.1 + 340.0, 96.0, 34.0) }
}
use geo::*;

#[rustfmt::skip]
struct Layout {
    bar: Rect, tabs: [Rect; 5], save: Rect, load: Rect, test: Rect, back: Rect, panel: Rect, minimap: Rect,
}

#[rustfmt::skip]
impl Layout {
    fn new(vp: (f32, f32), mode: EditorMode) -> Self {
        let mut x = 8.0;
        let tabs = std::array::from_fn(|i| { let rect = (x, 6.0, TAB_WIDTHS[i], 32.0); x += TAB_WIDTHS[i] + 4.0; rect });
        let x0 = (vp.0 - 8.0 - 310.0).max(0.0);
        let height: f32 = match mode { EditorMode::Terrain => 296.0, EditorMode::Elevation => 176.0, EditorMode::Objects => 340.0, EditorMode::Players => 220.0, EditorMode::Triggers => 384.0 };
        let panel = (PANEL_X, PANEL_Y, PANEL_W, height.min((vp.1 - PANEL_Y - 4.0).max(40.0)));
        Self {
            bar: (0.0, 0.0, vp.0, BAR_H), tabs,
            save: (x0, 6.0, 64.0, 32.0), load: (x0 + 70.0, 6.0, 64.0, 32.0),
            test: (x0 + 140.0, 6.0, 104.0, 32.0), back: (x0 + 250.0, 6.0, 60.0, 32.0),
            panel,
            minimap: (vp.0 - MINIMAP_SIZE - MARGIN, vp.1 - MINIMAP_SIZE - MARGIN, MINIMAP_SIZE, MINIMAP_SIZE),
        }
    }

    fn over_ui(&self, p: (f32, f32)) -> bool {
        point_in_rect(self.bar, p) || point_in_rect(self.panel, p) || point_in_rect(self.minimap, p)
    }
}

#[rustfmt::skip]
pub fn draw_and_input(state: &mut EditorState, vp: (f32, f32)) -> EditorAction {
    let mouse = mouse_position();
    camera_input(state, vp, mouse);
    let layout = Layout::new(vp, state.mode);
    let over_ui = layout.over_ui(mouse);
    let hover = if over_ui { None } else {
        let tile = state.camera.tile_under(mouse, vp);
        state.map.in_bounds(tile).then_some(tile)
    };
    let mut action = EditorAction::None;
    let escape = is_key_pressed(KeyCode::Escape);
    if escape && state.focus != TriggerField::None { state.focus = TriggerField::None; }
    else if escape { action = EditorAction::Back; }
    if state.focus != TriggerField::None { type_into(state); }
    if is_mouse_button_pressed(MouseButton::Left) {
        if let Some(index) = layout.tabs.iter().position(|tab| point_in_rect(*tab, mouse)) { state.mode = MODES[index]; state.focus = TriggerField::None; }
        else if point_in_rect(layout.save, mouse) { state.focus = TriggerField::None; state.save(); }
        else if point_in_rect(layout.load, mouse) { state.focus = TriggerField::None; state.load_next(); }
        else if point_in_rect(layout.test, mouse) { action = EditorAction::TestPlay(state.test_play_scenario()); }
        else if point_in_rect(layout.back, mouse) { action = EditorAction::Back; }
        else if point_in_rect(layout.panel, mouse) { if state.mode != EditorMode::Triggers { state.focus = TriggerField::None; } panel_click(state, layout.panel, mouse); }
        else if !over_ui && let Some(tile) = hover { map_left_click(state, tile); }
        else { state.focus = TriggerField::None; }
    }
    if is_mouse_button_pressed(MouseButton::Right) && !over_ui && let Some(tile) = hover { state.clear_object_at(tile); }
    draw(state, &layout, vp, mouse, hover);
    action
}

#[rustfmt::skip]
fn camera_input(state: &mut EditorState, vp: (f32, f32), mouse: (f32, f32)) {
    let speed = 420.0 * get_frame_time();
    let (mut dx, mut dy) = (0.0_f32, 0.0_f32);
    if state.focus == TriggerField::None {
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) { dx -= speed; }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) { dx += speed; }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) { dy -= speed; }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) { dy += speed; }
    }
    if dx != 0.0 || dy != 0.0 { state.camera.pan_iso(dx, dy); }
    if is_mouse_button_down(MouseButton::Middle) {
        if let Some(last) = state.drag_anchor { let zoom = state.camera.zoom; state.camera.pan_iso(-(mouse.0 - last.0) / zoom, -(mouse.1 - last.1) / zoom); }
        state.drag_anchor = Some(mouse);
    } else { state.drag_anchor = None; }
    let wheel = mouse_wheel().1;
    if wheel != 0.0 { state.camera.zoom_at(mouse, vp, 1.1_f32.powf(wheel)); }
    state.camera.clamp_to_map(&state.map, vp);
}

#[rustfmt::skip]
fn type_into(state: &mut EditorState) {
    let (target, max, digits_only) = match state.focus {
        TriggerField::Seconds => (&mut state.trigger_seconds, 5, true),
        TriggerField::Text => (&mut state.trigger_text, 120, false),
        TriggerField::None => return,
    };
    while let Some(c) = get_char_pressed() {
        if !digits_only || c.is_ascii_digit() { append_printable(target, c, max); }
    }
    if is_key_pressed(KeyCode::Backspace) { pop_char(target); }
}

#[rustfmt::skip]
fn map_left_click(state: &mut EditorState, tile: Tile) {
    state.selected = Some(tile);
    match state.mode {
        EditorMode::Terrain => {
            paint_brush(&mut state.map, tile, 0, state.terrain, None);
            state.minimap_dirty = true;
            state.status = Some(format!("Painted {} at {},{}", terrain_name(state.terrain), tile.x, tile.y));
        }
        EditorMode::Elevation => {
            elevation_brush(&mut state.map, tile, ELEVATION_BRUSH, if state.elevation_raise { 1 } else { -1 });
            state.minimap_dirty = true;
        }
        EditorMode::Objects => state.place_object(tile),
        EditorMode::Players | EditorMode::Triggers => {}
    }
}

#[rustfmt::skip]
fn panel_click(state: &mut EditorState, p: Rect, mouse: (f32, f32)) {
    let hit = |rect: Rect| point_in_rect(rect, mouse);
    match state.mode {
        EditorMode::Terrain => {
            for (i, &terrain) in Terrain::ALL.iter().enumerate() { if hit(palette_row(p, i)) { state.terrain = terrain; } }
        }
        EditorMode::Elevation => {
            if hit(elev_button(p, 0)) { state.elevation_raise = true; }
            if hit(elev_button(p, 1)) { state.elevation_raise = false; }
        }
        EditorMode::Objects => {
            for (i, &kind) in KINDS.iter().enumerate() {
                if hit(kind_tab(p, i)) && state.object_kind != kind { state.object_kind = kind; state.object_index = 0; }
            }
            let keys = state.object_keys();
            if keys.is_empty() { return; }
            let count = keys.len();
            state.object_index %= count;
            let (prev, next) = object_arrows(p);
            if hit(prev) { state.object_index = (state.object_index + count - 1) % count; return; }
            if hit(next) { state.object_index = (state.object_index + 1) % count; return; }
            let start = key_window_start(state.object_index, count);
            for row in 0..OBJECT_LIST_ROWS { if start + row < count && hit(key_list_row(p, row)) { state.object_index = start + row; } }
        }
        EditorMode::Players => {
            let arrows = player_arrows(p);
            if hit(arrows[0]) { state.object_player = prev_owner(state.object_player); }
            if hit(arrows[1]) { state.object_player = next_owner(state.object_player); }
            if hit(arrows[2]) { state.player_id = (state.player_id + 7) % 8; }
            if hit(arrows[3]) { state.player_id = (state.player_id + 1) % 8; }
        }
        EditorMode::Triggers => {
            let (seconds, text) = (trigger_seconds_rect(p), trigger_text_rect(p));
            if hit(seconds) { state.focus = if state.focus == TriggerField::Seconds { TriggerField::None } else { TriggerField::Seconds }; return; }
            if hit(text) { state.focus = if state.focus == TriggerField::Text { TriggerField::None } else { TriggerField::Text }; return; }
            state.focus = TriggerField::None;
            if hit(trigger_kind_rect(p, 0)) { state.trigger_kind = TriggerKind::Message; }
            if hit(trigger_kind_rect(p, 1)) { state.trigger_kind = TriggerKind::Timer; }
            if hit(trigger_add_rect(p)) {
                let trigger = make_trigger(state.trigger_kind, &state.trigger_seconds, &state.trigger_text);
                state.status = Some(format!("Added trigger: {}", trigger_summary(&trigger))); state.scenario.trigger.push(trigger);
            }
        }
    }
}

#[rustfmt::skip]
fn next_owner(player: u8) -> u8 { match player { 255 => 0, 0..=6 => player + 1, _ => 255 } }
#[rustfmt::skip]
fn prev_owner(player: u8) -> u8 { match player { 255 => 7, 0 => 255, n if n <= 7 => n - 1, _ => 7 } }
#[rustfmt::skip]
fn player_color(player: u8) -> Color { PLAYER_COLORS.get(usize::from(player)).copied().unwrap_or(NATURE_COLOR) }

#[rustfmt::skip]
fn draw_tab(rect: Rect, label: &str, active: bool, mouse: (f32, f32)) {
    let hover = point_in_rect(rect, mouse);
    let (bg, border, text) = if active { (PRIMARY_BG_HOVER, ACCENT, ACCENT) }
        else if hover { (PANEL_HOVER, BORDER_HOVER, TEXT) } else { (PANEL, BORDER, TEXT) };
    fill_rect(rect, bg); stroke_rect(rect, if active { 2.0 } else { 1.0 }, border);
    draw_text_centered(label, rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0, 17, text);
}

#[rustfmt::skip]
fn draw_toolbar(state: &EditorState, layout: &Layout, mouse: (f32, f32)) {
    fill_rect(layout.bar, PANEL);
    draw_line(0.0, BAR_H, layout.bar.2, BAR_H, 1.0, BORDER);
    for (i, &mode) in MODES.iter().enumerate() { draw_tab(layout.tabs[i], TAB_LABELS[i], state.mode == mode, mouse); }
    draw_button(layout.save, "Save", mouse, ButtonKind::Normal); draw_button(layout.load, "Load", mouse, ButtonKind::Normal);
    draw_button(layout.test, "Test Play", mouse, ButtonKind::Primary); draw_button(layout.back, "Back", mouse, ButtonKind::Normal);
}

#[rustfmt::skip]
fn draw_terrain_panel(state: &EditorState, p: Rect, mouse: (f32, f32)) {
    draw_label("Terrain palette", p.0 + 10.0, p.1 + 22.0, ACCENT);
    for (i, &terrain) in Terrain::ALL.iter().enumerate() {
        let rect = palette_row(p, i);
        let (selected, hover) = (state.terrain == terrain, point_in_rect(rect, mouse));
        fill_rect(rect, if selected || hover { PANEL_HOVER } else { ROW_COLOR });
        stroke_rect(rect, if selected { 2.0 } else { 1.0 }, if selected { ACCENT } else if hover { BORDER_HOVER } else { BORDER });
        let swatch = (rect.0 + 8.0, rect.1 + 6.0, 28.0, 16.0);
        fill_rect(swatch, crate::iso::terrain_color(terrain)); stroke_rect(swatch, 1.0, BORDER);
        draw_label(TERRAIN_LABELS[i], rect.0 + 46.0, rect.1 + 20.0, if selected { ACCENT } else { TEXT });
    }
}

#[rustfmt::skip]
fn draw_elevation_panel(state: &EditorState, p: Rect, mouse: (f32, f32)) {
    draw_label("Elevation brush (3x3)", p.0 + 10.0, p.1 + 22.0, ACCENT);
    draw_tab(elev_button(p, 0), "+1  Raise", state.elevation_raise, mouse);
    draw_tab(elev_button(p, 1), "-1  Lower", !state.elevation_raise, mouse);
    draw_label("Click the map to change tile", p.0 + 10.0, p.1 + 142.0, MUTED);
    draw_label("elevation by 1, clamped 0..7.", p.0 + 10.0, p.1 + 162.0, MUTED);
}

#[rustfmt::skip]
fn draw_objects_panel(state: &EditorState, p: Rect, mouse: (f32, f32)) {
    draw_label("Objects", p.0 + 10.0, p.1 + 22.0, ACCENT);
    for (i, &kind) in KINDS.iter().enumerate() { draw_tab(kind_tab(p, i), KIND_LABELS[i], state.object_kind == kind, mouse); }
    let keys = state.object_keys();
    if keys.is_empty() { draw_label("No object data loaded.", p.0 + 10.0, p.1 + 100.0, ERROR); return; }
    let index = state.object_index % keys.len();
    let (prev, next) = object_arrows(p);
    draw_button(prev, "<", mouse, ButtonKind::Normal); draw_button(next, ">", mouse, ButtonKind::Normal);
    let box_rect = object_key_box(p);
    fill_rect(box_rect, FIELD_COLOR); stroke_rect(box_rect, 1.0, BORDER);
    let shown = clip_ellipsis(&keys[index], box_rect.2 - 12.0, LABEL_FONT);
    draw_text_centered(&shown, box_rect.0 + box_rect.2 / 2.0, box_rect.1 + box_rect.3 / 2.0, LABEL_FONT, ACCENT);
    let start = key_window_start(index, keys.len());
    for row in 0..OBJECT_LIST_ROWS {
        let Some(key) = keys.get(start + row) else { break; };
        let (rect, selected) = (key_list_row(p, row), start + row == index);
        if selected || point_in_rect(rect, mouse) { fill_rect(rect, PANEL_HOVER); stroke_rect(rect, 1.0, if selected { ACCENT } else { BORDER_HOVER }); }
        let text = clip_ellipsis(&format!("{}. {key}", start + row + 1), rect.2 - 12.0, LABEL_FONT);
        draw_label(&text, rect.0 + 6.0, rect.1 + 19.0, if selected { ACCENT } else { TEXT });
    }
}

#[rustfmt::skip]
fn draw_cycle_row(left: Rect, right: Rect, value: &str, nature: bool, mouse: (f32, f32)) {
    draw_button(left, "<", mouse, ButtonKind::Normal); draw_button(right, ">", mouse, ButtonKind::Normal);
    let box_rect = (left.0 + left.2 + 4.0, left.1, right.0 - left.0 - left.2 - 8.0, left.3);
    fill_rect(box_rect, FIELD_COLOR); stroke_rect(box_rect, 1.0, BORDER);
    let shown = clip_ellipsis(value, box_rect.2 - 8.0, LABEL_FONT);
    draw_text_centered(&shown, box_rect.0 + box_rect.2 / 2.0, box_rect.1 + box_rect.3 / 2.0, LABEL_FONT, if nature { NATURE_COLOR } else { ACCENT });
}

#[rustfmt::skip]
fn draw_players_panel(state: &EditorState, p: Rect, mouse: (f32, f32)) {
    draw_label("Players", p.0 + 10.0, p.1 + 22.0, ACCENT);
    let arrows = player_arrows(p);
    let nature = state.object_player == 255;
    let owner = if nature { "Nature (255)".to_owned() } else { format!("Player {}", state.object_player) };
    draw_label("Object owner", p.0 + 10.0, p.1 + 46.0, MUTED);
    draw_cycle_row(arrows[0], arrows[1], &owner, nature, mouse);
    draw_label("Default player slot", p.0 + 10.0, p.1 + 112.0, MUTED);
    draw_cycle_row(arrows[2], arrows[3], &format!("Slot {}", state.player_id % 8), false, mouse);
    draw_label("New units and buildings take", p.0 + 10.0, p.1 + 180.0, MUTED);
    draw_label("the object owner; nodes stay 255.", p.0 + 10.0, p.1 + 200.0, MUTED);
}

#[rustfmt::skip]
fn draw_triggers_panel(state: &EditorState, p: Rect, mouse: (f32, f32)) {
    let count = state.scenario.trigger.len();
    draw_label(&format!("Triggers ({count})"), p.0 + 10.0, p.1 + 22.0, ACCENT);
    if count == 0 { draw_label("No triggers yet.", p.0 + 10.0, p.1 + 48.0, MUTED); }
    let start = count.saturating_sub(TRIGGER_LIST_ROWS);
    for row in 0..TRIGGER_LIST_ROWS {
        let Some(trigger) = state.scenario.trigger.get(start + row) else { break; };
        let line = clip_ellipsis(&trigger_summary(trigger), p.2 - 20.0, LABEL_FONT);
        draw_label(&line, p.0 + 10.0, trigger_row_y(p, row), TEXT);
    }
    if count > TRIGGER_LIST_ROWS { draw_label(&format!("+{} earlier", count - TRIGGER_LIST_ROWS), p.0 + 10.0, p.1 + 140.0, MUTED); }
    draw_tab(trigger_kind_rect(p, 0), "Message", state.trigger_kind == TriggerKind::Message, mouse);
    draw_tab(trigger_kind_rect(p, 1), "Timer", state.trigger_kind == TriggerKind::Timer, mouse);
    draw_field(trigger_seconds_rect(p), Some("Seconds"), &state.trigger_seconds, "20", state.focus == TriggerField::Seconds);
    draw_field(trigger_text_rect(p), Some("Message text"), &state.trigger_text, "Hold the ford...", state.focus == TriggerField::Text);
    draw_button(trigger_add_rect(p), "Add", mouse, ButtonKind::Primary);
}

#[rustfmt::skip]
fn draw_object_markers(state: &EditorState, vp: (f32, f32)) {
    let zoom = state.camera.zoom.clamp(0.5, 2.0);
    for object in &state.scenario.object {
        let tile = Tile { x: object.tile[0], y: object.tile[1] };
        let (x, y) = state.camera.screen_of(tile_center_iso(tile), vp);
        let color = player_color(object.player);
        if object.kind == "building" {
            let rect = (x - 8.0 * zoom, y - 8.0 * zoom, 16.0 * zoom, 16.0 * zoom);
            fill_rect(rect, color); stroke_rect(rect, 2.0, MARKER_OUTLINE);
        } else {
            let radius = if object.kind == "node" { 7.0 } else { 6.5 } * zoom;
            draw_circle(x, y, radius, color); draw_circle_lines(x, y, radius, 2.0, MARKER_OUTLINE);
            if object.kind == "node" { draw_circle(x, y, 2.5 * zoom, MARKER_OUTLINE); }
        }
    }
}

#[rustfmt::skip]
fn draw_status(state: &EditorState, layout: &Layout, vp: (f32, f32)) {
    let Some(status) = &state.status else { return; };
    let max_w = (layout.minimap.0 - 24.0).max(120.0);
    let failed = status.starts_with("Save failed") || status.starts_with("Load failed") || status.starts_with("Invalid");
    draw_label(&clip_ellipsis(status, max_w, LABEL_FONT), 10.0, vp.1 - 12.0, if failed { ERROR } else { TEXT });
}

#[rustfmt::skip]
fn draw(state: &mut EditorState, layout: &Layout, vp: (f32, f32), mouse: (f32, f32), hover: Option<Tile>) {
    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    crate::render::terrain::draw_world(&state.map, &state.camera, vp, hover, state.selected);
    draw_object_markers(state, vp);
    if state.minimap.is_none() || state.minimap_dirty { state.minimap = Some(Minimap::build(&state.map)); state.minimap_dirty = false; }
    if let Some(minimap) = &state.minimap { minimap.draw(&state.camera, vp); }
    draw_toolbar(state, layout, mouse);
    let p = layout.panel;
    draw_panel(p);
    match state.mode {
        EditorMode::Terrain => draw_terrain_panel(state, p, mouse),
        EditorMode::Elevation => draw_elevation_panel(state, p, mouse),
        EditorMode::Objects => draw_objects_panel(state, p, mouse),
        EditorMode::Players => draw_players_panel(state, p, mouse),
        EditorMode::Triggers => draw_triggers_panel(state, p, mouse),
    }
    draw_status(state, layout, vp);
}
