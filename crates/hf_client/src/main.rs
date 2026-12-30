//! Hearthfall client binary: window setup, headless network modes and the frame loop.

use std::io::Write;
use std::path::PathBuf;

use hf_client::app::{App, Demo};
use hf_client::assets::load_atlas;
use hf_client::audio::load_sounds;
use hf_client::cli::{Cli, Headless, resolve_assets_dir, window_conf};
use hf_client::frontend::Frontend;
use hf_client::net_ui;
use hf_client::placement;
use hf_client::render::entities::{UnitFrame, draw_units};
use hf_client::render::fog;
use hf_client::render::minimap::Minimap;
use hf_client::render::objects;
use hf_client::render::terrain;
use hf_client::screens::replays;
use hf_client::sheet;
use hf_client::ui::command_panel;
use hf_client::ui::hud;
use macroquad::prelude::*;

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
    let mut next_line = offset + 68.0;
    if app.desync.is_some() {
        draw_text(
            "DESYNC — see logs/desync_*.txt",
            8.0,
            next_line,
            20.0,
            Color::new(1.0, 0.35, 0.3, 1.0),
        );
        next_line += 24.0;
    } else if let Some(session) = app.session.as_ref()
        && let Some(net) = session.as_net()
        && let hf_net::NetStatus::Waiting(slot) = net.status()
    {
        draw_text(
            format!("WAITING for slot {slot} to submit its turn"),
            8.0,
            next_line,
            20.0,
            Color::new(1.0, 0.8, 0.3, 1.0),
        );
        next_line += 24.0;
    }
    draw_text(
        "WASD/arrows pan  wheel zoom  middle-drag pan  H home",
        8.0,
        next_line,
        20.0,
        WHITE,
    );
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

fn main() {
    let cli = Cli::parse();
    match cli.headless.clone() {
        Some(Headless::DemoNet) => std::process::exit(hf_client::net_play::run_demo_net()),
        Some(Headless::Host(port)) => {
            std::process::exit(hf_client::net_smoke::run_net_host(port));
        }
        Some(Headless::Connect(addr)) => {
            std::process::exit(hf_client::net_smoke::run_net_connect(&addr));
        }
        None => {}
    }
    macroquad::Window::from_config(window_conf(cli.width, cli.height), amain(cli));
}

