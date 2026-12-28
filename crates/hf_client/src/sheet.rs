//! `--demo sprites`: one row of unit idle frames and the building frames,
//! drawn straight from the loaded atlas to verify the generated asset sheet.

use hf_data::{BuildingDef, GameData};
use macroquad::prelude::*;

use crate::assets::Atlas;

/// Width of one unit cell at scale 2 (a 32x48 frame drawn at 64x96).
const UNIT_CELL_W: f32 = 64.0;
/// Height of one unit row including room for a two-line id label.
const UNIT_ROW_H: f32 = 124.0;
/// Margin kept clear around the sprite sheet.
const SHEET_MARGIN: f32 = 16.0;
/// Unit frames are drawn at double size.
const UNIT_SCALE: f32 = 2.0;
/// Building frames are drawn at half size.
const BUILDING_SCALE: f32 = 0.5;
/// Font size of the unit id labels.
const LABEL_SIZE: u16 = 10;

/// Prints one line for every frame key the sprite demo needs but the atlas lacks.
pub fn report_missing_frames(atlas: &Atlas, data: &GameData) {
    for unit in data.units() {
        let key = format!("unit/{}/idle/0/0", unit.key);
        if atlas.frame(&key).is_none() {
            println!("missing frame: {key}");
        }
    }
    for building in data.buildings() {
        let key = format!("building/{}/2/0", building.key);
        if atlas.frame(&key).is_none() {
            println!("missing frame: {key}");
        }
    }
}

/// Draws a magenta placeholder for a frame the atlas does not contain.
fn draw_placeholder(cx: f32, cy: f32, w: f32, h: f32) {
    let x = cx - w / 2.0;
    let y = cy - h / 2.0;
    draw_rectangle(x, y, w, h, MAGENTA);
    draw_rectangle_lines(x, y, w, h, 2.0, WHITE);
}

/// Draws a unit id in small white text, splitting it at `_` when it is too wide.
fn draw_unit_label(key: &str, centre_x: f32, top: f32) {
    let font = f32::from(LABEL_SIZE);
    let baseline = top + 48.0 + 48.0 + 12.0;
    let text_width = measure_text(key, None, LABEL_SIZE, 1.0).width;
    if text_width <= UNIT_CELL_W - 2.0 {
        draw_text(key, centre_x - text_width / 2.0, baseline, font, WHITE);
        return;
    }
    if let Some((first, rest)) = key.split_once('_') {
        let first_line = format!("{first}_");
        let first_width = measure_text(&first_line, None, LABEL_SIZE, 1.0).width;
        draw_text(
            &first_line,
            centre_x - first_width / 2.0,
            baseline,
            font,
            WHITE,
        );
        let rest_width = measure_text(rest, None, LABEL_SIZE, 1.0).width;
        draw_text(
            rest,
            centre_x - rest_width / 2.0,
            baseline + f32::from(LABEL_SIZE) + 2.0,
            font,
            WHITE,
        );
    } else {
        draw_text(key, centre_x - text_width / 2.0, baseline, font, WHITE);
    }
}

/// Scaled size of one building frame.
fn building_frame_size(building: &BuildingDef) -> (f32, f32) {
    let span = f32::from(building.w) + f32::from(building.h);
    (
        span * 32.0 * BUILDING_SCALE,
        (span * 16.0 + 32.0) * BUILDING_SCALE,
    )
}

/// Draws all unit idle frames (wrapped rows) and the building stage-2 frames.
pub fn draw_sprites(atlas: &Atlas, data: &GameData, vp: (f32, f32)) {
    draw_text(
        format!("atlas frames: {}", atlas.len()),
        16.0,
        34.0,
        28.0,
        WHITE,
    );

    let columns = (((vp.0 - 2.0 * SHEET_MARGIN) / UNIT_CELL_W).floor() as usize).clamp(1, 19);
    let sheet_width = columns as f32 * UNIT_CELL_W;
    let start_x = ((vp.0 - sheet_width) / 2.0).max(SHEET_MARGIN);
    let top = 48.0;

    for (index, unit) in data.units().enumerate() {
        let row = index / columns;
        let column = index % columns;
        let cx = start_x + column as f32 * UNIT_CELL_W + UNIT_CELL_W / 2.0;
        let row_top = top + row as f32 * UNIT_ROW_H;
        let cy = row_top + 48.0;
        let key = format!("unit/{}/idle/0/0", unit.key);
        if atlas.frame(&key).is_some() {
            atlas.draw(&key, cx, cy, UNIT_SCALE, WHITE);
        } else {
            draw_placeholder(cx, cy, 32.0 * UNIT_SCALE, 48.0 * UNIT_SCALE);
        }
        draw_unit_label(&unit.key, cx, row_top);
    }

    let unit_rows = data.unit_count().div_ceil(columns);
    let minimum_top = top + unit_rows as f32 * UNIT_ROW_H + 20.0;
    draw_buildings(atlas, data, vp, minimum_top);
}

/// Draws all 25 building frames in wrapped rows anchored near the bottom of the screen.
fn draw_buildings(atlas: &Atlas, data: &GameData, vp: (f32, f32), minimum_top: f32) {
    let buildings: Vec<&BuildingDef> = data.buildings().collect();
    let max_width = (vp.0 - 2.0 * SHEET_MARGIN).max(UNIT_CELL_W);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut row_width = 0.0;
    for (index, building) in buildings.iter().enumerate() {
        let (width, _) = building_frame_size(building);
        if !row.is_empty() && row_width + width > max_width {
            rows.push(std::mem::take(&mut row));
            row_width = 0.0;
        }
        row_width += width;
        row.push(index);
    }
    if !row.is_empty() {
        rows.push(row);
    }

    let row_heights: Vec<f32> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|&index| building_frame_size(buildings[index]).1)
                .fold(0.0, f32::max)
        })
        .collect();
    let gap = 12.0;
    let sheet_height: f32 =
        row_heights.iter().sum::<f32>() + gap * rows.len().saturating_sub(1) as f32;
    let mut y = (vp.1 - 12.0 - sheet_height).max(minimum_top);

    for (row, row_height) in rows.iter().zip(row_heights) {
        let width: f32 = row
            .iter()
            .map(|&index| building_frame_size(buildings[index]).0)
            .sum();
        let mut x = ((vp.0 - width) / 2.0).max(SHEET_MARGIN);
        for &index in row {
            let building = buildings[index];
            let (frame_width, _) = building_frame_size(building);
            let cx = x + frame_width / 2.0;
            let cy = y + row_height / 2.0;
            let key = format!("building/{}/2/0", building.key);
            if atlas.frame(&key).is_some() {
                atlas.draw(&key, cx, cy, BUILDING_SCALE, WHITE);
            } else {
                draw_placeholder(cx, cy, frame_width, row_height);
            }
            x += frame_width;
        }
        y += row_height + gap;
    }
}
