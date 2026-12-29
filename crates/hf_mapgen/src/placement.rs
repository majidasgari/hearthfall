//! Deterministic start placement, terrain carving and resource scattering.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::noise_int::hash2;

pub use crate::start_set::{place_relics, populate_starts, populate_valid_starts};

const FIXED: i64 = 1_000_000;
const PI_FIXED: i64 = 3_141_593;

/// Land-passable terrain kinds (matches `hf_sim::path::terrain_passable` Land).
pub fn land_passable(t: Terrain) -> bool {
    matches!(
        t,
        Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
    )
}

/// Converts signed tile coordinates to an in-bounds `Tile`, or `None`.
pub fn tile_at(map: &Map, x: i32, y: i32) -> Option<Tile> {
    if x < 0 || y < 0 || x >= i32::from(map.width()) || y >= i32::from(map.height()) {
        None
    } else {
        Some(Tile {
            x: x as u16,
            y: y as u16,
        })
    }
}

/// Integer sine of an angle in tenths of a degree, scaled by 1e6.
fn sin_fixed(tenths: i64) -> i64 {
    let mut a = tenths.rem_euclid(3600);
    let sign = if a > 1800 {
        a -= 1800;
        -1i64
    } else {
        1
    };
    if a > 900 {
        a = 1800 - a;
    }
    let x = a * PI_FIXED / 1800;
    let x2 = x * x / FIXED;
    let x3 = x2 * x / FIXED;
    let x5 = x3 * x2 / FIXED;
    let x7 = x5 * x2 / FIXED;
    let x9 = x7 * x2 / FIXED;
    let value = x - x3 / 6 + x5 / 120 - x7 / 5040 + x9 / 362_880;
    (value * sign).clamp(-FIXED, FIXED)
}

/// `n` points evenly spaced on a circle of integer `radius` around `center`.
pub fn circle_points(center: Tile, radius: i32, n: usize) -> Vec<Tile> {
    let mut out = Vec::with_capacity(n);
    if n == 0 {
        return out;
    }
    for i in 0..n {
        let angle = i as i64 * 3600 / n as i64;
        let s = sin_fixed(angle);
        let c = sin_fixed(angle + 900);
        let x = i64::from(center.x) + i64::from(radius) * c / FIXED;
        let y = i64::from(center.y) - i64::from(radius) * s / FIXED;
        out.push(Tile {
            x: x.clamp(0, i64::from(u16::MAX)) as u16,
            y: y.clamp(0, i64::from(u16::MAX)) as u16,
        });
    }
    out
}

/// Permutation of player indices whose teammates sit next to each other.
///
/// `teams[p]` is the team number of player `p`; players missing from `teams`
/// (or all players when `teams` is empty) are each their own team.
pub fn order_starts_for_teams(n: usize, teams: &[u8]) -> Vec<usize> {
    let team_of = |p: usize| -> i32 {
        teams
            .get(p)
            .map(|&t| i32::from(t))
            .unwrap_or(1000 + p as i32)
    };
    let mut order = Vec::with_capacity(n);
    let mut seen: Vec<i32> = Vec::new();
    for p in 0..n {
        let team = team_of(p);
        if seen.contains(&team) {
            continue;
        }
        seen.push(team);
        for q in 0..n {
            if team_of(q) == team {
                order.push(q);
            }
        }
    }
    order
}

/// Start centres for `players`, evenly on a circle at 35% of the map side.
///
/// The returned vector is indexed by player slot; teammates are adjacent
/// around the circle.
pub fn start_positions(size: u16, players: u8, teams: &[u8]) -> Vec<Tile> {
    let n = usize::from(players);
    if n == 0 {
        return Vec::new();
    }
    let side = i32::from(size);
    let center = Tile {
        x: (side / 2).clamp(0, i32::from(u16::MAX)) as u16,
        y: (side / 2).clamp(0, i32::from(u16::MAX)) as u16,
    };
    let radius = side * 35 / 100;
    let points = circle_points(center, radius, n);
    let order = order_starts_for_teams(n, teams);
    let mut out = vec![center; n];
    for (slot, &player) in order.iter().enumerate() {
        if player < n {
            let p = points[slot];
            out[player] = Tile {
                x: p.x.min(size.saturating_sub(1)),
                y: p.y.min(size.saturating_sub(1)),
            };
        }
    }
    out
}

