//! Hearthfall client binary: window setup, argument parsing and the frame loop.

use std::io::Write;

use hf_client::app::{App, Demo};
use hf_client::render::minimap::Minimap;
use hf_client::render::terrain;
use macroquad::prelude::*;

const DEFAULT_WIDTH: i32 = 1280;
const DEFAULT_HEIGHT: i32 = 720;
const DEFAULT_FRAMES: u32 = 30;

/// Hand-parsed command line flags.
struct Cli {
    screenshot: Option<String>,
    frames: u32,
    demo: Demo,
    click: Option<(f32, f32)>,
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

#[macroquad::main(window_conf)]
async fn main() {
    let cli = Cli::parse();
    let mut app = App::new(cli.demo);
    let minimap = Minimap::build(&app.map);
    let screenshot = cli.screenshot.as_deref();
    let mut frame: u32 = 0;

    loop {
        let vp = (screen_width(), screen_height());
        clear_background(Color::new(0.06, 0.07, 0.09, 1.0));

        // A screenshot must not depend on where the X server happens to leave the pointer.
        if screenshot.is_none() {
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

        terrain::draw_world(&app.map, &app.camera, vp, app.hover, app.selected);
        minimap.draw(&app.camera, vp);
        draw_hud(&app, vp);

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
