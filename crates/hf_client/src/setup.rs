//! Demo setup: scripted match and pathing worlds, spawns and camera framing.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Map, World};

use crate::camera::Camera;
use crate::demo_map::{Demo, choke_map};
use crate::iso::pos_to_iso;

/// First scripted destination of the match demo (position units).
pub const FIRST_MOVE: Pos = Pos::new(25_000, 22_500);
/// Second scripted destination of the match demo (position units).
pub const SECOND_MOVE: Pos = Pos::new(28_500, 26_500);
/// Destination of the 100-settler pathing demo.
pub const PATHING_TARGET: Pos = Pos::new(50_500, 20_500);
/// Position units past the choke wall; units with `pos.x` above it have crossed.
pub const PATHING_CROSS_X: i32 = 31_000;
/// Camera centre of the pathing demo (midpoint between the spawns and the target).
const PATHING_FOCUS: Pos = Pos::new(31_000, 17_000);
/// Camera zoom of the pathing demo so the whole wall and both sides fit on screen.
const PATHING_ZOOM: f32 = 0.5;

/// Camera framing for a demo map, focusing on the scripted action where there is one.
pub fn demo_camera(demo: Demo, map: &Map) -> Camera {
    match demo {
        Demo::Match => {
            let midpoint = Pos::new(
                (FIRST_MOVE.x + SECOND_MOVE.x) / 2,
                (FIRST_MOVE.y + SECOND_MOVE.y) / 2,
            );
            let (x, y) = pos_to_iso(midpoint.x, midpoint.y);
            Camera::new(x, y)
        }
        Demo::Pathing => {
            let (x, y) = pos_to_iso(PATHING_FOCUS.x, PATHING_FOCUS.y);
            Camera {
                x,
                y,
                zoom: PATHING_ZOOM,
            }
        }
        _ => {
            let mut camera = Camera::new(0.0, 0.0);
            camera.focus_tile(Tile {
                x: map.width() / 2,
                y: map.height() / 2,
            });
            camera
        }
    }
}

/// Spawns the scripted match army for player 0 on a deterministic 4-wide grid
/// starting at tile (20, 20): 6 settlers, 4 levy, 2 bowmen, 2 outriders, 1 knight.
pub fn match_setup() -> (Option<LocalSession>, Vec<EntityId>, Vec<Pos>) {
    const ROSTER: [(&str, usize); 5] = [
        ("settler", 6),
        ("levy", 4),
        ("bowman", 2),
        ("outrider", 2),
        ("knight", 1),
    ];
    let mut world = World::new(7);
    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    let mut spawn_count = 0usize;
    for (key, count) in ROSTER {
        let Some(def) = world.data.unit_key(key) else {
            continue;
        };
        for _ in 0..count {
            let x = 20 + (spawn_count % 4) as u16;
            let y = 20 + (spawn_count / 4) as u16;
            let pos = Pos::tile_center(Tile { x, y });
            if let Some(id) = world.spawn_unit(def, PlayerId(0), pos) {
                if key == "settler" {
                    settler_ids.push(id);
                    settler_spawns.push(pos);
                }
                spawn_count += 1;
            }
        }
    }
    let session = LocalSession::new(Game::from_world(world), PlayerId(0));
    (Some(session), settler_ids, settler_spawns)
}

/// Spawns the pathing demo's 100 settlers on a deterministic 10x10 grid starting at
/// tile (6, 8), on the 60x40 choke map, for player 0.
pub fn pathing_setup() -> (Option<LocalSession>, Vec<EntityId>, Vec<Pos>) {
    let mut world = World::new(7);
    world.map = choke_map();
    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    if let Some(def) = world.data.unit_key("settler") {
        for index in 0..100u16 {
            let tile = Tile {
                x: 6 + index % 10,
                y: 8 + index / 10,
            };
            let pos = Pos::tile_center(tile);
            if let Some(id) = world.spawn_unit(def, PlayerId(0), pos) {
                settler_ids.push(id);
                settler_spawns.push(pos);
            }
        }
    }
    let session = LocalSession::new(Game::from_world(world), PlayerId(0));
    (Some(session), settler_ids, settler_spawns)
}
