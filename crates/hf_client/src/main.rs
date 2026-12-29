//! Hearthfall client binary: window setup, argument parsing and the frame loop.

use std::io::Write;

use hf_client::app::{App, Demo};
use hf_client::assets::load_atlas;
use hf_client::audio::load_sounds;
use hf_client::placement;
use hf_client::render::entities::{UnitFrame, draw_units};
use hf_client::render::fog;
use hf_client::render::minimap::Minimap;
use hf_client::render::objects;
use hf_client::render::terrain;
use hf_client::sheet;
use hf_client::ui::command_panel;
use hf_client::ui::hud;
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
    assets: Option<String>,
    width: i32,
    height: i32,
    /// When set, every frame advances the simulation clock by this many ms.
    fixed_dt: Option<u32>,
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
            fixed_dt: None,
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
                "--fixed-dt" => {
                    if let Some(ms) = args.next().and_then(|value| value.parse().ok()) {
                        cli.fixed_dt = Some(ms);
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

/// Draws the debug lines: FPS, tick/turn/selection, and the hovered tile.
fn draw_debug_hud(app: &App, vp: (f32, f32), offset: f32) {
    let fps = format!(
        "FPS {}  tick {}  zoom {:.2}",
        get_fps(),
        app.clock.tick,
        app.camera.zoom
    );
    draw_text(&fps, 8.0, offset + 20.0, 20.0, WHITE);

    let (tick, turn) = match app.session.as_ref() {
        Some(session) => (session.world().tick, session.turn()),
        None => (app.clock.tick, 0),
    };
    let mut status = format!("tick {tick} turn {turn} selected {}", app.selection.len());
    if app.demo == Demo::Pathing {
        status.push_str(&format!(" units across: {}", app.units_across()));
    }
    draw_text(&status, 8.0, offset + 44.0, 20.0, WHITE);

    if let Some(tile) = app.hover.or(app.selected)
        && let Some(terrain) = app.map.terrain(tile)
    {
        let line = format!("tile {},{}  {:?}", tile.x, tile.y, terrain);
        draw_text(&line, 8.0, vp.1 - 10.0, 20.0, WHITE);
    }
}

/// Loads the sprite sheet for the sprites demo (returning the unit data too).
async fn load_sprite_demo(assets_dir: &str) -> (hf_client::assets::Atlas, hf_data::GameData) {
    let atlas = match load_atlas(assets_dir).await {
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
    sheet::report_missing_frames(&atlas, &data);
    (atlas, data)
}

/// Loads the sprite atlas for the session demos, exiting with a message when it is missing.
async fn load_match_atlas(assets_dir: &str) -> hf_client::assets::Atlas {
    match load_atlas(assets_dir).await {
        Ok(atlas) => atlas,
        Err(error) => {
            eprintln!("failed to load atlas: {error}");
            std::process::exit(1);
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let cli = Cli::parse();
    let assets_dir = resolve_assets_dir(cli.assets.as_deref());
    let mut app = App::new(cli.demo);
    let minimap = Minimap::build(&app.map);
    let sprite_demo = cli.demo == Demo::Sprites;
    let session_demo = matches!(
        cli.demo,
        Demo::Match
            | Demo::Pathing
            | Demo::Economy
            | Demo::Build
            | Demo::Tech
            | Demo::Battle
            | Demo::Fog
    );

    let sprite_sheet = if sprite_demo {
        Some(load_sprite_demo(&assets_dir).await)
    } else {
        None
    };
    let atlas = if session_demo {
        Some(load_match_atlas(&assets_dir).await)
    } else {
        None
    };

    let sounds = load_sounds(&assets_dir).await;
    let screenshot = cli.screenshot.as_deref();
    let mut frame: u32 = 0;
    let mut events = Vec::new();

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

        let dt_ms = cli.fixed_dt.unwrap_or((get_frame_time() * 1000.0) as u32);
        let ticks = app.clock.advance(dt_ms);
        app.view.anim_ms = app.view.anim_ms.wrapping_add(dt_ms);
        events.clear();
        for _ in 0..ticks {
            app.sim_tick(&mut events);
        }
        app.positions.set_alpha(app.clock.interp_alpha());

        for event in &events {
            sounds.play_for_event(event);
        }
        if let Some(session) = app.session.as_ref() {
            let world = session.world();
            let me = session.local_player();
            let hit_me = events
                .iter()
                .any(|event| app.alerts.event_hits_player(event, world, me));
            app.alerts.set_tick(world.tick);
            if hit_me {
                sounds.play("alert_attack");
            }
        }

        if let Some((atlas, data)) = &sprite_sheet {
            sheet::draw_sprites(atlas, data, vp);
        } else {
            terrain::draw_world(&app.map, &app.camera, vp, app.hover, app.selected);
            if let Some(atlas) = &atlas
                && let Some(session) = app.session.as_ref()
            {
                let world = session.world();
                let me = session.local_player();
                fog::draw_fog(world, me, &app.camera, vp);
                objects::draw_objects(world, me, atlas, &app.camera, vp);
                app.last_seen.draw(world, me, atlas, &app.camera, vp);
                draw_units(
                    world,
                    &UnitFrame {
                        me,
                        atlas,
                        cam: &app.camera,
                        vp,
                        selection: &app.selection,
                        positions: &app.positions,
                        anim_ms: app.view.anim_ms,
                    },
                );
            }
            app.draw_drag_rect();
            match app.session.as_ref() {
                Some(session) => {
                    minimap.draw_world(session.world(), session.local_player(), &app.camera, vp);
                }
                None => minimap.draw(&app.camera, vp),
            }
            let ping_tick = app
                .session
                .as_ref()
                .map_or(app.clock.tick, |session| session.world().tick);
            let pings = app.pings.active(ping_tick);
            minimap.draw_pings(&pings);
            app.alerts.draw(&app.camera, vp);
            if let Some(session) = app.session.as_ref() {
                hud::draw_hud(session.world(), session.local_player(), &app.selection);
                if let Some(def) = app.placement.def {
                    placement::draw_ghost(
                        session.world(),
                        &session.world().data,
                        def,
                        app.placement.tile,
                        app.placement.valid,
                        &app.camera,
                        vp,
                    );
                }
            }
            let selected_building = app.selected_building;
            let actions = app
                .session
                .as_ref()
                .map(|session| {
                    command_panel::draw_and_input(
                        session.world(),
                        &session.world().data,
                        session.local_player(),
                        &app.selection,
                        selected_building,
                        vp,
                    )
                })
                .unwrap_or_default();
            if screenshot.is_none()
                && let Some(def) = app.apply_panel_actions(actions)
                && app.placement.def.is_none()
            {
                app.placement = placement::Placement::start(def);
            }
            let top = if app.session.is_some() { 36.0 } else { 0.0 };
            draw_debug_hud(&app, vp, top);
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
            if let Some(line) = app.summary() {
                println!("{line}");
            }
            let _ = std::io::stdout().flush();
            std::process::exit(0);
        }

        next_frame().await;
        frame += 1;
    }
}