/// Paints a filled circle of `radius` with `terrain`.
pub fn carve_area(map: &mut Map, center: Tile, radius: i32, terrain: Terrain) {
    let r = radius.max(0);
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let Some(t) = tile_at(map, i32::from(center.x) + dx, i32::from(center.y) + dy) else {
                continue;
            };
            map.set_terrain(t, terrain);
        }
    }
}

/// Makes every non-land tile inside Chebyshev `radius` of `center` into `fill`.
pub fn ensure_land(map: &mut Map, center: Tile, radius: i32, fill: Terrain) {
    let r = radius.max(0);
    for dy in -r..=r {
        for dx in -r..=r {
            let Some(t) = tile_at(map, i32::from(center.x) + dx, i32::from(center.y) + dy) else {
                continue;
            };
            if !land_passable(map.terrain(t).unwrap_or(Terrain::Cliff)) {
                map.set_terrain(t, fill);
            }
        }
    }
}

/// Paints a river from `from` to `to` with half-width `width` in `terrain`.
pub fn carve_river(map: &mut Map, from: Tile, to: Tile, width: i32, terrain: Terrain) {
    let dx = i32::from(to.x) - i32::from(from.x);
    let dy = i32::from(to.y) - i32::from(from.y);
    let steps = dx.abs().max(dy.abs()).max(1);
    for s in 0..=steps {
        let x = i32::from(from.x) + dx * s / steps;
        let y = i32::from(from.y) + dy * s / steps;
        if let Some(center) = tile_at(map, x, y) {
            carve_area(map, center, width.max(0), terrain);
        }
    }
}

/// Draws a slightly wobbly deterministic line of `terrain` from `from` to `to`.
pub fn scatter_line(map: &mut Map, from: Tile, to: Tile, terrain: Terrain, seed: u64) {
    let dx = i32::from(to.x) - i32::from(from.x);
    let dy = i32::from(to.y) - i32::from(from.y);
    let steps = dx.abs().max(dy.abs()).max(1);
    for s in 0..=steps {
        let x = i32::from(from.x) + dx * s / steps;
        let y = i32::from(from.y) + dy * s / steps;
        let jitter = (hash2(seed, x, y) % 3) as i32 - 1;
        let (px, py) = if dx.abs() >= dy.abs() {
            (x, y + jitter)
        } else {
            (x + jitter, y)
        };
        if let Some(t) = tile_at(map, px, py) {
            map.set_terrain(t, terrain);
        }
    }
}

/// Paints an irregular deterministic blob of `terrain` around `center`.
pub fn place_cluster(
    map: &mut Map,
    center: Tile,
    radius: i32,
    terrain: Terrain,
    seed: u64,
) -> Vec<Tile> {
    let r = radius.max(1);
    let mut changed = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let Some(t) = tile_at(map, i32::from(center.x) + dx, i32::from(center.y) + dy) else {
                continue;
            };
            if hash2(seed, dx, dy) % 100 < 72 {
                map.set_terrain(t, terrain);
                changed.push(t);
            }
        }
    }
    changed
}

/// Flood fill from `start` over 8-neighbours passing `passable`, returning
/// every reachable tile (including `start`). Empty when `start` is blocked.
pub fn flood_fill(map: &Map, start: Tile, passable: &dyn Fn(Terrain) -> bool) -> Vec<Tile> {
    if !map.in_bounds(start) || !map.terrain(start).is_some_and(passable) {
        return Vec::new();
    }
    let w = usize::from(map.width());
    let h = usize::from(map.height());
    let mut seen = vec![false; w * h];
    let idx = |t: Tile| usize::from(t.y) * w + usize::from(t.x);
    let mut stack = vec![start];
    let mut out = Vec::new();
    seen[idx(start)] = true;
    while let Some(t) = stack.pop() {
        out.push(t);
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = i32::from(t.x) + dx;
                let ny = i32::from(t.y) + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let n = Tile {
                    x: nx as u16,
                    y: ny as u16,
                };
                if seen[idx(n)] || !map.terrain(n).is_some_and(passable) {
                    continue;
                }
                seen[idx(n)] = true;
                stack.push(n);
            }
        }
    }
    out
}

/// True when every tile in `starts` lies in the flood-fill from `starts[0]`.
pub fn flood_connected(map: &Map, starts: &[Tile], passable: &dyn Fn(Terrain) -> bool) -> bool {
    let Some((&first, rest)) = starts.split_first() else {
        return true;
    };
    let reach = flood_fill(map, first, passable);
    rest.iter().all(|t| reach.contains(t))
}
