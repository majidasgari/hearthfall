//! Bottom-left command grid: build buttons, hotkeys and tooltips.

use hf_core::{DefId, EntityId, PlayerId};
use hf_data::{BuildingDef, Cost, GameData};
use hf_sim::World;
use macroquad::prelude::{
    Color,
    KeyCode::{self, A, E, I, O, P, Q, R, T, U, W, Y},
    MouseButton, WHITE, draw_rectangle, draw_rectangle_lines, draw_text, is_key_pressed,
    is_mouse_button_pressed, measure_text, mouse_position,
};

use crate::selection::Selection;

/// Width and height of one command button in pixels.
pub const BUTTON_SIZE: f32 = 56.0;
/// Gap between neighbouring buttons in pixels.
pub const BUTTON_GAP: f32 = 8.0;
/// Distance of the grid from the left and bottom viewport edges in pixels.
pub const GRID_MARGIN: f32 = 12.0;
/// Number of button columns in the grid.
pub const GRID_COLUMNS: usize = 5;
/// Number of button rows in the grid.
pub const GRID_ROWS: usize = 3;
/// Number of command slots used (the grid has 15, only 11 are filled).
pub const BUTTON_COUNT: usize = 11;

/// Button origin stride, top HUD bar height and border width in pixels.
const BUTTON_STRIDE: f32 = BUTTON_SIZE + BUTTON_GAP;
const TOP_BAR_HEIGHT: f32 = 36.0;
const BORDER_THICKNESS: f32 = 2.0;
/// Font sizes of the button initial, hotkey, tooltip name and tooltip cost.
const LABEL_FONT_SIZE: u16 = 28;
const HOTKEY_FONT_SIZE: u16 = 14;
const TOOLTIP_NAME_SIZE: u16 = 18;
const TOOLTIP_COST_SIZE: u16 = 15;
/// Tooltip padding, line gap, screen margin, cursor offset and hotkey insets.
const TOOLTIP_PAD_X: f32 = 8.0;
const TOOLTIP_PAD_Y: f32 = 6.0;
const TOOLTIP_LINE_GAP: f32 = 2.0;
const TOOLTIP_MARGIN: f32 = 4.0;
const TOOLTIP_OFFSET: f32 = 12.0;
const HOTKEY_INSET: f32 = 5.0;
const HOTKEY_BASELINE: f32 = 16.0;

// Dark panel palette: idle/hovered buttons, their borders, labels and tooltip.
const BUTTON_BACKGROUND: Color = Color::new(0.10, 0.11, 0.15, 0.92);
const BUTTON_BACKGROUND_HOVER: Color = Color::new(0.20, 0.22, 0.28, 0.96);
const BUTTON_BORDER: Color = Color::new(0.38, 0.42, 0.50, 0.95);
const BUTTON_BORDER_HOVER: Color = Color::new(0.80, 0.82, 0.88, 0.98);
const LABEL_COLOR: Color = Color::new(0.95, 0.96, 0.98, 1.0);
const HOTKEY_COLOR: Color = Color::new(0.75, 0.80, 0.88, 1.0);
const TOOLTIP_BACKGROUND: Color = Color::new(0.05, 0.06, 0.08, 0.94);
const TOOLTIP_BORDER: Color = Color::new(0.45, 0.48, 0.55, 0.95);

