#![deny(clippy::float_arithmetic)]
//! Hearthfall seeded, integer-only map generator (SPEC 5.10).

pub mod fairness;
pub mod maps;
pub mod noise_int;
pub mod placement;
mod start_set;

use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Map, Terrain, World};

pub const MAP_NAMES: [&str; 8] = [
    "open_plains",
    "deepwood",
    "islands",
    "twin_rivers",
    "great_lake",
    "walled_holds",
    "highlands",
    "coastline",
];
pub const SIZES: [u16; 6] = [120, 144, 168, 200, 220, 240];

/// One player's start: the reserved hall centre and its resource nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartArea {
    pub center: Tile,
    pub nodes: Vec<(&'static str, Tile)>,
}

/// Result of generating a map: terrain, player starts, relics and extra nodes
/// (decorative forests placed by the map recipe).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedMap {
    pub map: Map,
    pub starts: Vec<StartArea>,
    pub relics: Vec<Tile>,
    pub extra_nodes: Vec<(&'static str, Tile)>,
}

/// Generates one map, or `None` on an unknown name, size or player count.
///
/// `players` must be 1..=8. `teams` may be empty (everyone their own team).
pub fn generate(
    name: &str,
    size: u16,
    players: u8,
    seed: u64,
    teams: &[u8],
) -> Option<GeneratedMap> {
    if !MAP_NAMES.contains(&name) || !SIZES.contains(&size) || players == 0 || players > 8 {
        return None;
    }
    maps::build(name, size, players, seed, teams)
}

/// Builds the simulation world for a generated map with the SPEC start set:
/// one hall, three settlers, one outrider per start plus five relics.
pub fn spawn_world(g: &GeneratedMap, seed: u64, players: &[PlayerId]) -> World {
    let mut world = World::new(seed);
    world.map = g.map.clone();
    for area in &g.starts {
        for &(key, tile) in &area.nodes {
            spawn_node(&mut world, key, tile);
        }
    }
    for &(key, tile) in &g.extra_nodes {
        spawn_node(&mut world, key, tile);
    }
    for &tile in &g.relics {
        world.spawn_relic(tile);
    }
    let hall = world.data.building_key("hall");
    for (index, area) in g.starts.iter().enumerate() {
        let Some(&owner) = players.get(index) else {
            break;
        };
        let cx = i32::from(area.center.x);
        let cy = i32::from(area.center.y);
        let top_left = Tile {
            x: (cx - 2).clamp(0, i32::from(world.map.width().saturating_sub(1))) as u16,
            y: (cy - 2).clamp(0, i32::from(world.map.height().saturating_sub(1))) as u16,
        };
        if let Some(def) = hall {
            world.spawn_building(def, owner, top_left);
        }
        let reserved: Vec<Tile> = area.nodes.iter().map(|&(_, t)| t).collect();
        let spots = spawn_spots(&world.map, area.center, &reserved);
        for (spot_index, key) in ["settler", "settler", "settler", "outrider"]
            .iter()
            .enumerate()
        {
            let (Some(def), Some(&tile)) = (world.data.unit_key(key), spots.get(spot_index)) else {
                continue;
            };
            world.spawn_unit(def, owner, Pos::tile_center(tile));
        }
    }
    world
}

fn spawn_node(world: &mut World, key: &str, tile: Tile) {
    if let Some(def) = world.data.node_key(key) {
        world.spawn_resource(def, tile);
    }
}

/// Deterministic free land spots on the ring around a start hall.
fn spawn_spots(map: &Map, center: Tile, reserved: &[Tile]) -> Vec<Tile> {
    const OFFSETS: [(i32, i32); 16] = [
        (3, 0),
        (3, 1),
        (0, 3),
        (-1, 3),
        (-3, 0),
        (-3, -1),
        (0, -3),
        (1, -3),
        (3, 2),
        (2, 3),
        (-3, 2),
        (-2, 3),
        (3, -2),
        (2, -3),
        (-3, -2),
        (-2, -3),
    ];
    let mut spots = Vec::new();
    for &(dx, dy) in &OFFSETS {
        if spots.len() >= 4 {
            break;
        }
        let Some(t) = placement::tile_at(map, i32::from(center.x) + dx, i32::from(center.y) + dy)
        else {
            continue;
        };
        if !map.terrain(t).is_some_and(placement::land_passable) || reserved.contains(&t) {
            continue;
        }
        if spots.contains(&t) {
            continue;
        }
        spots.push(t);
    }
    spots
}

/// Unused terrain alias kept for callers that inspect defaults.
pub fn default_fill() -> Terrain {
    Terrain::Grass
}
