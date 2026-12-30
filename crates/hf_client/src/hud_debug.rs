//! Debug HUD text drawn by the client binary.

use hf_client::app::{App, Demo};
use hf_client::assets::load_atlas;
use hf_client::sheet;
use macroquad::prelude::*;

/// Draws the debug lines: FPS, tick/turn/selection, and the hovered tile.
pub fn draw_debug_hud(app: &App, vp: (f32, f32), offset: f32) {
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
pub async fn load_sprite_demo(assets_dir: &str) -> (hf_client::assets::Atlas, hf_data::GameData) {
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
