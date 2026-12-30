//! Demo setup: scripted match and pathing worlds, spawns and camera framing.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Map, World};

use crate::camera::Camera;
use crate::demo_map::{Demo, build_map, choke_map, economy_map};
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
/// Camera centre of the economy demo, between the hall and the fields.
const ECONOMY_FOCUS: Pos = Pos::new(16_000, 13_000);
/// Camera zoom of the economy demo so hall, fields and their gathering spots fit.
const ECONOMY_ZOOM: f32 = 0.8;
/// Top-left tile where the build demo scripts a barracks.
pub const BUILD_BARRACKS_TILE: Tile = Tile { x: 16, y: 14 };
/// Top-left tile where the build demo scripts a cottage.
pub const BUILD_COTTAGE_TILE: Tile = Tile { x: 12, y: 18 };
/// Camera centre of the build demo, between the hall and the scripted sites.
const BUILD_FOCUS: Pos = Pos::new(15_000, 15_500);
/// Camera zoom of the build demo so hall, barracks and cottage all fit.
const BUILD_ZOOM: f32 = 1.0;
/// Camera centre of the tech demo, between its hall and support buildings.
const TECH_FOCUS: Pos = Pos::new(16_000, 18_000);
/// Camera zoom of the tech demo so hall, granary, sawpit and barracks fit.
const TECH_ZOOM: f32 = 1.0;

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
        Demo::Economy => {
            let (x, y) = pos_to_iso(ECONOMY_FOCUS.x, ECONOMY_FOCUS.y);
            Camera {
                x,
                y,
                zoom: ECONOMY_ZOOM,
            }
        }
        Demo::Build => {
            let (x, y) = pos_to_iso(BUILD_FOCUS.x, BUILD_FOCUS.y);
            Camera {
                x,
                y,
                zoom: BUILD_ZOOM,
            }
        }
        Demo::Tech => {
            let (x, y) = pos_to_iso(TECH_FOCUS.x, TECH_FOCUS.y);
            Camera {
                x,
                y,
                zoom: TECH_ZOOM,
            }
        }
        Demo::Qol => {
            let (x, y) = pos_to_iso(15_000, 13_000);
            Camera { x, y, zoom: 1.0 }
        }
        Demo::Fog => {
            let (x, y) = pos_to_iso(FOG_FOCUS_X, FOG_FOCUS_Y);
            Camera {
                x,
                y,
                zoom: FOG_ZOOM,
            }
        }
        Demo::Siege => crate::app_siege::siege_camera(),
        Demo::Naval => crate::app_naval::naval_camera(),
        Demo::Support => crate::app_support::support_camera(),
        Demo::Factions => crate::app_faction::faction_camera(),
        Demo::Maps => {
            let mut camera = Camera::new(0.0, 0.0);
            camera.focus_tile(Tile {
                x: map.width() / 2,
                y: map.height() / 2,
            });
            camera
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

/// Camera centre of the fog demo, between the hall and the watchtower.
const FOG_FOCUS_X: i32 = 17_000;
const FOG_FOCUS_Y: i32 = 17_000;
/// Camera zoom of the fog demo so the hall side and the tower both fit.
const FOG_ZOOM: f32 = 1.2;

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

/// The `--demo economy` world plus its scripted gather orders.
pub struct EconomySetup {
    pub session: LocalSession,
    pub settler_ids: Vec<EntityId>,
    pub settler_spawns: Vec<Pos>,
    /// `(units, target)` pairs, in script order.
    pub gather_orders: Vec<(Vec<EntityId>, EntityId)>,
}

/// Spawns the `--demo economy` world for player 0: a hall, granary and sawpit around
/// the start, berry bushes, trees, gold and stone nearby, two field buildings and
/// twelve settlers around the hall.
pub fn economy_setup() -> EconomySetup {
    const BUILDINGS: [(&str, u16, u16); 3] =
        [("hall", 10, 10), ("granary", 16, 12), ("sawpit", 10, 18)];
    const SETTLER_TILES: [(u16, u16); 12] = [
        (9, 14),
        (10, 14),
        (11, 14),
        (12, 14),
        (13, 14),
        (14, 14),
        (9, 13),
        (9, 12),
        (9, 11),
        (9, 10),
        (9, 9),
        (10, 9),
    ];

    let owner = PlayerId(0);
    let mut world = World::new(11);
    world.map = economy_map();
    for (key, x, y) in BUILDINGS {
        if let Some(def) = world.data.building_key(key) {
            world.spawn_building(def, owner, Tile { x, y });
        }
    }
    let bushes = spawn_nodes(&mut world, "berry_bush", &[(14, 7), (15, 6), (13, 8)]);
    let trees = spawn_nodes(&mut world, "tree", &[(6, 11), (6, 14)]);
    let gold = spawn_nodes(&mut world, "gold", &[(17, 7)]);
    let stone = spawn_nodes(&mut world, "stone", &[(16, 17)]);
    let fields: Vec<EntityId> = world
        .data
        .building_key("field")
        .map(|def| {
            [(20u16, 10u16), (24, 10)]
                .into_iter()
                .filter_map(|(x, y)| world.spawn_building(def, owner, Tile { x, y }))
                .collect()
        })
        .unwrap_or_default();

    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    if let Some(def) = world.data.unit_key("settler") {
        for (x, y) in SETTLER_TILES {
            let pos = Pos::tile_center(Tile { x, y });
            if let Some(id) = world.spawn_unit(def, owner, pos) {
                settler_ids.push(id);
                settler_spawns.push(pos);
            }
        }
    }

    let groups = [
        (0..4, bushes.first().copied()),
        (4..7, fields.first().copied()),
        (7..9, trees.first().copied()),
        (9..11, gold.first().copied()),
        (11..12, stone.first().copied()),
    ];
    let mut orders = Vec::new();
    for (range, target) in groups {
        let (Some(units), Some(target)) =
            (settler_ids.get(range).map(|units| units.to_vec()), target)
        else {
            continue;
        };
        orders.push((units, target));
    }
    let session = LocalSession::new(Game::from_world(world), owner);
    EconomySetup {
        session,
        settler_ids,
        settler_spawns,
        gather_orders: orders,
    }
}

/// The `--demo build` world: a hall and six settlers near tile (12, 12).
pub struct BuildSetup {
    pub session: LocalSession,
    pub settler_ids: Vec<EntityId>,
    pub settler_spawns: Vec<Pos>,
    /// The player's hall, used for scripted training.
    pub hall: Option<EntityId>,
}

/// Spawns the `--demo build` world for player 0 on the 48x48 build map.
pub fn build_setup() -> BuildSetup {
    const HALL_TILE: (u16, u16) = (12, 12);
    const SETTLER_TILES: [(u16, u16); 6] =
        [(13, 16), (14, 16), (15, 16), (13, 17), (14, 17), (15, 17)];

    let owner = PlayerId(0);
    let mut world = World::new(13);
    world.map = build_map();
    let hall = world.data.building_key("hall").and_then(|def| {
        world.spawn_building(
            def,
            owner,
            Tile {
                x: HALL_TILE.0,
                y: HALL_TILE.1,
            },
        )
    });

    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    if let Some(def) = world.data.unit_key("settler") {
        for (x, y) in SETTLER_TILES {
            let pos = Pos::tile_center(Tile { x, y });
            if let Some(id) = world.spawn_unit(def, owner, pos) {
                settler_ids.push(id);
                settler_spawns.push(pos);
            }
        }
    }
    let session = LocalSession::new(Game::from_world(world), owner);
    BuildSetup {
        session,
        settler_ids,
        settler_spawns,
        hall,
    }
}

/// The `--demo tech` world: hall, granary, sawpit, barracks and six settlers
/// with a large stockpile for research.
pub struct TechSetup {
    pub session: LocalSession,
    pub settler_ids: Vec<EntityId>,
    pub settler_spawns: Vec<Pos>,
    /// The player's hall, used for scripted research.
    pub hall: Option<EntityId>,
}

/// Spawns the `--demo tech` world for player 0 on the 48x48 build map.
pub fn tech_setup() -> TechSetup {
    const BUILDINGS: [(&str, u16, u16); 4] = [
        ("hall", 12, 12),
        ("granary", 18, 12),
        ("sawpit", 12, 20),
        ("barracks", 18, 20),
    ];
    const SETTLER_TILES: [(u16, u16); 6] =
        [(14, 17), (15, 17), (16, 17), (14, 18), (15, 18), (16, 18)];

    let owner = PlayerId(0);
    let mut world = World::new(17);
    world.map = build_map();
    world.players[0].resources = [3_000_000; 4];
    let mut hall = None;
    for (key, x, y) in BUILDINGS {
        if let Some(def) = world.data.building_key(key)
            && let Some(id) = world.spawn_building(def, owner, Tile { x, y })
            && key == "hall"
        {
            hall = Some(id);
        }
    }
    let mut settler_ids = Vec::new();
    let mut settler_spawns = Vec::new();
    if let Some(def) = world.data.unit_key("settler") {
        for (x, y) in SETTLER_TILES {
            let pos = Pos::tile_center(Tile { x, y });
            if let Some(id) = world.spawn_unit(def, owner, pos) {
                settler_ids.push(id);
                settler_spawns.push(pos);
            }
        }
    }
    let session = LocalSession::new(Game::from_world(world), owner);
    TechSetup {
        session,
        settler_ids,
        settler_spawns,
        hall,
    }
}

/// Spawns `key` resource nodes on `tiles`, returning the ids that spawned.
fn spawn_nodes(world: &mut World, key: &str, tiles: &[(u16, u16)]) -> Vec<EntityId> {
    let Some(def) = world.data.node_key(key) else {
        return Vec::new();
    };
    tiles
        .iter()
        .filter_map(|&(x, y)| world.spawn_resource(def, Tile { x, y }))
        .collect()
}
