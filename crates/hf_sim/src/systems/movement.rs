//! Unit movement: route planning, waypoint/flow following and the per-tick move pass.

use std::collections::BTreeMap;

use hf_core::{EntityId, PlayerId, Pos, Tile};

use crate::entity::{Entity, Order, Route};
use crate::path::flowfield::{FLOW_MIN_GROUP, compute_for};
use crate::path::queue::{NODE_BUDGET_PER_TICK, PathRequest};
use crate::path::{MoveLayer, layer_for};
use crate::systems::separation;
use crate::world::World;

mod step;

/// Maximum number of cached flow fields.
const FLOW_CACHE_MAX: usize = 8;

/// A moving unit that needs planning this tick.
struct Candidate {
    id: EntityId,
    start: Tile,
    goal: Tile,
    layer: MoveLayer,
    owner: PlayerId,
    /// The unit already has `Route::Pending(goal)` but no queued request (stuck repath).
    repath: bool,
}

/// Step 2 of the tick: group moving units, build flow fields, queue A* requests and
/// turn finished searches into waypoint paths.
pub fn plan(world: &mut World) {
    let mut candidates = Vec::new();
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
        let Some(layer) = walker_layer(world, entity) else {
            continue;
        };
        let goal = unit.dest.tile();
        match unit.route {
            Route::None => candidates.push(Candidate {
                id: entity.id,
                start: entity.pos.tile(),
                goal,
                layer,
                owner: entity.owner,
                repath: false,
            }),
            // A stuck unit asked for a fresh request; pick it up when none is queued.
            Route::Pending(queued) if queued == goal && !world.path_queue.contains(entity.id) => {
                candidates.push(Candidate {
                    id: entity.id,
                    start: entity.pos.tile(),
                    goal,
                    layer,
                    owner: entity.owner,
                    repath: true,
                });
            }
            _ => {}
        }
    }

    let mut counts: BTreeMap<(Tile, MoveLayer, PlayerId), usize> = BTreeMap::new();
    for candidate in candidates.iter().filter(|candidate| !candidate.repath) {
        *counts
            .entry((candidate.goal, candidate.layer, candidate.owner))
            .or_insert(0) += 1;
    }

    for candidate in &candidates {
        let group_size = if candidate.repath {
            0
        } else {
            counts
                .get(&(candidate.goal, candidate.layer, candidate.owner))
                .copied()
                .unwrap_or(0)
        };
        let use_flow = group_size >= FLOW_MIN_GROUP;
        let Some(entity) = world.entities.get_mut(candidate.id) else {
            continue;
        };
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        if !unit.moving {
            continue;
        }
        if use_flow {
            if unit.route != Route::Flow(candidate.goal) {
                unit.route = Route::Flow(candidate.goal);
                unit.path.clear();
            }
        } else {
            unit.route = Route::Pending(candidate.goal);
            world.path_queue.push(PathRequest {
                entity: candidate.id,
                start: candidate.start,
                goal: candidate.goal,
                layer: candidate.layer,
                player: candidate.owner,
            });
        }
    }

    // Every unit already following a flow route must still have its field, even
    // if an earlier insertion evicted it from the 8-entry cache.
    ensure_flow_routes(world);

    // The queue processes one layer per call, so build one grid per layer that has
    // queued requests and split the per-tick node budget between them.
    let keys = world.path_queue.keys();
    if keys.is_empty() {
        return;
    }
    let mut results = Vec::new();
    let count = keys.len() as u32;
    let base = NODE_BUDGET_PER_TICK / count;
    let extra = NODE_BUDGET_PER_TICK % count;
    for (index, &(player, layer)) in keys.iter().enumerate() {
        let budget = base + u32::from((index as u32) < extra);
        let grid = world.pass_grid_for(player, layer);
        world
            .path_queue
            .process_for(player, &grid, budget, &mut results);
    }
    for (entity, path, complete) in results {
        apply_path(world, entity, &path, complete);
    }
}

