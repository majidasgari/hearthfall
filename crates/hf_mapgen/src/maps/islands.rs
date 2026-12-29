//! Islands map recipe: one seeded Grass/Sand island per player, ringed by
//! Shallows in open DeepWater, plus a small central island holding the relics.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::fbm;
use crate::placement;

/// Integer floor square root of a non-negative value (Newton iteration).
fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Shortest Euclidean distance between any two start centres.
fn nearest_center_distance(centers: &[Tile], side: i32) -> i32 {
    if centers.len() < 2 {
        return side * 2 / 5;
    }
    let mut min_d2 = i64::MAX;
    for i in 0..centers.len() {
        for j in (i + 1)..centers.len() {
            let dx = i64::from(centers[i].x) - i64::from(centers[j].x);
            let dy = i64::from(centers[i].y) - i64::from(centers[j].y);
            min_d2 = min_d2.min(dx * dx + dy * dy);
        }
    }
    isqrt(min_d2) as i32
}

/// Paints one player's island: solid land disk up to `r`, Grass inside a
/// seed-noised radius of `r - 3 ..= r - 1` and Sand on the outer rim, with a
/// two-tile Shallows ring just outside the sand.
fn carve_island(map: &mut Map, center: Tile, r: i32, seed: u64) {
    let cx = i32::from(center.x);
    let cy = i32::from(center.y);
    let outer = r + 2;
    for dy in -outer..=outer {
        for dx in -outer..=outer {
            let d2 = dx * dx + dy * dy;
            if d2 > outer * outer {
                continue;
            }
            let Some(t) = placement::tile_at(map, cx + dx, cy + dy) else {
                continue;
            };
            if d2 <= r * r {
                let noise = fbm(seed ^ 0x00A1_1CE5, i32::from(t.x), i32::from(t.y), 14, 2) as i32;
                let grass_r = r - 3 + noise * 2 / 1000;
                let terrain = if d2 <= grass_r * grass_r {
                    Terrain::Grass
                } else {
                    Terrain::Sand
                };
                map.set_terrain(t, terrain);
            } else if map.terrain(t) == Some(Terrain::DeepWater) {
                map.set_terrain(t, Terrain::Shallows);
            }
        }
    }
}

pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::DeepWater);
    let centers = placement::start_positions(size, players, teams);
    let side = i32::from(size);

    let distance = nearest_center_distance(&centers, side);
    let max_r = (side * 16 / 100).max(14);
    let r = (distance * 4 / 10).clamp(14, max_r);

    for &center in &centers {
        carve_island(&mut map, center, r, seed);
    }

    let mid = Tile {
        x: size / 2,
        y: size / 2,
    };
    let cr = (side / 20).max(6);
    placement::carve_area(&mut map, mid, cr, Terrain::Sand);
    placement::carve_area(&mut map, mid, cr - 2, Terrain::Grass);

    let starts = placement::populate_valid_starts(&map, seed, &centers);
    let relics = placement::place_relics(&map, seed, &starts, Some((mid, cr)));
    GeneratedMap {
        map,
        starts,
        relics,
        extra_nodes: Vec::new(),
    }
}
