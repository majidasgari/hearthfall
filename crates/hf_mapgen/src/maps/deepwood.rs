//! Deepwood: dense forest, small start clearings and a few dirt paths.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement::{self, land_passable, place_relics, populate_valid_starts, scatter_line};

const ELEV_SALT: u64 = 0x0A11_0002;
const PATH_SALT: u64 = 0x0D17_0002;
const TREE_SALT: u64 = 0x7EE5_0002;
const START_PAD: i32 = 14;
const CLEARING_RADIUS: i32 = 17;
const TREE_MIN_DIST: i32 = 18;
/// fbm(28, 3) averages ~530; >650 keeps dense woods without flooding the map.
const TREE_THRESHOLD: u32 = 650;

fn cheb(a: Tile, b: Tile) -> i32 {
    i32::from(a.x)
        .abs_diff(i32::from(b.x))
        .max(i32::from(a.y).abs_diff(i32::from(b.y))) as i32
}

fn set_elevation(map: &mut Map, seed: u64) {
    let w = map.width();
    let h = map.height();
    for y in 0..h {
        for x in 0..w {
            let t = Tile { x, y };
            let v = fbm(seed ^ ELEV_SALT, i32::from(x), i32::from(y), 40, 2);
            map.set_elevation(t, (v * 3 / 1001) as u8);
        }
    }
}

fn carve_paths(map: &mut Map, seed: u64, centers: &[Tile]) {
    let mid = Tile {
        x: map.width() / 2,
        y: map.height() / 2,
    };
    let n = centers.len();
    for (i, &c) in centers.iter().enumerate() {
        let salt = PATH_SALT ^ (0x9E37_79B9_u64.wrapping_mul(i as u64 + 1));
        scatter_line(map, mid, c, Terrain::Dirt, seed ^ salt);
    }
    if n >= 2 {
        for (i, &c) in centers.iter().enumerate() {
            let next = centers[(i + 1) % n];
            let salt = PATH_SALT
                ^ 0xA5A5_5A5A
                ^ (hash2(seed, i as i32, 5) as u64).wrapping_mul(0x1000_0001);
            scatter_line(map, c, next, Terrain::Dirt, seed ^ salt);
        }
    }
}

fn forest_nodes(
    map: &Map,
    seed: u64,
    centers: &[Tile],
    blocked: &[bool],
) -> Vec<(&'static str, Tile)> {
    let w = map.width();
    let h = map.height();
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let t = Tile { x, y };
            let idx = usize::from(y) * usize::from(w) + usize::from(x);
            if blocked[idx] || map.terrain(t) != Some(Terrain::Grass) {
                continue;
            }
            if centers.iter().any(|&c| cheb(t, c) <= TREE_MIN_DIST) {
                continue;
            }
            if fbm(seed ^ TREE_SALT, i32::from(x), i32::from(y), 28, 3) > TREE_THRESHOLD {
                out.push(("tree", t));
            }
        }
    }
    out
}

/// Generates the Deepwood map recipe.
pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    set_elevation(&mut map, seed);
    carve_paths(&mut map, seed, &centers);

    for &c in &centers {
        placement::carve_area(&mut map, c, CLEARING_RADIUS, Terrain::Grass);
        placement::ensure_land(&mut map, c, START_PAD, Terrain::Grass);
    }

    let starts = populate_valid_starts(&map, seed, &centers);
    let relics = place_relics(&map, seed, &starts, None);

    let w = usize::from(map.width());
    let h = usize::from(map.height());
    let mut blocked = vec![false; w * h];
    for area in &starts {
        for &(_, t) in &area.nodes {
            blocked[usize::from(t.y) * w + usize::from(t.x)] = true;
        }
    }
    for &t in &relics {
        blocked[usize::from(t.y) * w + usize::from(t.x)] = true;
    }
    let extra_nodes = forest_nodes(&map, seed, &centers, &blocked);

    debug_assert!(
        relics
            .iter()
            .all(|&t| map.terrain(t).is_some_and(land_passable))
    );
    GeneratedMap {
        map,
        starts,
        relics,
        extra_nodes,
    }
}
