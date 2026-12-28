//! Hearthfall client binary: window setup, argument parsing and the frame loop.

use std::io::Write;

use hf_client::app::{App, Demo};
use hf_client::assets::{Atlas, load_atlas};
use hf_client::render::minimap::Minimap;
use hf_client::render::terrain;
use hf_data::{BuildingDef, GameData};
use macroquad::prelude::*;

const DEFAULT_WIDTH: i32 = 1280;
const DEFAULT_HEIGHT: i32 = 720;
const DEFAULT_FRAMES: u32 = 30;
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

/// Hand-parsed command line flags.
struct Cli {
    screenshot: Option<String>,
    frames: u32,
    demo: Demo,
    click: Option<(f32, f32)>,
    assets: Option<String>,
    width: i32,
    height: i32,
}

impl Cli {
    /// Reads `std::env::args()`, keeping defaults for missing or invalid values.
    fn parse() -> Self {
        let mut cli = Self {
            screenshot: None,
            frames: DEFAULT_FRAMES,
            demo: Demo::Terrain,
            click: None,
            assets: None,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--screenshot" => {
                    if let Some(path) = args.next() {
                        cli.screenshot = Some(path);
                    }
                }
                "--frames" => {
                    if let Some(frames) = args.next().and_then(|value| value.parse().ok()) {
                        cli.frames = frames;
                    }
                }
                "--demo" => {
                    if let Some(value) = args.next() {
                        cli.demo = Demo::parse(&value);
                    }
                }
                "--assets" => {
                    if let Some(dir) = args.next() {
                        cli.assets = Some(dir);
                    }
                }
                "--click" => {
                    let sx = args.next().and_then(|value| value.parse::<f32>().ok());
                    let sy = args.next().and_then(|value| value.parse::<f32>().ok());
                    if let (Some(sx), Some(sy)) = (sx, sy)
                        && sx.is_finite()
                        && sy.is_finite()
                    {
                        cli.click = Some((sx, sy));
                    }
                }
                "--size" => {
                    if let Some(value) = args.next()
                        && let Some((width, height)) = parse_size(&value)
                    {
                        cli.width = width;
                        cli.height = height;
                    }
                }
                _ => {}
            }
        }
        cli
    }
}

/// Parses `WxH` into positive window dimensions.
fn parse_size(value: &str) -> Option<(i32, i32)> {
    let (w, h) = value.split_once('x').or_else(|| value.split_once('X'))?;
    let w: i32 = w.parse().ok()?;
    let h: i32 = h.parse().ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

/// Picks the assets directory: `--assets`, then `assets` in the cwd, then the repo copy.
fn resolve_assets_dir(argument: Option<&str>) -> String {
    if let Some(dir) = argument {
        return dir.to_owned();
    }
    if std::path::Path::new("assets/sprites/atlas.toml").exists() {
        return "assets".to_owned();
    }
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_owned()
}

fn window_conf() -> Conf {
    let cli = Cli::parse();
    Conf {
        window_title: "Hearthfall".to_owned(),
        window_width: cli.width,
        window_height: cli.height,
        window_resizable: true,
        ..Default::default()
    }
}

/// Draws the two HUD text lines.
fn draw_hud(app: &App, vp: (f32, f32)) {
    let top = format!(
        "FPS {}  tick {}  zoom {:.2}",
        get_fps(),
        app.clock.tick,
        app.camera.zoom
    );
    draw_text(&top, 8.0, 20.0, 20.0, WHITE);

    if let Some(tile) = app.hover.or(app.selected)
        && let Some(terrain) = app.map.terrain(tile)
    {
        let line = format!("tile {},{}  {:?}", tile.x, tile.y, terrain);
        draw_text(&line, 8.0, vp.1 - 10.0, 20.0, WHITE);
    }
}

/// Prints one line for every frame key the sprite demo needs but the atlas lacks.
fn report_missing_frames(atlas: &Atlas, data: &GameData) {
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
fn draw_sprites(atlas: &Atlas, data: &GameData, vp: (f32, f32)) {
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

#[macroquad::main(window_conf)]
async fn main() {
    let cli = Cli::parse();
    let assets_dir = resolve_assets_dir(cli.assets.as_deref());
    let mut app = App::new(cli.demo);
    let minimap = Minimap::build(&app.map);
    let sprite_demo = cli.demo == Demo::Sprites;
    let sprite_sheet = if sprite_demo {
        let atlas = match load_atlas(&assets_dir).await {
            Ok(atlas) => atlas,
            Err(error) => {
                eprintln!("failed to load atlas: {error}");
                std::process::exit(1);
            }
        };
        let data = match hf_data::load_default() {
            Ok(data) => data,
            Err(error) => {
                eprintln!("failed to load game data: {error}");
                std::process::exit(1);
            }
        };
        report_missing_frames(&atlas, &data);
        Some((atlas, data))
    } else {
        None
    };
    let screenshot = cli.screenshot.as_deref();
    let mut frame: u32 = 0;

    loop {
        let vp = (screen_width(), screen_height());
        clear_background(Color::new(0.06, 0.07, 0.09, 1.0));

        // A screenshot must not depend on where the X server happens to leave the pointer.
        if screenshot.is_none() && !sprite_demo {
            app.handle_input(vp);
        }
        if frame == 0
            && let Some((sx, sy)) = cli.click
        {
            let tile = app.camera.tile_under((sx, sy), vp);
            app.selected = Some(tile);
            app.hover = Some(tile);
            println!("click screen ({sx},{sy}) -> tile ({},{})", tile.x, tile.y);
        }

        let ticks = app.clock.advance((get_frame_time() * 1000.0) as u32);
        let _ = ticks;

        if let Some((atlas, data)) = &sprite_sheet {
            draw_sprites(atlas, data, vp);
        } else {
            terrain::draw_world(&app.map, &app.camera, vp, app.hover, app.selected);
            minimap.draw(&app.camera, vp);
            draw_hud(&app, vp);
        }

        if let Some(path) = screenshot
            && frame + 1 >= cli.frames.max(1)
        {
            let image = get_screen_data();
            image.export_png(path);
            println!(
                "screenshot written: {} ({}x{})",
                path, image.width, image.height
            );
            let _ = std::io::stdout().flush();
            std::process::exit(0);
        }

        next_frame().await;
        frame += 1;
    }
}
