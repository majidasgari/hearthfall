//! Walled Holds: each start ringed by Cliff with one 3-tile gap facing the
//! map centre, plus an elevated central plateau holding the relics.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement;

fn cheb(a: Tile, b: Tile) -> i32 {
    let dx = i32::from(a.x) - i32::from(b.x);
    let dy = i32::from(a.y) - i32::from(b.y);
    dx.abs().max(dy.abs())
}

pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    let side = i32::from(size);
    let mid_x = side / 2;
    let mid_y = side / 2;
    let centre = Tile {
        x: mid_x as u16,
        y: mid_y as u16,
    };
    let plateau = (side / 14).max(8);

    // Central plateau: passable Grass/Dirt at elevation 4.
    for dy in -plateau..=plateau {
        for dx in -plateau..=plateau {
            let Some(t) = placement::tile_at(&map, mid_x + dx, mid_y + dy) else {
                continue;
            };
            let dirt = fbm(seed ^ 0xD127, mid_x + dx, mid_y + dy, 10, 2) > 520;
            map.set_terrain(t, if dirt { Terrain::Dirt } else { Terrain::Grass });
            map.set_elevation(t, 4);
        }
    }

    // Cliff rings at Chebyshev 13 with a 3-tile gap toward the map centre.
    for &c in &centers {
        let cx = i32::from(c.x);
        let cy = i32::from(c.y);
        for dy in -13i32..=13 {
            for dx in -13i32..=13 {
                if dx.abs().max(dy.abs()) != 13 {
                    continue;
                }
                if let Some(t) = placement::tile_at(&map, cx + dx, cy + dy) {
                    map.set_terrain(t, Terrain::Cliff);
                }
            }
        }
        let sx = cx - mid_x;
        let sy = cy - mid_y;
        let gap_tiles: [(i32, i32); 3] = if sx.abs() >= sy.abs() {
            let sign = if sx >= 0 { 1 } else { -1 };
            [
                (cx + sign * 13, cy - 1),
                (cx + sign * 13, cy),
                (cx + sign * 13, cy + 1),
            ]
        } else {
            let sign = if sy >= 0 { 1 } else { -1 };
            [
                (cx - 1, cy + sign * 13),
                (cx, cy + sign * 13),
                (cx + 1, cy + sign * 13),
            ]
        };
        for (gx, gy) in gap_tiles {
            if let Some(t) = placement::tile_at(&map, gx, gy) {
                map.set_terrain(t, Terrain::Road);
            }
        }
    }

    for &c in &centers {
        placement::ensure_land(&mut map, c, 12, Terrain::Grass);
    }
    let starts = placement::populate_valid_starts(&map, seed, &centers);
    let relics = placement::place_relics(&map, seed, &starts, Some((centre, plateau)));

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
            if map.elevation(tile).unwrap_or(0) > 0 {
                continue;
            }
            if centers.iter().any(|&c| cheb(c, tile) < 17) {
                continue;
            }
            if relics.contains(&tile) {
                continue;
            }
            if fbm(seed ^ 0x7EE5, x, y, 20, 2) > 800 || hash2(seed ^ 0x51DE, x, y) % 100 < 3 {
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
