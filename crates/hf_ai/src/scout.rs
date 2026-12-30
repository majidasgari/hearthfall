//! Scouting outrider patrols and fog-aware enemy snapshots.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Order, World};

use crate::scout_queries::{building_key, is_known, own_hall_pos};
use crate::state::{AiPhase, AiState, claimed_units};

const SCOUT_DONE_TICK: u32 = 4000;
const HOME_PATROL_TICKS: u32 = 16000;

/// One scouting pass: move idle outriders along the patrol and refresh sightings.
pub fn think(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    if state.phase == AiPhase::Resigned {
        return;
    }
    refresh_enemy_seen(world, state);
    let player = state.player;
    let outriders = scout_units(world, player);
    let mut points = waypoints(world, player, state.difficulty.use_fog());
    if world.tick < HOME_PATROL_TICKS {
        points.truncate(8);
    }
    let mut claimed = claimed_units(cmds);
    if !points.is_empty() {
        for (slot, id) in outriders.iter().copied().enumerate() {
            if claimed.contains(&id) {
                continue;
            }
            let Some(entity) = world.entities.get(id) else {
                continue;
            };
            let Some(unit) = entity.unit.as_ref() else {
                continue;
            };
            if unit.garrisoned.is_some() || unit.order != Order::Idle {
                continue;
            }
            let start = (world.tick as usize / 40 + slot) % points.len();
            let current = entity.pos.tile();
            let target = (0..points.len())
                .map(|step| points[(start + step) % points.len()])
                .find(|tile| chebyshev(*tile, current) >= 3)
                .unwrap_or(points[start]);
            if target != current {
                cmds.push(Command::Move {
                    units: vec![id],
                    to: Pos::tile_center(target),
                    queue: false,
                });
                claimed.push(id);
            }
        }
    }
    if !state.scout_done && world.tick >= SCOUT_DONE_TICK && state.enemy_seen.is_empty() {
        state.scout_done = true;
    }
}

/// Updates `enemy_seen` with hostile buildings and units currently known to the AI,
/// retaining previous sightings of defs that are no longer visible.
pub(crate) fn refresh_enemy_seen(world: &World, state: &mut AiState) {
    let player = state.player;
    let mut counts: Vec<(DefId, u16)> = Vec::new();
    let mut base: Option<(bool, EntityId, Pos)> = None;
    for entity in world.entities.iter() {
        let is_building = entity.building.is_some();
        let is_unit = entity.unit.is_some() && entity.resource.is_none();
        if (!is_building && !is_unit) || !world.hostile(player, entity.owner) {
            continue;
        }
        if !is_known(world, state, entity) {
            continue;
        }
        if is_building {
            let is_hall = building_key(world, entity).is_some_and(|k| k == "hall");
            let key = (!is_hall, entity.id, entity.pos);
            if base.is_none_or(|b| key < b) {
                base = Some(key);
            }
        }
        match counts.iter_mut().find(|(def, _)| *def == entity.def) {
            Some((_, count)) => *count = count.saturating_add(1),
            None => counts.push((entity.def, 1)),
        }
    }
    counts.sort_by_key(|(def, _)| *def);
    let mut merged: Vec<(DefId, u16)> = state
        .enemy_seen
        .iter()
        .copied()
        .filter(|(def, _)| !counts.iter().any(|(seen, _)| seen == def))
        .collect();
    merged.extend(counts);
    merged.sort_by_key(|(def, _)| *def);
    state.enemy_seen = merged;
    if let Some((_, _, pos)) = base {
        state.enemy_base = Some(pos);
    }
}

/// Own outriders: the `outrider` unit or any unit with the `auto_scout` special.
fn scout_units(world: &World, player: PlayerId) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|e| {
            if e.owner != player || e.resource.is_some() {
                return false;
            }
            e.unit.as_ref().is_some_and(|u| u.garrisoned.is_none())
                && world.data.unit(e.def).is_some_and(|d| {
                    d.key == "outrider" || d.special.iter().any(|s| s == "auto_scout")
                })
        })
        .map(|e| e.id)
        .collect()
}

/// Deterministic patrol loop: the home resource ring, map perimeter, centre and inner ring.
fn waypoints(world: &World, player: PlayerId, use_fog: bool) -> Vec<Tile> {
    let (w, h) = (world.map.width(), world.map.height());
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let mut points: Vec<Tile> = Vec::new();
    if let Some(home) = own_hall_pos(world, player) {
        let grid =
            crate::fog_view::pass_grid(world, player, use_fog, hf_sim::path::MoveLayer::Land);
        let hx = i32::from(home.tile().x);
        let hy = i32::from(home.tile().y);
        let offsets = [
            (9, 0),
            (-9, 0),
            (0, 9),
            (0, -9),
            (7, 7),
            (-7, 7),
            (7, -7),
            (-7, -7),
        ];
        for (dx, dy) in offsets {
            let (Ok(x), Ok(y)) = (u16::try_from(hx + dx), u16::try_from(hy + dy)) else {
                continue;
            };
            if x >= w || y >= h {
                continue;
            }
            let tile = Tile { x, y };
            if grid.get(tile) && world.is_explored(player, tile) && !points.contains(&tile) {
                points.push(tile);
            }
        }
    }
    let mx = (w / 8).max(1);
    let my = (h / 8).max(1);
    let x0 = mx;
    let x1 = w.saturating_sub(1 + mx).max(x0);
    let y0 = my;
    let y1 = h.saturating_sub(1 + my).max(y0);
    let cx = w / 2;
    let cy = h / 2;
    let raw = [
        Tile { x: x0, y: y0 },
        Tile { x: cx, y: y0 },
        Tile { x: x1, y: y0 },
        Tile { x: x1, y: cy },
        Tile { x: x1, y: y1 },
        Tile { x: cx, y: y1 },
        Tile { x: x0, y: y1 },
        Tile { x: x0, y: cy },
        Tile { x: cx, y: cy },
        Tile {
            x: (x0 + cx) / 2,
            y: (y0 + cy) / 2,
        },
        Tile {
            x: (x1 + cx) / 2,
            y: (y0 + cy) / 2,
        },
        Tile {
            x: (x1 + cx) / 2,
            y: (y1 + cy) / 2,
        },
        Tile {
            x: (x0 + cx) / 2,
            y: (y1 + cy) / 2,
        },
    ];
    for tile in raw {
        if !points.contains(&tile) {
            points.push(tile);
        }
    }
    points
}

/// Chebyshev distance between two tiles, in tiles.
fn chebyshev(a: Tile, b: Tile) -> i32 {
    let dx = i32::from(a.x) - i32::from(b.x);
    let dy = i32::from(a.y) - i32::from(b.y);
    dx.abs().max(dy.abs())
}