/// Ensures the cached field of every `Route::Flow(goal)` unit, recomputing missing ones.
///
/// The cache holds at most `FLOW_CACHE_MAX` fields, so with more concurrent flow
/// groups at least one field is missing after each plan; `movement::step` also
/// looks missing fields up for the current tick without degrading to a straight line.
fn ensure_flow_routes(world: &mut World) {
    let mut keys: Vec<(Tile, MoveLayer, PlayerId)> = Vec::new();
    for entity in world.entities.iter() {
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        let Route::Flow(goal) = unit.route else {
            continue;
        };
        let Some(layer) = walker_layer(world, entity) else {
            continue;
        };
        let key = (goal, layer, entity.owner);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    // Recompute only the missing keys, after inspecting all present ones, so one
    // evicted field does not cascade through the whole list in a single plan.
    let missing: Vec<(Tile, MoveLayer, PlayerId)> = keys
        .into_iter()
        .filter(|&(goal, layer, owner)| !flow_cached(world, goal, layer, owner))
        .collect();
    for (goal, layer, owner) in missing {
        ensure_flow(world, goal, layer, owner);
    }
}

/// Movement layer of an entity that can walk: real units by their tags/specials,
/// live animal resource nodes on land, everything else (including carcasses)
/// cannot move.
pub(super) fn walker_layer(world: &World, entity: &Entity) -> Option<MoveLayer> {
    if let Some(unit) = world.data.unit(entity.def) {
        Some(layer_for(unit))
    } else if entity
        .resource
        .as_ref()
        .is_some_and(|resource| resource.animal)
        && world
            .data
            .node(entity.def)
            .is_some_and(|node| node.is_animal())
    {
        Some(MoveLayer::Land)
    } else {
        None
    }
}

/// Adds the flow field for `(goal, layer)` to the cache, computing it when missing.
fn ensure_flow(world: &mut World, goal: Tile, layer: MoveLayer, owner: PlayerId) {
    if flow_cached(world, goal, layer, owner) {
        return;
    }
    let grid = world.pass_grid_for(owner, layer);
    let field = compute_for(&grid, goal, owner);
    if world.flows.len() >= FLOW_CACHE_MAX {
        world.flows.remove(0);
    }
    world.flows.push((goal, layer.as_u8(), field));
}

/// True when the cache already contains the field for `(goal, layer)`.
fn flow_cached(world: &World, goal: Tile, layer: MoveLayer, owner: PlayerId) -> bool {
    let key = layer.as_u8();
    world.flows.iter().any(|(cached_goal, cached_key, field)| {
        *cached_goal == goal && *cached_key == key && field.player == owner
    })
}

/// Turns a finished A* result into waypoint centres for the unit, if it is still waiting.
///
/// An incomplete path ends at the closest reachable tile; `move_unit` sees the
/// exhausted path stops short of `dest.tile()` and stops the trip there instead
/// of walking straight at the unreachable destination.
fn apply_path(world: &mut World, id: EntityId, path: &[Tile], complete: bool) {
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let current = entity.pos.tile();
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    if !unit.moving || unit.route != Route::Pending(unit.dest.tile()) {
        return;
    }
    // The unit may have walked straight while the search ran; drop leading tiles up to
    // (and including) the tile it stands on now.
    let skip = path
        .iter()
        .position(|&tile| tile == current)
        .map_or(0, |index| index + 1);
    let waypoints: Vec<Pos> = path[skip..]
        .iter()
        .map(|&tile| Pos::tile_center(tile))
        .collect();
    if !complete && waypoints.is_empty() {
        // There is no reachable waypoint to follow: stop here rather than walking
        // straight toward an unreachable `dest`.
        unit.moving = false;
        unit.route = Route::None;
        unit.path.clear();
        unit.wait_ticks = 0;
        unit.repaths = 0;
        if matches!(unit.order, Order::Move { .. }) {
            unit.order = Order::Idle;
        }
        return;
    }
    unit.path = waypoints;
    unit.route = Route::Path;
}

/// Step 3 of the tick: move every moving unit, separate neighbours and detect stalls.
pub fn run(world: &mut World) {
    let flows = step::active_flows(world);
    let starts: Vec<(EntityId, Pos)> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.as_ref().is_some_and(|unit| unit.moving)
                && world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none() && unit.deploy_ticks == 0)
        })
        .map(|entity| (entity.id, entity.pos))
        .collect();
    let ids: Vec<EntityId> = world.entities.iter().map(|entity| entity.id).collect();
    for id in ids {
        step::move_unit(world, id, &flows);
    }
    separation::separate(world);
    separation::stuck(world, &starts);
}

#[cfg(test)]
#[path = "movement_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "movement_phase05_tests.rs"]
mod phase05_tests;

#[cfg(test)]
#[path = "movement_route_tests.rs"]
mod route_tests;