/// Hotkey labels and keys for the 11 buttons, in button order.
const HOTKEY_LABELS: [&str; BUTTON_COUNT] = ["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "A"];
const HOTKEYS: [KeyCode; BUTTON_COUNT] = [Q, W, E, R, T, Y, U, I, O, P, A];

/// Rectangle `(x, y, w, h)` of command button `index`, if the slot is used.
///
/// The grid starts 12 px from the left and bottom edges of `vp`; row 0 is the
/// bottom row, column 0 the leftmost column, and neighbours are 8 px apart.
pub fn button_rect(index: usize, vp: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
    if index >= BUTTON_COUNT {
        return None;
    }
    let column = index % GRID_COLUMNS;
    let row = index / GRID_COLUMNS;
    let x = GRID_MARGIN + column as f32 * BUTTON_STRIDE;
    let y = vp.1 - GRID_MARGIN - BUTTON_SIZE - row as f32 * BUTTON_STRIDE;
    Some((x, y, BUTTON_SIZE, BUTTON_SIZE))
}

/// Index of the command-panel button under `mouse`, if any.
pub fn button_at(mouse: (f32, f32), vp: (f32, f32)) -> Option<usize> {
    for index in 0..BUTTON_COUNT {
        let (x, y, width, height) = button_rect(index, vp)?;
        if (x..x + width).contains(&mouse.0) && (y..y + height).contains(&mouse.1) {
            return Some(index);
        }
    }
    None
}

/// True when the command grid applies to the current selection.
///
/// The selection must be non-empty and every id must resolve to a live unit
/// owned by `player` whose unit definition has the `build` special.
pub fn panel_applies(world: &World, player: PlayerId, selection: &Selection) -> bool {
    !selection.units.is_empty()
        && selection
            .units
            .iter()
            .all(|&id| is_own_builder(world, player, id))
}

/// True when `id` is a live own build-capable unit.
fn is_own_builder(world: &World, player: PlayerId, id: EntityId) -> bool {
    world.entities.get(id).is_some_and(|entity| {
        entity.owner == player
            && entity.hp > 0
            && entity.unit.is_some()
            && world
                .data
                .unit(entity.def)
                .is_some_and(|def| def.special.iter().any(|special| special == "build"))
    })
}

/// The first 11 Era-I buildings in loaded (`buildings.toml`) order.
fn era_one_buildings(data: &GameData) -> Vec<&BuildingDef> {
    data.buildings()
        .filter(|building| building.era == 1)
        .take(BUTTON_COUNT)
        .collect()
}

/// Formats `cost` as `"<amount> <resource>"` pairs for non-zero components.
fn cost_label(cost: &Cost) -> String {
    [
        (cost.food, "food"),
        (cost.timber, "timber"),
        (cost.gold, "gold"),
        (cost.stone, "stone"),
    ]
    .into_iter()
    .filter(|(amount, _)| *amount != 0)
    .map(|(amount, name)| format!("{} {}", amount / 1000, name))
    .collect::<Vec<_>>()
    .join(" ")
}

/// First character of `name` (empty when the name is empty).
fn initial(name: &str) -> String {
    name.chars().next().map(String::from).unwrap_or_default()
}

/// Draws the command grid and returns the building chosen this frame.
///
/// Returns `None` when the grid does not apply to the selection. A left click
/// on a button or a matching hotkey returns that building's definition once
/// per press; the caller starts placement and exits the panel.
pub fn draw_and_input(
    world: &World,
    data: &GameData,
    player: PlayerId,
    selection: &Selection,
    vp: (f32, f32),
) -> Option<DefId> {
    if !panel_applies(world, player, selection) {
        return None;
    }
    let buildings = era_one_buildings(data);
    let mouse = mouse_position();
    let hovered = button_at(mouse, vp).filter(|&index| index < buildings.len());
    let target = hovered.and_then(|index| buildings.get(index));

    for (index, building) in buildings.iter().enumerate() {
        if let Some(rect) = button_rect(index, vp) {
            draw_button(rect, building, hovered == Some(index), index);
        }
    }
    if let Some(building) = target {
        draw_tooltip(building, mouse, vp);
    }
    if is_mouse_button_pressed(MouseButton::Left)
        && let Some(building) = target
    {
        return Some(building.def_id);
    }
    for (building, key) in buildings.iter().zip(HOTKEYS.iter()) {
        if is_key_pressed(*key) {
            return Some(building.def_id);
        }
    }
    None
}

/// Draws one button: background, border, building initial and hotkey.
fn draw_button(rect: (f32, f32, f32, f32), building: &BuildingDef, hovered: bool, index: usize) {
    let (x, y, width, height) = rect;
    let (background, border) = if hovered {
        (BUTTON_BACKGROUND_HOVER, BUTTON_BORDER_HOVER)
    } else {
        (BUTTON_BACKGROUND, BUTTON_BORDER)
    };
    draw_rectangle(x, y, width, height, background);
    draw_rectangle_lines(x, y, width, height, BORDER_THICKNESS, border);
    let initial = initial(&building.name);
    draw_text_centered(
        &initial,
        x + width / 2.0,
        y + height / 2.0,
        LABEL_FONT_SIZE,
        LABEL_COLOR,
    );
    if let Some(hotkey) = HOTKEY_LABELS.get(index) {
        draw_text(
            hotkey,
            x + HOTKEY_INSET,
            y + HOTKEY_BASELINE,
            f32::from(HOTKEY_FONT_SIZE),
            HOTKEY_COLOR,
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

/// Draws the name/cost tooltip near the cursor, clamped on screen.
fn draw_tooltip(building: &BuildingDef, mouse: (f32, f32), vp: (f32, f32)) {
    let cost = cost_label(&building.cost);
    let name_w = measure_text(&building.name, None, TOOLTIP_NAME_SIZE, 1.0).width;
    let cost_w = measure_text(&cost, None, TOOLTIP_COST_SIZE, 1.0).width;
    let width = name_w.max(cost_w) + TOOLTIP_PAD_X * 2.0;
    let name_h = f32::from(TOOLTIP_NAME_SIZE);
    let cost_h = f32::from(TOOLTIP_COST_SIZE);
    let extra = if cost.is_empty() {
        0.0
    } else {
        TOOLTIP_LINE_GAP + cost_h
    };
    let height = name_h + extra + TOOLTIP_PAD_Y * 2.0;
    let max_x = (vp.0 - TOOLTIP_MARGIN - width).max(TOOLTIP_MARGIN);
    let min_y = TOP_BAR_HEIGHT + TOOLTIP_MARGIN;
    let max_y = (vp.1 - TOOLTIP_MARGIN - height).max(min_y);
    let x = (mouse.0 + TOOLTIP_OFFSET).clamp(TOOLTIP_MARGIN, max_x);
    let y = (mouse.1 - height - TOOLTIP_OFFSET).clamp(min_y, max_y);

    draw_rectangle(x, y, width, height, TOOLTIP_BACKGROUND);
    draw_rectangle_lines(x, y, width, height, BORDER_THICKNESS, TOOLTIP_BORDER);
    let name_y = y + TOOLTIP_PAD_Y + name_h;
    let text_x = x + TOOLTIP_PAD_X;
    draw_text(&building.name, text_x, name_y, name_h, WHITE);
    if !cost.is_empty() {
        draw_text(
            &cost,
            text_x,
            name_y + TOOLTIP_LINE_GAP + cost_h,
            cost_h,
            WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{EntityId, PlayerId, Pos, Tile};
    use hf_data::Cost;
    use hf_sim::World;
    use macroquad::prelude::KeyCode;

    use super::{
        BUTTON_COUNT, BUTTON_SIZE, GRID_MARGIN, HOTKEY_LABELS, HOTKEYS, Selection, button_at,
        button_rect, cost_label, era_one_buildings, panel_applies,
    };

    const VIEWPORT: (f32, f32) = (1280.0, 720.0);

    fn spawn_settler(world: &mut World, owner: PlayerId) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler def");
        let pos = Pos::tile_center(Tile { x: 10, y: 10 });
        world.spawn_unit(def, owner, pos).expect("settler spawns")
    }

    fn select(ids: &[EntityId]) -> Selection {
        Selection {
            units: ids.to_vec(),
        }
    }

    #[test]
    fn button_geometry_matches_the_bottom_left_3x5_grid() {
        let vp = VIEWPORT;
        let bottom = vp.1 - GRID_MARGIN - BUTTON_SIZE;
        assert_eq!((BUTTON_COUNT, BUTTON_SIZE, GRID_MARGIN), (11, 56.0, 12.0));
        assert_eq!(button_rect(0, vp), Some((12.0, 652.0, 56.0, 56.0)));
        assert_eq!(button_rect(4, vp).map(|r| r.0), Some(12.0 + 4.0 * 64.0));
        assert_eq!(button_rect(5, vp).map(|r| r.1), Some(bottom - 64.0));
        assert_eq!(button_rect(10, vp).map(|r| r.1), Some(bottom - 128.0));
        assert_eq!(button_rect(11, vp), None, "only 11 of 15 slots are used");
        assert_eq!(button_rect(12, vp), None);
        let small = (800.0, 600.0);
        let row2 = 600.0 - GRID_MARGIN - BUTTON_SIZE - 128.0;
        assert_eq!(button_rect(10, small).map(|r| r.1), Some(row2));

        for index in 0..BUTTON_COUNT {
            let (x, y, w, h) = button_rect(index, vp).expect("slot exists");
            let centre = (x + w / 2.0, y + h / 2.0);
            assert_eq!(button_at(centre, vp), Some(index));
            assert_eq!(
                button_at((x + w, centre.1), vp),
                None,
                "right edge exclusive"
            );
            assert_eq!(
                button_at((centre.0, y - 0.01), vp),
                None,
                "top edge exclusive"
            );
        }
        assert_eq!(button_at((72.0, 680.0), vp), None, "gap between columns");
        assert_eq!(button_at((12.0, 652.0), vp), Some(0));
        assert_eq!(button_at((76.0, 680.0), vp), Some(1));
        let twelfth = (12.0 + 64.0 + 10.0, 524.0 + 10.0);
        assert_eq!(button_at(twelfth, vp), None, "the 12th slot is unused");
    }

    #[test]
    fn panel_applies_only_to_own_live_build_capable_units() {
        let mut world = World::new(7);
        let owner = PlayerId(0);
        let settler = spawn_settler(&mut world, owner);
        let second = spawn_settler(&mut world, owner);
        let levy_def = world.data.unit_key("levy").expect("levy def");
        let levy_pos = Pos::tile_center(Tile { x: 12, y: 10 });
        let levy = world.spawn_unit(levy_def, owner, levy_pos).expect("levy");
        let enemy = spawn_settler(&mut world, PlayerId(1));
        assert!(
            !panel_applies(&world, owner, &select(&[])),
            "empty selection"
        );
        assert!(panel_applies(&world, owner, &select(&[settler])));
        assert!(panel_applies(&world, owner, &select(&[settler, second])));
        assert!(!panel_applies(&world, owner, &select(&[settler, levy])));
        assert!(!panel_applies(&world, owner, &select(&[levy])));
        assert!(!panel_applies(&world, owner, &select(&[settler, enemy])));
        assert!(!panel_applies(&world, PlayerId(1), &select(&[settler])));

        let def = world.data.unit_key("settler").expect("settler def");
        let pos = Pos::tile_center(Tile { x: 14, y: 10 });
        let phantom = world.entities.insert(def, owner, pos, 100);
        assert!(
            !panel_applies(&world, owner, &select(&[phantom])),
            "no unit state"
        );
        assert!(world.entities.remove(second).is_some());
        assert!(
            !panel_applies(&world, owner, &select(&[settler, second])),
            "dead id"
        );

        let goat_def = world.data.node_key("goat").expect("goat def");
        let goat = world
            .spawn_resource(goat_def, Tile { x: 15, y: 10 })
            .expect("goat");
        world.entities.get_mut(goat).expect("goat live").owner = owner;
        assert!(
            !panel_applies(&world, owner, &select(&[goat])),
            "animal not a unit"
        );
        world.entities.get_mut(settler).expect("settler live").unit = None;
        assert!(!panel_applies(&world, owner, &select(&[settler])));
    }

    #[test]
    fn era_one_buildings_hotkeys_and_cost_labels_match_the_data() {
        let world = World::new(7);
        let buildings = era_one_buildings(&world.data);
        let keys: Vec<&str> = buildings.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(
            keys.join(","),
            "hall,cottage,granary,sawpit,quarry_post,field,harbor,barracks,outpost,palisade,timber_gate"
        );
        assert!(buildings.iter().all(|b| b.era == 1));
        assert_eq!(HOTKEY_LABELS.concat(), "QWERTYUIOPA");
        assert_eq!(HOTKEYS.len(), BUTTON_COUNT);
        assert_eq!((HOTKEYS[0], HOTKEYS[10]), (KeyCode::Q, KeyCode::A));

        assert_eq!(cost_label(&Cost::default()), "");
        let timber = Cost {
            timber: 160_000,
            ..Cost::default()
        };
        assert_eq!(cost_label(&timber), "160 timber");
        let hall = Cost {
            timber: 300_000,
            stone: 120_000,
            ..Cost::default()
        };
        assert_eq!(cost_label(&hall), "300 timber 120 stone");
        let mixed = Cost {
            food: 50_000,
            gold: 5_000,
            stone: 4_000,
            ..Cost::default()
        };
        assert_eq!(cost_label(&mixed), "50 food 5 gold 4 stone");
    }
}
