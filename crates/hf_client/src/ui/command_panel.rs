//! Bottom-left command grid: action buttons, hotkeys and tooltips.

use hf_core::{DefId, EntityId};
use hf_data::GameData;
use hf_sim::{BuildingState, PlayerId, Stance, World};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, draw_rectangle, draw_rectangle_lines, draw_text,
    is_mouse_button_pressed, measure_text, mouse_position,
};

use crate::selection::Selection;
use crate::settings::{Settings, scaled};
use crate::ui::command_panel_actions::{self, PanelButton};

/// Width and height of one command button in pixels.
pub const BUTTON_SIZE: f32 = 56.0;
/// Gap between neighbouring buttons in pixels.
pub const BUTTON_GAP: f32 = 8.0;
/// Distance of the grid from the left and bottom viewport edges in pixels.
pub const GRID_MARGIN: f32 = 12.0;
/// Number of button columns in the grid.
pub const GRID_COLUMNS: usize = 5;
/// Number of full grid rows (slots 0..=14); slot 15 starts a fourth row.
pub const GRID_ROWS: usize = 3;
/// Number of command slots: 3 rows of 5 plus slot 15 on row 4.
pub const BUTTON_COUNT: usize = 16;

/// Button origin stride in pixels.
const BUTTON_STRIDE: f32 = BUTTON_SIZE + BUTTON_GAP;
const BORDER_THICKNESS: f32 = 2.0;
/// Font sizes of the centred label and the hotkey letter.
const LABEL_FONT_SIZE: u16 = 28;
const HOTKEY_FONT_SIZE: u16 = 14;
/// Hotkey letter insets inside a button.
const HOTKEY_INSET: f32 = 5.0;
const HOTKEY_BASELINE: f32 = 16.0;

// Dark panel palette: idle/hovered/disabled buttons, borders, labels, hotkeys.
const BUTTON_BACKGROUND: Color = Color::new(0.10, 0.11, 0.15, 0.92);
const BUTTON_BACKGROUND_HOVER: Color = Color::new(0.20, 0.22, 0.28, 0.96);
const BUTTON_BACKGROUND_DISABLED: Color = Color::new(0.07, 0.08, 0.10, 0.75);
const BUTTON_BACKGROUND_DISABLED_HOVER: Color = Color::new(0.13, 0.14, 0.18, 0.82);
const BUTTON_BORDER: Color = Color::new(0.38, 0.42, 0.50, 0.95);
const BUTTON_BORDER_HOVER: Color = Color::new(0.80, 0.82, 0.88, 0.98);
const LABEL_COLOR: Color = Color::new(0.95, 0.96, 0.98, 1.0);
const LABEL_DISABLED_COLOR: Color = Color::new(0.44, 0.47, 0.54, 0.90);
const HOTKEY_COLOR: Color = Color::new(0.75, 0.80, 0.88, 1.0);
const HOTKEY_DISABLED_COLOR: Color = Color::new(0.40, 0.43, 0.50, 0.90);

/// One command-grid action returned to the caller for submission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    Train(DefId),
    Research(DefId),
    CancelQueue(u16),
    SetStance(Stance),
    Stop,
    Build(DefId),
}

/// Hotkey letters for slots 0..15, in slot order.
const HOTKEY_LABELS: [&str; BUTTON_COUNT] = [
    "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "A", "S", "D", "F", "G", "H",
];
#[allow(dead_code)]
const HOTKEYS: [KeyCode; BUTTON_COUNT] = [
    KeyCode::Q,
    KeyCode::W,
    KeyCode::E,
    KeyCode::R,
    KeyCode::T,
    KeyCode::Y,
    KeyCode::U,
    KeyCode::I,
    KeyCode::O,
    KeyCode::P,
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::F,
    KeyCode::G,
    KeyCode::H,
];

/// Rectangle `(x, y, w, h)` of command button `index`, if the slot is used.
///
/// The grid starts 12 px from the left and bottom edges of `vp`; row 0 is the
/// bottom row, column 0 the leftmost column, and neighbours are 8 px apart.
/// Slots 0..=14 fill the 3x5 grid, slot 15 sits on a fourth row below it
/// (column 0) so the 16 hotkeys map one-to-one to the 16 slots.
pub fn button_rect(index: usize, vp: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
    button_rect_scaled(index, vp, 1.0)
}

