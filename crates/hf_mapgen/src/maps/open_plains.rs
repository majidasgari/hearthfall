//! Open Plains: grass with a few dirt patches, gentle hills and scattered woods.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement::{self, land_passable, place_cluster, place_relics};

const ELEV_SALT: u64 = 0x0A11_0001;
const DIRT_SALT: u64 = 0xD17A_0001;
const TREE_SALT: u64 = 0x7EE5_0001;
const START_CLEAR: i32 = 14;
const TREE_MIN_DIST: i32 = 17;

fn cheb(a: Tile, b: Tile) -> i32 {
    i32::from(a.x)
        .abs_diff(i32::from(b.x))
        .max(i32::from(a.y).abs_diff(i32::from(b.y))) as i32
}

/// Deterministic pseudo-random map position clear of every start pad.
fn pick_spot(size: u16, seed: u64, salt: u64, centers: &[Tile], min_dist: i32) -> Option<Tile> {
    let side = i32::from(size);
    let span = (side - 12).max(1);
    for attempt in 0..96i32 {
        let hx = hash2(seed ^ salt, attempt, 17);
        let hy = hash2(seed ^ salt, attempt, 29);
        let x = 6 + (hx % span as u32) as i32;
        let y = 6 + (hy % span as u32) as i32;
        let t = Tile {
            x: x as u16,
            y: y as u16,
        };
        if centers.iter().all(|&c| cheb(t, c) > min_dist) {
            return Some(t);
        }
    }
    None
}

fn set_elevation(map: &mut Map, seed: u64) {
    let w = map.width();
    let h = map.height();
    for y in 0..h {
        for x in 0..w {
            let t = Tile { x, y };
            let v = fbm(seed ^ ELEV_SALT, i32::from(x), i32::from(y), 44, 2);
            map.set_elevation(t, (v * 3 / 1001) as u8);
        }
    }
}

/// Reverts any terrain inside the Chebyshev start pads back to Grass.
fn clear_start_pads(map: &mut Map, centers: &[Tile]) {
    for &c in centers {
        let cx = i32::from(c.x);
        let cy = i32::from(c.y);
        for dy in -START_CLEAR..=START_CLEAR {
            for dx in -START_CLEAR..=START_CLEAR {
                if let Some(t) = placement::tile_at(map, cx + dx, cy + dy)
                    && map.terrain(t) == Some(Terrain::Dirt)
                {
                    map.set_terrain(t, Terrain::Grass);
                }
            }
        }
    }
}

fn scatter_forests(
    map: &Map,
    size: u16,
    seed: u64,
    centers: &[Tile],
    blocked: &mut [bool],
) -> Vec<(&'static str, Tile)> {
    let w = usize::from(map.width());
    let mut out = Vec::new();
    let area = usize::from(size) * usize::from(size);
    let clusters = 14 + area / 14_000;
    for i in 0..clusters as u64 {
        let salt = TREE_SALT ^ (0x9E37_79B9_u64.wrapping_mul(i + 1));
        let Some(center) = pick_spot(size, seed, salt, centers, TREE_MIN_DIST + 2) else {
            continue;
        };
        let r = 2 + (hash2(seed ^ salt, i as i32, 71) % 2) as i32;
        let cx = i32::from(center.x);
        let cy = i32::from(center.y);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                if hash2(seed ^ salt, dx, dy) % 100 >= 60 {
                    continue;
                }
                let Some(t) = placement::tile_at(map, cx + dx, cy + dy) else {
                    continue;
                };
                let idx = usize::from(t.y) * w + usize::from(t.x);
                if blocked[idx] {
                    continue;
                }
                if !matches!(map.terrain(t), Some(Terrain::Grass | Terrain::Dirt)) {
                    continue;
                }
                if centers.iter().any(|&c| cheb(t, c) < TREE_MIN_DIST) {
                    continue;
                }
                blocked[idx] = true;
                out.push(("tree", t));
            }
        }
    }
    out
}

/// Generates the Open Plains map recipe.
pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    set_elevation(&mut map, seed);

    for i in 0..8u64 {
        let salt = DIRT_SALT ^ (0x517C_C1B7_u64.wrapping_mul(i + 1));
        let Some(c) = pick_spot(size, seed, salt, &centers, START_CLEAR + 3) else {
            continue;
        };
        let r = 4 + (hash2(seed ^ salt, i as i32, 3) % 5) as i32;
        place_cluster(&mut map, c, r, Terrain::Dirt, seed ^ salt);
    }
    clear_start_pads(&mut map, &centers);
    for &c in &centers {
        placement::ensure_land(&mut map, c, START_CLEAR, Terrain::Grass);
    }

    let starts = placement::populate_valid_starts(&map, seed, &centers);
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
    let extra_nodes = scatter_forests(&map, size, seed, &centers, &mut blocked);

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
