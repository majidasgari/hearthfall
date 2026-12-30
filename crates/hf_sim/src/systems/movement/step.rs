//! Per-unit movement step: waypoint/flow following with step carry across segments.

use hf_core::{EntityId, Pos, Tile, facing_from_delta, isqrt};

use crate::entity::{Order, Route, UnitState};
use crate::path::flowfield::{FlowField, compute_for};
use crate::path::{DIRS, MoveLayer};
use crate::world::World;

/// Builds this tick's view of the flow fields used by moving `Route::Flow` units.
///
/// Fields still in the cache are cloned; a field evicted from the 8-entry cache is
/// recomputed for this tick without touching the cache, so the unit still follows
/// its field instead of falling back to a straight line through a cliff.
pub(super) fn active_flows(world: &World) -> Vec<(Tile, u8, FlowField)> {
    let mut flows: Vec<(Tile, u8, FlowField)> = Vec::new();
    for entity in world.entities.iter() {
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        if !unit.moving {
            continue;
        }
        if unit.garrisoned.is_some() || unit.deploy_ticks > 0 {
            continue;
        }
        let Route::Flow(goal) = unit.route else {
            continue;
        };
        let Some(layer) = super::walker_layer(world, entity) else {
            continue;
        };
        let key = layer.as_u8();
        let owner = entity.owner;
        if flows.iter().any(|(cached_goal, cached_key, field)| {
            *cached_goal == goal && *cached_key == key && field.player == owner
        }) {
            continue;
        }
        let field = match world
            .flows
            .iter()
            .rev()
            .find(|(cached_goal, cached_key, field)| {
                *cached_goal == goal && *cached_key == key && field.player == owner
            }) {
            Some((_, _, field)) => field.clone(),
            None => {
                let grid = world.pass_grid_for(owner, layer);
                compute_for(&grid, goal, owner)
            }
        };
        flows.push((goal, key, field));
    }
    flows
}

/// What happened to the moving unit at the end of this tick.
enum Outcome {
    Arrived,
    Stopped,
}

/// Moves one unit by at most `speed / 20` position units, carrying leftover step
/// across waypoints/tile centres in the same tick.
pub(super) fn move_unit(world: &mut World, id: EntityId, flows: &[(Tile, u8, FlowField)]) {
    let Some(entity) = world.entities.get(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_ref() else {
        return;
    };
    if !unit.moving {
        return;
    }
    if unit.garrisoned.is_some() || unit.deploy_ticks > 0 {
        return;
    }
    let Some(layer) = super::walker_layer(world, entity) else {
        return;
    };
    let owner = entity.owner;
    let base_speed = world.speed_of(id) / 20;
    let capped = if unit.speed_cap > 0 {
        base_speed.min(unit.speed_cap / 20)
    } else {
        base_speed
    };
    let mut remaining = i64::from(capped.max(1));
    let mut pos = entity.pos;
    let dest = unit.dest;
    let mut route = unit.route;
    let mut path = unit.path.clone();
    let mut facing = unit.facing;
    let mut outcome: Option<Outcome> = None;

    loop {
        let (target, final_leg) = match route {
            Route::Path => {
                if let Some(&waypoint) = path.first() {
                    (waypoint, false)
                } else if pos.tile() == dest.tile() {
                    route = Route::None;
                    (dest, true)
                } else {
                    // The path was incomplete and ended before the destination tile.
                    outcome = Some(Outcome::Stopped);
                    break;
                }
            }
            Route::Flow(goal) => {
                if pos.tile() == goal {
                    (dest, true)
                } else {
                    let Some(target) = flow_direction(flows, goal, layer, owner, pos.tile())
                        .and_then(|dir| flow_target(pos.tile(), dir))
                    else {
                        // No direction: goal blocked or unreachable from this tile.
                        outcome = Some(Outcome::Stopped);
                        break;
                    };
                    (target, false)
                }
            }
            _ => (dest, true),
        };

        let dx = i64::from(target.x) - i64::from(pos.x);
        let dy = i64::from(target.y) - i64::from(pos.y);
        let dist = isqrt(dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)));
        if dist <= remaining {
            pos = target;
            remaining -= dist;
            if dist > 0 {
                facing = facing_from_delta(clamp_i32(dx), clamp_i32(dy));
            }
            if final_leg {
                outcome = Some(Outcome::Arrived);
                break;
            }
            if route == Route::Path {
                if !path.is_empty() {
                    path.remove(0);
                }
                if path.is_empty() {
                    if pos.tile() == dest.tile() {
                        route = Route::None;
                    } else {
                        // Reached the last reachable tile of an incomplete path.
                        outcome = Some(Outcome::Stopped);
                        break;
                    }
                }
            }
            if remaining == 0 {
                break;
            }
        } else {
            pos = Pos::new(
                clamp_i32(i64::from(pos.x).saturating_add(dx.saturating_mul(remaining) / dist)),
                clamp_i32(i64::from(pos.y).saturating_add(dy.saturating_mul(remaining) / dist)),
            );
            facing = facing_from_delta(clamp_i32(dx), clamp_i32(dy));
            break;
        }
    }

    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    entity.pos = pos;
    unit.facing = facing;
    unit.path = path;
    unit.route = route;
    match outcome {
        Some(Outcome::Arrived) => {
            entity.pos = dest;
            finish_trip(unit);
            unit.speed_cap = 0;
            // An arrived unit is idle here: this is its new post.
            unit.home = dest;
        }
        Some(Outcome::Stopped) => finish_trip(unit),
        None => {}
    }
}

/// Ends the current trip, clearing routing state and an active Move order.
fn finish_trip(unit: &mut UnitState) {
    unit.moving = false;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
    if matches!(unit.order, Order::Move { .. } | Order::AttackMove { .. }) {
        unit.order = Order::Idle;
    }
    unit.speed_cap = 0;
}

/// Direction from this tick's flow fields for `goal` and `layer`, if any.
fn flow_direction(
    flows: &[(Tile, u8, FlowField)],
    goal: Tile,
    layer: MoveLayer,
    owner: hf_core::PlayerId,
    tile: Tile,
) -> Option<u8> {
    let key = layer.as_u8();
    let (_, _, field) = flows
        .iter()
        .rev()
        .find(|(cached_goal, cached_key, field)| {
            *cached_goal == goal && *cached_key == key && field.player == owner
        })?;
    field.dir_at(tile)
}

/// Centre of the neighbouring tile in DIRS direction `dir`.
fn flow_target(tile: Tile, dir: u8) -> Option<Pos> {
    let &(dx, dy) = DIRS.get(usize::from(dir))?;
    let x = u16::try_from(i32::from(tile.x) + dx).ok()?;
    let y = u16::try_from(i32::from(tile.y) + dy).ok()?;
    Some(Pos::tile_center(Tile { x, y }))
}

/// Narrows an i64 to an i32, saturating at the i32 bounds.
fn clamp_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
