//! `--demo maps` setup: generate a map, spawn its world and frame the camera.

use hf_ai::Game;
use hf_core::{PlayerId, Tile};
use hf_mapgen::fairness;
use hf_net::LocalSession;
use hf_sim::Map;

use crate::camera::Camera;
use crate::client_session::ClientSession;
use crate::iso::pos_to_iso;

/// Generated map, world session and summary line for `--demo maps`.
pub struct MapsSetup {
    pub map: Map,
    pub session: ClientSession,
    pub summary: String,
}

/// Generates `name`/`size`/`players`/`seed`, builds the world and summary.
pub fn maps_setup(
    map_name: &str,
    map_players: u8,
    map_seed: u64,
    map_size: u16,
) -> Option<MapsSetup> {
    let name = if hf_mapgen::MAP_NAMES.contains(&map_name) {
        map_name
    } else {
        "great_lake"
    };
    let size = if hf_mapgen::SIZES.contains(&map_size) {
        map_size
    } else {
        168
    };
    let players = if (1..=8).contains(&map_players) {
        map_players
    } else {
        4
    };
    let g = hf_mapgen::generate(name, size, players, map_seed, &[])?;
    let centers: Vec<Tile> = g.starts.iter().map(|a| a.center).collect();
    let connected = fairness::map_connected(name, &g.map, &centers);
    let ids: Vec<PlayerId> = (0..players).map(PlayerId).collect();
    let world = hf_mapgen::spawn_world(&g, map_seed, &ids);
    let summary = format!(
        "demo maps: {name} {size} starts {} relics {} land_connected {}",
        g.starts.len(),
        g.relics.len(),
        if connected { "yes" } else { "no" }
    );
    Some(MapsSetup {
        map: g.map,
        session: ClientSession::from(LocalSession::new(Game::from_world(world), PlayerId(0))),
        summary,
    })
}

/// Isometric camera that fits the whole map inside a 1280x720 viewport.
pub fn maps_camera(map: &Map) -> Camera {
    let side = f32::from(map.width()) + f32::from(map.height());
    let zoom = (1216.0 / (side * 32.0)).min(684.0 / (side * 16.0));
    let (cx, cy) = pos_to_iso(i32::from(map.width()) * 500, i32::from(map.height()) * 500);
    Camera {
        x: cx,
        y: cy,
        zoom: zoom.max(0.05),
    }
}