async fn amain(cli: Cli) {
    let assets_dir = resolve_assets_dir(cli.assets.as_deref());
    let mut frontend = Frontend::new();
    let mut app: Option<App> = if cli.demo_given {
        let built = if cli.demo == Demo::Replay {
            App::from_replays(None)
        } else {
            App::new_with_options(
                cli.demo,
                &cli.map_name,
                cli.map_players,
                cli.map_seed,
                cli.map_size,
            )
        };
        Some(built)
    } else {
        None
    };
    if let Some(path) = cli.replay.clone() {
        app = Some(App::from_replays(Some(PathBuf::from(path))));
    }
    if let Some(app) = app.as_ref()
        && cli.screenshot.is_none()
        && let Some(line) = app.summary()
    {
        println!("{line}");
    }
    let mut minimap = app.as_ref().map(|app| Minimap::build(&app.map));
    let sprite_demo = cli.demo_given && cli.demo == Demo::Sprites;
    let sprite_sheet = if sprite_demo {
        Some(load_sprite_demo(&assets_dir).await)
    } else {
        None
    };
    let atlas = if sprite_demo {
        None
    } else {
        match load_atlas(&assets_dir).await {
            Ok(atlas) => Some(atlas),
            Err(error) => {
                eprintln!("failed to load atlas: {error}");
                None
            }
        }
    };
    let sounds = load_sounds(&assets_dir).await;
    let screenshot = cli.screenshot.as_deref();
    let mut frame: u32 = 0;
    let mut events = Vec::new();
    let mut chat_input = String::new();
    let mut chat_focused = false;
    loop {
        let vp = (screen_width(), screen_height());
        clear_background(Color::new(0.06, 0.07, 0.09, 1.0));
        if app.is_none()
            && let Some(new_app) = frontend.frame(vp)
        {
            minimap = Some(Minimap::build(&new_app.map));
            app = Some(new_app);
            chat_input.clear();
            chat_focused = false;
        }
        let mut replay_back = false;
        let mut leave_match = false;
        if let Some(app) = app.as_mut() {
            net_ui::handle_chat_input(app, &mut chat_input, &mut chat_focused);
            // A screenshot must not depend on where the X server happens to leave the pointer.
            if app.postgame.is_none() && screenshot.is_none() && !sprite_demo && !chat_focused {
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
            let ticks = if app.paused {
                0
            } else {
                app.clock.advance(dt_ms)
            };
            app.view.anim_ms = app.view.anim_ms.wrapping_add(dt_ms);
            if let Some(state) = app.replay_ui.as_mut()
                && let Some(pb) = state.playback.as_mut()
            {
                pb.advance_ms(dt_ms);
            }
            app.sync_replay_map();
            events.clear();
            if app.postgame.is_none() {
                for _ in 0..ticks {
                    app.sim_tick(&mut events);
                }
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
            if app
                .replay_ui
                .as_ref()
                .is_some_and(|state| state.playback.is_some())
            {
                if let Some(pb) = app
                    .replay_ui
                    .as_ref()
                    .and_then(|state| state.playback.as_ref())
                {
                    let world = &pb.world;
                    let me = hf_core::PlayerId(pb.viewed_player);
                    terrain::draw_world(&world.map, &app.camera, vp, None, None);
                    if let Some(atlas) = &atlas {
                        fog::draw_fog(world, me, &app.camera, vp);
                        objects::draw_objects(world, me, atlas, &app.camera, vp, false);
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
                                reveal_all: false,
                                selected_building: None,
                            },
                        );
                    }
                    if let Some(minimap) = minimap.as_ref() {
                        minimap.draw_world(world, me, &app.camera, vp);
                    }
                    hud::draw_hud(world, me, &app.selection);
                }
            } else if let Some(state) = app.replay_ui.as_ref() {
                let _ = state;
            } else if let Some(data) = app.postgame.as_ref() {
                data.draw(Some(mouse_position()));
            } else if let Some((atlas, data)) = &sprite_sheet {
                sheet::draw_sprites(atlas, data, vp);
            } else {
                terrain::draw_world(&app.map, &app.camera, vp, app.hover, app.selected);
                if let Some(atlas) = &atlas
                    && let Some(session) = app.session.as_ref()
                {
                    let world = session.world();
                    let me = session.local_player();
                    if app.demo == Demo::Fog {
                        fog::draw_fog(world, me, &app.camera, vp);
                    }
                    objects::draw_objects(
                        world,
                        me,
                        atlas,
                        &app.camera,
                        vp,
                        app.demo == Demo::Maps,
                    );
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
                            reveal_all: app.demo == Demo::Maps,
                            selected_building: app.selected_building,
                        },
                    );
                }
                app.draw_drag_rect();
                if let Some(minimap) = minimap.as_ref() {
                    match app.session.as_ref() {
                        Some(session) if app.demo == Demo::Fog => {
                            minimap.draw_world(
                                session.world(),
                                session.local_player(),
                                &app.camera,
                                vp,
                            );
                        }
                        _ => minimap.draw(&app.camera, vp),
                    }
                    let ping_tick = app
                        .session
                        .as_ref()
                        .map_or(app.clock.tick, |session| session.world().tick);
                    let pings = app.pings.active(ping_tick);
                    minimap.draw_pings(&pings);
                }
                app.alerts.draw(&app.camera, vp);
                if let Some(session) = app.session.as_ref() {
                    hud::draw_hud(session.world(), session.local_player(), &app.selection);
                    app.queue_panel
                        .draw(session.world(), session.local_player(), vp);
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
                            &app.hotkeys,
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
                net_ui::draw_chat(app, vp, &chat_input, chat_focused);
                draw_debug_hud(app, vp, top);
            }
            if app.replay_ui.is_some()
                && let Some(state) = app.replay_ui.as_mut()
                && replays::draw_and_input(state, vp) == replays::ReplayAction::Back
            {
                replay_back = true;
            }
            if app.paused && app.replay_ui.is_none() && app.postgame.is_none() {
                leave_match |= app.pause_frame(vp);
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
        }
        if replay_back || leave_match {
            app = None;
            minimap = None;
        }
        next_frame().await;
        frame += 1;
    }
}
