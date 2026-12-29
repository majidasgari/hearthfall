//! Great Lake: a large central DeepWater lake with Shallows rim and Sand shore.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement;

/// Chebyshev distance between two tiles.
fn cheb(a: Tile, b: Tile) -> i32 {
    let dx = i32::from(a.x) - i32::from(b.x);
    let dy = i32::from(a.y) - i32::from(b.y);
    dx.abs().max(dy.abs())
}

pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    let side = i32::from(size);
    let cx = side / 2;
    let cy = side / 2;
    let lake = side * 22 / 100;
    let deep_r = (lake - 4).max(0);
    let shore_r = lake + 2;

    for y in 0..side {
        for x in 0..side {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            let terrain = if d2 <= deep_r * deep_r {
                Terrain::DeepWater
            } else if d2 <= lake * lake {
                Terrain::Shallows
            } else if d2 <= shore_r * shore_r {
                Terrain::Sand
            } else {
                Terrain::Grass
            };
            let tile = Tile {
                x: x as u16,
                y: y as u16,
            };
            map.set_terrain(tile, terrain);
            if terrain == Terrain::Grass && fbm(seed ^ 0xA11CE, x, y, 36, 2) > 620 {
                map.set_elevation(tile, 1);
            }
        }
    }

    for &c in &centers {
        placement::ensure_land(&mut map, c, 12, Terrain::Grass);
    }
    let starts = placement::populate_valid_starts(&map, seed, &centers);
    let relics = placement::place_relics(&map, seed, &starts, None);

    let mut extra_nodes: Vec<(&'static str, Tile)> = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let tile = Tile {
                x: x as u16,
                y: y as u16,
            };
            if map.terrain(tile) != Some(Terrain::Grass) {
                continue;
            }
            if centers.iter().any(|&c| cheb(c, tile) < 17) {
                continue;
            }
            if relics.contains(&tile) {
                continue;
            }
            if fbm(seed ^ 0x7EE5, x, y, 18, 2) > 790 || hash2(seed ^ 0x51DE, x, y) % 100 < 4 {
                extra_nodes.push(("tree", tile));
            }
        }
    }

    GeneratedMap {
        map,
        starts,
        relics,
        extra_nodes,
    }
}