/// Rectangle of command button `index` at a UI `scale` multiplier.
pub fn button_rect_scaled(
    index: usize,
    vp: (f32, f32),
    scale: f32,
) -> Option<(f32, f32, f32, f32)> {
    if index >= BUTTON_COUNT {
        return None;
    }
    let column = index % GRID_COLUMNS;
    let row = index / GRID_COLUMNS;
    let margin = GRID_MARGIN * scale;
    let size = BUTTON_SIZE * scale;
    let stride = BUTTON_STRIDE * scale;
    let x = margin + column as f32 * stride;
    let y = vp.1 - margin - size - row as f32 * stride;
    Some((x, y, size, size))
}

/// Index of the command-panel button under `mouse`, if any.
pub fn button_at(mouse: (f32, f32), vp: (f32, f32)) -> Option<usize> {
    button_at_scaled(mouse, vp, 1.0)
}

/// Index of the command-panel button under `mouse` at a UI `scale` multiplier.
pub fn button_at_scaled(mouse: (f32, f32), vp: (f32, f32), scale: f32) -> Option<usize> {
    for index in 0..BUTTON_COUNT {
        let (x, y, width, height) = button_rect_scaled(index, vp, scale)?;
        if (x..x + width).contains(&mouse.0) && (y..y + height).contains(&mouse.1) {
            return Some(index);
        }
    }
    None
}

/// True when the command panel applies to the current selection/building.
///
/// Selection units take precedence: a non-empty selection must consist only of
/// live own units with a valid unit definition. With nothing selected, the
/// panel applies to a live own complete building with a valid definition.
pub fn panel_applies(
    world: &World,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
) -> bool {
    if !selection.units.is_empty() {
        return selection
            .units
            .iter()
            .all(|&id| is_live_own_unit(world, player, id));
    }
    building.is_some_and(|id| is_live_own_complete_building(world, player, id))
}

/// True when `id` is a live unit owned by `player` with a valid definition.
fn is_live_own_unit(world: &World, player: PlayerId, id: EntityId) -> bool {
    world.entities.get(id).is_some_and(|entity| {
        entity.owner == player
            && entity.hp > 0
            && entity.unit.is_some()
            && world.data.unit(entity.def).is_some()
    })
}

/// True when `id` is a live, complete, owned building with a valid definition.
fn is_live_own_complete_building(world: &World, player: PlayerId, id: EntityId) -> bool {
    world.entities.get(id).is_some_and(|entity| {
        entity.owner == player
            && entity.hp > 0
            && entity
                .building
                .as_ref()
                .is_some_and(BuildingState::is_complete)
            && world.data.building(entity.def).is_some()
    })
}

/// True when the panel applies and `mouse` is over a currently used slot
/// (enabled or disabled).
pub fn pointer_over(
    world: &World,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
    mouse: (f32, f32),
    vp: (f32, f32),
) -> bool {
    pointer_over_scaled(
        world,
        player,
        selection,
        building,
        mouse,
        vp,
        &Settings::default(),
    )
}

/// Scale-aware variant of [`pointer_over`].
pub fn pointer_over_scaled(
    world: &World,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
    mouse: (f32, f32),
    vp: (f32, f32),
    settings: &Settings,
) -> bool {
    let Some(index) = button_at_scaled(mouse, vp, scaled(1.0, settings)) else {
        return false;
    };
    let buttons =
        command_panel_actions::panel_buttons(world, &world.data, player, selection, building);
    buttons.iter().any(|button| button.slot == index)
}

/// Draws the command grid, returns every enabled action triggered this frame.
///
/// Nothing is drawn and an empty vector is returned when the panel does not
/// apply. A left click on a used button or a matching hotkey emits its action;
/// disabled buttons are dimmed, show their tooltip and emit nothing.
pub fn draw_and_input(
    world: &World,
    data: &GameData,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
    hotkeys: &crate::hotkeys::Hotkeys,
    vp: (f32, f32),
) -> Vec<PanelAction> {
    draw_and_input_scaled(
        world,
        data,
        player,
        selection,
        building,
        hotkeys,
        vp,
        &Settings::default(),
    )
}

