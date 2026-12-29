//! Twin Rivers map recipe: two seed-wobbled rivers (Shallows banks around a
//! DeepWater centre) crossing the map, bridged by two full-width Road fords.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, value_noise};
use crate::placement;

const PAD: i32 = 8;
const RIVER_HALF: i32 = 3;
const DEEP_HALF: i32 = 1;

/// True when a river centreline at `(x, y)` keeps the whole Shallows band
/// clear of every start's Chebyshev `PAD` land reservation.
fn allowed(centers: &[Tile], x: i32, y: i32, lo: i32, hi: i32) -> bool {
    if x < lo || x > hi {
        return false;
    }
    for &c in centers {
        let cy = i32::from(c.y);
        if (y - cy).abs() > PAD {
            continue;
        }
        let cx = i32::from(c.x);
        if (x - cx).abs() <= PAD + RIVER_HALF {
            return false;
        }
    }
    true
}

/// Chooses one river centreline x per map row, near `base` plus gentle
/// seed-driven wobble, moving at most one tile sideways per row and steering
/// around every start pad. Uses an integer dynamic program so the route is
/// always continuous and deterministic.
fn river_path(size: u16, centers: &[Tile], base: i32, seed: u64, salt: u64) -> Vec<i32> {
    let side = usize::from(size);
    let lo = RIVER_HALF;
    let hi = i32::from(size) - 1 - RIVER_HALF;
    let inf = i64::MAX / 4;
    let targets: Vec<i32> = (0..side as i32)
        .map(|y| base + (value_noise(seed ^ salt, 0, y, 26) as i32) / 100 - 5)
        .collect();
    let mut prev = vec![inf; side];
    let mut parent = vec![-1i32; side * side];
    for xi in 0..side as i32 {
        if allowed(centers, xi, 0, lo, hi) {
            prev[xi as usize] = i64::from((xi - targets[0]).abs());
        }
    }
    for y in 1..side {
        let yi = y as i32;
        let mut cur = vec![inf; side];
        for xi in 0..side as i32 {
            if !allowed(centers, xi, yi, lo, hi) {
                continue;
            }
            let mut best = inf;
            let mut from = -1i32;
            for px in [xi - 1, xi, xi + 1] {
                if px < 0 || px >= side as i32 {
                    continue;
                }
                let cost = prev[px as usize];
                if cost < best {
                    best = cost;
                    from = px;
                }
            }
            if best < inf {
                cur[xi as usize] = best + i64::from((xi - targets[y]).abs());
                parent[y * side + xi as usize] = from;
            }
        }
        prev = cur;
    }
    let mut best_x = 0usize;
    let mut best_cost = inf;
    for (x, &cost) in prev.iter().enumerate() {
        if cost < best_cost {
            best_cost = cost;
            best_x = x;
        }
    }
    let mut xs = vec![base.clamp(lo, hi); side];
    if best_cost >= inf {
        return xs;
    }
    let mut x = best_x as i32;
    for y in (0..side).rev() {
        xs[y] = x;
        if y > 0 {
            let from = parent[y * side + x as usize];
            if from >= 0 {
                x = from;
            }
        }
    }
    xs
}

/// Carves one terrain band along a per-row centreline using `carve_river`
/// between consecutive rows (the step is at most one tile sideways).
fn carve_path(map: &mut Map, xs: &[i32], width: i32, terrain: Terrain) {
    for y in 1..xs.len() {
        let from = Tile {
            x: xs[y - 1] as u16,
            y: (y - 1) as u16,
        };
        let to = Tile {
            x: xs[y] as u16,
            y: y as u16,
        };
        placement::carve_river(map, from, to, width, terrain);
    }
}

/// Paints a three-tile-thick Road band across the map at row `y`.
fn carve_ford(map: &mut Map, y: i32, size: u16) {
    let side = i32::from(size);
    for dy in -1..=1 {
        let yy = y + dy;
        if yy < 0 || yy >= side {
            continue;
        }
        for x in 0..side {
            let t = Tile {
                x: x as u16,
                y: yy as u16,
            };
            map.set_terrain(t, Terrain::Road);
        }
    }
}

pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    let side = i32::from(size);

    let left = river_path(size, &centers, side / 5, seed, 0x0052_5601);
    let right = river_path(size, &centers, side * 4 / 5, seed, 0x0052_5602);
    for xs in [&left, &right] {
        carve_path(&mut map, xs, RIVER_HALF, Terrain::Shallows);
        carve_path(&mut map, xs, DEEP_HALF, Terrain::DeepWater);
    }

    carve_ford(&mut map, side / 3, size);
    carve_ford(&mut map, side * 2 / 3, size);

    for y in 0..side {
        for x in 0..side {
            let t = Tile {
                x: x as u16,
                y: y as u16,
            };
            if map.terrain(t) != Some(Terrain::Grass) {
                continue;
            }
            let far = centers
                .iter()
                .all(|c| (x - i32::from(c.x)).abs().max((y - i32::from(c.y)).abs()) > PAD);
            if far && fbm(seed ^ 0x000D_1275, x, y, 22, 3) > 820 {
                map.set_terrain(t, Terrain::Dirt);
            }
        }
    }

    for &c in &centers {
        placement::ensure_land(&mut map, c, PAD, Terrain::Grass);
    }

    let starts = placement::populate_valid_starts(&map, seed, &centers);
    let relics = placement::place_relics(&map, seed, &starts, None);
    GeneratedMap {
        map,
        starts,
        relics,
        extra_nodes: Vec::new(),
    }
}
