//! Hearthfall client binary: window setup, headless network modes and the frame loop.

use std::path::PathBuf;

use hf_client::app::{App, Demo};
use hf_client::assets::load_atlas;
use hf_client::audio::Audio;
use hf_client::cli::{Cli, Headless, resolve_assets_dir, window_conf};
use hf_client::frontend::Frontend;
mod hud_debug;
mod main_glue;
use hf_client::net_ui;
use hf_client::placement;
use hf_client::render::entities::{UnitFrame, draw_units};
use hf_client::render::fog;
use hf_client::render::minimap::Minimap;
use hf_client::render::objects;
use hf_client::render::terrain;
use hf_client::scenario_flow::{ScenarioScreens, exit_match};
use hf_client::screens::replays;
use hf_client::sheet;
use hf_client::ui::command_panel;
use hf_client::ui::hud;
use hud_debug::{draw_debug_hud, load_sprite_demo};
use macroquad::prelude::*;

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
        Some(Headless::Skirmish) => std::process::exit(hf_client::cli::run_skirmish(&cli)),
        None => {}
    }
    macroquad::Window::from_config(window_conf(cli.width, cli.height), amain(cli));
}

async fn amain(cli: Cli) {
    let assets_dir = resolve_assets_dir(cli.assets.as_deref());
    let mut frontend = Frontend::new();
    frontend.set_seed_override(cli.seed_given.then_some(cli.map_seed));
    if cli.demo_given && cli.demo == Demo::Options {
        frontend.open_options();
    }
    let mut flow = ScenarioScreens::new(cli.demo_given.then_some(cli.demo));
    let mut app: Option<App> = if cli.demo_given {
        match cli.demo {
            Demo::Editor | Demo::Campaign | Demo::Options => None,
            Demo::Replay => Some(App::from_replays(None)),
            demo => Some(App::new_with_options(
                demo,
                &cli.map_name,
                cli.map_players,
                cli.map_seed,
                cli.map_size,
            )),
        }
    } else {
        None
    };
    if let Some(path) = cli.replay.clone() {
        app = Some(App::from_replays(Some(PathBuf::from(path))));
        flow.clear_for_replay();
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
    let mut audio = Audio::load(&assets_dir).await;
    let mut settings_sync = main_glue::SettingsSync::new(&frontend.settings, &mut audio);
    let screenshot = cli.screenshot.as_deref();
    let mut frame: u32 = 0;
    let mut events = Vec::new();
    let mut chat_input = String::new();
    let mut chat_focused = false;
    loop {
        let vp = (screen_width(), screen_height());
        clear_background(Color::new(0.06, 0.07, 0.09, 1.0));
        settings_sync.update(&frontend, &mut audio, app.as_mut());
        if app.is_none() {
            if flow.active() {
                if let Some(built) = flow.draw(vp) {
                    minimap = Some(Minimap::build(&built.map));
                    app = Some(built);
                }
            } else {
                if let Some(new_app) = frontend.frame(vp) {
                    minimap = Some(Minimap::build(&new_app.map));
                    app = Some(new_app);
                    flow.clear_origin();
                    chat_input.clear();
                    chat_focused = false;
                }
                if app.is_none()
                    && let Some(launch) = frontend.take_launch()
                {
                    flow.open_menu_launch(launch);
                }
            }
        }
        let mut replay_back = false;
        let mut leave_match = false;
        let mut leave_scenario = false;
        if let Some(app) = app.as_mut() {
            if screenshot.is_none()
                && flow.escape_leaves_scenario(
                    app.placement.def.is_some(),
                    is_key_pressed(KeyCode::Escape),
                )
            {
                leave_scenario = true;
            }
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
                audio.play_for_event(event);
            }
            if let Some(session) = app.session.as_ref() {
                let world = session.world();
                let me = session.local_player();
                let hit_me = events
                    .iter()
                    .any(|event| app.alerts.event_hits_player(event, world, me));
                app.alerts.set_tick(world.tick);
                if hit_me {
                    audio.play("alert_attack");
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
                                palette: app.palette(),
                            },
                        );
                    }
                    if let Some(minimap) = minimap.as_ref() {
                        minimap.draw_world(world, me, &app.camera, vp);
                    }
                    hud::draw_hud_scaled(world, me, &app.selection, &app.settings);
                }
            } else if let Some(state) = app.replay_ui.as_ref() {
                let _ = state;
            } else if app.postgame.is_some() {
                if let Some(label) = flow.scenario_back_label() {
                    let mission = flow.campaign_mission();
                    if screenshot.is_none() {
                        if app.scenario_postgame_frame(vp, label, mission.as_deref()) {
                            leave_scenario = true;
                        }
                    } else if let Some(data) = app.postgame.as_ref() {
                        hf_client::screens::postgame::draw_labeled(
                            data,
                            Some(mouse_position()),
                            label,
                        );
                    }
                } else {
                    if let Some(data) = app.postgame.as_ref() {
                        data.draw(Some(mouse_position()));
                    }
                    if screenshot.is_none()
                        && is_mouse_button_pressed(MouseButton::Left)
                        && hf_client::screens::common::point_in_rect(
                            hf_client::screens::postgame::back_rect(vp),
                            mouse_position(),
                        )
                    {
                        leave_match = true;
                    }
                }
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
                            palette: app.palette(),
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
                    hud::draw_hud_scaled(
                        session.world(),
                        session.local_player(),
                        &app.selection,
                        &app.settings,
                    );
                    app.queue_panel.draw_scaled(
                        session.world(),
                        session.local_player(),
                        vp,
                        hf_client::settings::scaled(1.0, &app.settings),
                    );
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
                        command_panel::draw_and_input_scaled(
                            session.world(),
                            &session.world().data,
                            session.local_player(),
                            &app.selection,
                            selected_building,
                            &app.hotkeys,
                            vp,
                            &app.settings,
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
                app.draw_messages(vp);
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
            flow.record_completion(app);
            main_glue::maybe_screenshot(screenshot, frame, cli.frames, Some(app));
        }
        main_glue::update_music(&mut audio, &assets_dir, app.is_some() || flow.active());
        let show_fps = app.as_ref().map_or(frontend.settings.show_fps, |active| {
            active.settings.show_fps
        });
        main_glue::draw_fps(show_fps, vp);
        if exit_match(replay_back, leave_match, leave_scenario) {
            app = None;
            minimap = None;
            flow.finish_scenario_exit(leave_scenario);
        }
        if app.is_none() {
            main_glue::maybe_screenshot(screenshot, frame, cli.frames, None);
        }
        next_frame().await;
        frame += 1;
    }
}