/// Scale-aware variant of [`draw_and_input`].
#[allow(clippy::too_many_arguments)]
pub fn draw_and_input_scaled(
    world: &World,
    data: &GameData,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
    hotkeys: &crate::hotkeys::Hotkeys,
    vp: (f32, f32),
    settings: &Settings,
) -> Vec<PanelAction> {
    let buttons = command_panel_actions::panel_buttons(world, data, player, selection, building);
    if buttons.is_empty() {
        return Vec::new();
    }
    let scale = scaled(1.0, settings);
    let mouse = mouse_position();
    let hovered = button_at_scaled(mouse, vp, scale);
    for button in &buttons {
        if let Some(rect) = button_rect_scaled(button.slot, vp, scale) {
            let action = format!("grid_{}", button.slot);
            let label = hotkeys.label(&action);
            let label = label
                .as_deref()
                .or_else(|| HOTKEY_LABELS.get(button.slot).copied());
            draw_button(rect, button, hovered == Some(button.slot), label, scale);
        }
    }
    if let Some(button) = hovered.and_then(|slot| buttons.iter().find(|b| b.slot == slot)) {
        crate::ui::tooltip::draw_tooltip(
            &button.tooltip,
            mouse.0 + 12.0 * scale,
            mouse.1 + 12.0 * scale,
        );
    }

    let mut actions = Vec::new();
    if is_mouse_button_pressed(MouseButton::Left)
        && let Some(button) = hovered.and_then(|slot| buttons.iter().find(|b| b.slot == slot))
        && button.enabled
    {
        actions.push(button.action);
    }
    for button in &buttons {
        let action = format!("grid_{}", button.slot);
        if button.enabled && hotkeys.pressed(&action) {
            actions.push(button.action);
        }
    }
    actions
}

/// Draws one button: background, border, centred label and hotkey letter.
fn draw_button(
    rect: (f32, f32, f32, f32),
    button: &PanelButton,
    hovered: bool,
    hotkey_label: Option<&str>,
    scale: f32,
) {
    let (x, y, width, height) = rect;
    let (background, border) = match (button.enabled, hovered) {
        (true, true) => (BUTTON_BACKGROUND_HOVER, BUTTON_BORDER_HOVER),
        (true, false) => (BUTTON_BACKGROUND, BUTTON_BORDER),
        (false, true) => (BUTTON_BACKGROUND_DISABLED_HOVER, BUTTON_BORDER),
        (false, false) => (BUTTON_BACKGROUND_DISABLED, BUTTON_BORDER),
    };
    draw_rectangle(x, y, width, height, background);
    draw_rectangle_lines(x, y, width, height, BORDER_THICKNESS * scale, border);
    let label_color = if button.enabled {
        LABEL_COLOR
    } else {
        LABEL_DISABLED_COLOR
    };
    let base_label = if button.label.chars().count() > 2 {
        LABEL_FONT_SIZE - 6
    } else {
        LABEL_FONT_SIZE
    };
    let label_size = (base_label as f32 * scale).round().max(1.0) as u16;
    draw_text_centered(
        &button.label,
        x + width / 2.0,
        y + height / 2.0,
        label_size,
        label_color,
    );
    if let Some(hotkey) = hotkey_label {
        let hotkey_color = if button.enabled {
            HOTKEY_COLOR
        } else {
            HOTKEY_DISABLED_COLOR
        };
        draw_text(
            hotkey,
            x + HOTKEY_INSET * scale,
            y + HOTKEY_BASELINE * scale,
            (f32::from(HOTKEY_FONT_SIZE) * scale).round().max(1.0),
            hotkey_color,
        );
    }
}

/// Draws `text` with its visual centre at `(cx, cy)`.
fn draw_text_centered(text: &str, cx: f32, cy: f32, size: u16, color: Color) {
    let dims = measure_text(text, None, size, 1.0);
    let x = cx - dims.width / 2.0;
    let y = cy + dims.offset_y - dims.height / 2.0;
    draw_text(text, x, y, f32::from(size), color);
}

#[cfg(test)]
#[path = "command_panel_tests.rs"]
mod tests;
