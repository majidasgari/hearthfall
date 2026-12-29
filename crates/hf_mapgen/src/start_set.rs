//! Starting resource set and relic placement around generated starts.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::StartArea;
use crate::noise_int::hash2;
use crate::placement::{land_passable, tile_at};

fn build_anchors(map: &Map, center: Tile, seed: u64) -> Vec<Tile> {
    let cx = i32::from(center.x);
    let cy = i32::from(center.y);
    let mut tiles = Vec::new();
    for dy in -11i32..=11 {
        for dx in -11i32..=11 {
            let d = dx.abs().max(dy.abs());
            if !(4..=11).contains(&d) {
                continue;
            }
            let Some(t) = tile_at(map, cx + dx, cy + dy) else {
                continue;
            };
            if land_passable(map.terrain(t).unwrap_or(Terrain::Cliff)) {
                tiles.push(t);
            }
        }
    }
    tiles.sort_by_key(|t| {
        (
            hash2(seed, i32::from(t.x) - cx, i32::from(t.y) - cy),
            t.y,
            t.x,
        )
    });
    tiles
}

#[allow(clippy::too_many_arguments)]
fn place_shape(
    map: &Map,
    center: Tile,
    occupied: &mut Vec<Tile>,
    nodes: &mut Vec<(&'static str, Tile)>,
    key: &'static str,
    offsets: &[(i32, i32)],
    anchors: &[Tile],
    salt: u64,
    tree_buffer: bool,
) -> bool {
    if anchors.is_empty() {
        return false;
    }
    let cx = i32::from(center.x);
    let cy = i32::from(center.y);
    let same_kind_buffer = tree_buffer || key == "gold" || key == "stone";
    let start = (salt as usize * 53) % anchors.len();
    for step in 0..anchors.len() {
        let anchor = anchors[(start + step) % anchors.len()];
        if occupied.contains(&anchor) {
            continue;
        }
        let ax = i32::from(anchor.x) - cx;
        let ay = i32::from(anchor.y) - cy;
        let mut placed = Vec::with_capacity(offsets.len());
        let mut ok = true;
        for &(ox, oy) in offsets {
            let dx = ax + ox;
            let dy = ay + oy;
            let d = dx.abs().max(dy.abs());
            if !(4..=12).contains(&d) {
                ok = false;
                break;
            }
            let Some(t) = tile_at(map, cx + dx, cy + dy) else {
                ok = false;
                break;
            };
            if !land_passable(map.terrain(t).unwrap_or(Terrain::Cliff))
                || occupied.contains(&t)
                || placed.contains(&t)
            {
                ok = false;
                break;
            }
            if same_kind_buffer {
                let touches = nodes.iter().any(|&(k, nt)| {
                    k == key
                        && (i32::from(nt.x) - i32::from(t.x))
                            .abs()
                            .max((i32::from(nt.y) - i32::from(t.y)).abs())
                            <= 1
                });
                if touches {
                    ok = false;
                    break;
                }
            }
            placed.push(t);
        }
        if !ok || placed.len() != offsets.len() {
            continue;
        }
        for t in placed {
            occupied.push(t);
            nodes.push((key, t));
        }
        return true;
    }
    false
}

/// Places the SPEC 5.10 starting set around each centre deterministically.
///
/// Every start gets 6 goats, 2 tuskers, 6 berry bushes, 2 gold patches (two
/// adjacent nodes each), 2 stone patches (two adjacent nodes each) and 3
/// woodlines of 6 trees each. Nodes stay within 4..=12 tiles of the centre,
/// clear of the 5x5 hall reservation and on land-passable tiles.
pub fn populate_starts(map: &Map, seed: u64, centers: &[Tile]) -> Vec<StartArea> {
    let mut starts = Vec::with_capacity(centers.len());
    for (index, &center) in centers.iter().enumerate() {
        let s = seed ^ (0x9E37_79B9_7F4A_7C15u64.wrapping_mul(index as u64 + 1));
        let anchors = build_anchors(map, center, s);
        let mut occupied: Vec<Tile> = Vec::new();
        let mut nodes: Vec<(&'static str, Tile)> = Vec::new();

        let line_dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        for w in 0..3u64 {
            let mut placed = false;
            for (di, &(ux, uy)) in line_dirs.iter().enumerate() {
                let offsets: Vec<(i32, i32)> = (0..6).map(|k| (ux * k, uy * k)).collect();
                if place_shape(
                    map,
                    center,
                    &mut occupied,
                    &mut nodes,
                    "tree",
                    &offsets,
                    &anchors,
                    10 + w * 8 + di as u64,
                    true,
                ) {
                    placed = true;
                    break;
                }
            }
            if !placed {
                let offsets: Vec<(i32, i32)> = (0..6).map(|k| (k, 0)).collect();
                place_shape(
                    map,
                    center,
                    &mut occupied,
                    &mut nodes,
                    "tree",
                    &offsets,
                    &anchors,
                    100 + w,
                    false,
                );
            }
        }

        for (kind, base) in [("gold", 200u64), ("stone", 231u64)] {
            for patch in 0..2u64 {
                let salt = base + patch * 7;
                let pair = [(0, 0), (1, 0)];
                if !place_shape(
                    map,
                    center,
                    &mut occupied,
                    &mut nodes,
                    kind,
                    &pair,
                    &anchors,
                    salt,
                    false,
                ) {
                    let pair = [(0, 0), (0, 1)];
                    place_shape(
                        map,
                        center,
                        &mut occupied,
                        &mut nodes,
                        kind,
                        &pair,
                        &anchors,
                        salt + 100,
                        false,
                    );
                }
            }
        }

        for (kind, base, count) in [
            ("berry_bush", 300u64, 6usize),
            ("goat", 400u64, 6),
            ("tusker", 500u64, 2),
        ] {
            for n in 0..count {
                place_shape(
                    map,
                    center,
                    &mut occupied,
                    &mut nodes,
                    kind,
                    &[(0, 0)],
                    &anchors,
                    base + n as u64 * 13,
                    false,
                );
            }
        }

        starts.push(StartArea { center, nodes });
    }
    starts
}

/// Places the starting set with the recipe seed, retrying with a derived
/// placement seed while any start fails the starting-set validator.
pub fn populate_valid_starts(map: &Map, seed: u64, centers: &[Tile]) -> Vec<StartArea> {
    let mut starts = populate_starts(map, seed, centers);
    let mut bump = 1u64;
    while bump < 64
        && starts
            .iter()
            .any(|area| crate::fairness::validate_start(area).is_err())
    {
        let derived = seed ^ bump.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        starts = populate_starts(map, derived, centers);
        bump += 1;
    }
    starts
}

/// Picks 5 relic tiles on distinct land-passable tiles at least 9 tiles from
/// every start centre, optionally restricted to a zone around a centre.
pub fn place_relics(
    map: &Map,
    seed: u64,
    starts: &[StartArea],
    zone: Option<(Tile, i32)>,
) -> Vec<Tile> {
    let w = usize::from(map.width());
    let h = usize::from(map.height());
    let mut blocked = vec![false; w * h];
    let mark = |blocked: &mut Vec<bool>, x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
            blocked[y as usize * w + x as usize] = true;
        }
    };
    for area in starts {
        let cx = i32::from(area.center.x);
        let cy = i32::from(area.center.y);
        for dy in -8i32..=8 {
            for dx in -8i32..=8 {
                mark(&mut blocked, cx + dx, cy + dy);
            }
        }
        for dy in -2..=2 {
            for dx in -2..=2 {
                mark(&mut blocked, cx + dx, cy + dy);
            }
        }
        for &(_, t) in &area.nodes {
            mark(&mut blocked, i32::from(t.x), i32::from(t.y));
        }
    }
    let cx = i32::from(map.width()) / 2;
    let cy = i32::from(map.height()) / 2;
    let mut candidates: Vec<(u32, Tile)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if blocked[y * w + x] {
                continue;
            }
            let t = Tile {
                x: x as u16,
                y: y as u16,
            };
            if !land_passable(map.terrain(t).unwrap_or(Terrain::Cliff)) {
                continue;
            }
            candidates.push((hash2(seed ^ 0x51E1, x as i32 - cx, y as i32 - cy), t));
        }
    }
    candidates.sort_by_key(|&(hd, t)| (hd, t.y, t.x));
    let mut chosen: Vec<Tile> = Vec::with_capacity(5);
    let pick = |list: &[Tile], chosen: &mut Vec<Tile>, spread: i32| {
        for &t in list {
            if chosen.len() >= 5 {
                break;
            }
            if chosen.contains(&t) {
                continue;
            }
            let close = chosen.iter().any(|c| {
                (i32::from(c.x) - i32::from(t.x))
                    .abs()
                    .max((i32::from(c.y) - i32::from(t.y)).abs())
                    < spread
            });
            if spread > 0 && close {
                continue;
            }
            chosen.push(t);
        }
    };

    let in_zone = |t: Tile| match zone {
        Some((z, r)) => {
            (i32::from(t.x) - i32::from(z.x))
                .abs()
                .max((i32::from(t.y) - i32::from(z.y)).abs())
                <= r
        }
        None => true,
    };
    let all: Vec<Tile> = candidates.iter().map(|&(_, t)| t).collect();
    let zoned: Vec<Tile> = all.iter().copied().filter(|&t| in_zone(t)).collect();
    pick(&zoned, &mut chosen, 2);
    if chosen.len() < 5 && zone.is_some() {
        pick(&all, &mut chosen, 2);
    }
    if chosen.len() < 5 {
        pick(&all, &mut chosen, 0);
    }
    chosen
}
