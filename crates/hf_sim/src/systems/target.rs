//! Target acquisition, stances and attack-move for idle and attack-moving units.
//!
//! Only units with `Order::Idle` or `Order::AttackMove` are handled here. Explicit
//! orders (`Attack`, `Move`, `Gather`, `Build`, `Repair`) are owned by their own
//! systems and are never touched. Auto-acquired targets are stored in
//! `UnitState::target` without changing the order, so an attack-moving unit keeps
//! its destination and a defensive unit remembers that it was only reacting.

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::Stat;

use crate::command::Stance;
use crate::entity::{Entity, Order, Route, UnitState};
use crate::systems::stance;
use crate::world::World;

/// Tags that make a real unit military (acquisition priority 2).
const MILITARY_TAGS: [&str; 5] = ["infantry", "archer", "cavalry", "siege", "ship"];
/// Tags that make a real unit a civilian (acquisition priority 3).
const CIVILIAN_TAGS: [&str; 2] = ["civilian", "cleric"];
/// Civilian unit keys, kept here as a second line of defence beside the tags.
const CIVILIAN_KEYS: [&str; 3] = ["settler", "chaplain", "trade_wagon"];
/// Position units per sight tile.
const SIGHT_SCALE: i64 = 1000;

/// Read-only copy of the unit fields target acquisition needs, taken before any
/// mutation so the world borrow ends early.
struct UnitInfo {
    owner: PlayerId,
    pos: Pos,
    stance: Stance,
    target: Option<EntityId>,
    home: Pos,
    sight: i64,
}

/// Acquires targets and resolves stances/attack-move destinations for this tick.
///
/// Runs once per tick before movement planning. The entity iteration order is the
/// store's deterministic order, so decisions never depend on map iteration.
pub fn run(world: &mut World) {
    rebuild_grid(world);
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        let Some(order) = world
            .entities
            .get(id)
            .and_then(|entity| entity.unit.as_ref())
            .map(|unit| unit.order)
        else {
            continue;
        };
        match order {
            Order::Idle => idle(world, id),
            Order::AttackMove { to } => attack_move(world, id, to),
            _ => {}
        }
    }
}

/// Rebuilds the per-tile entity index used by `acquire` (deterministic slot order).
fn rebuild_grid(world: &mut World) {
    let w = usize::from(world.map.width());
    let h = usize::from(world.map.height());
    if w == 0 || h == 0 {
        world.target_grid.clear();
        return;
    }
    let cells = w * h;
    if world.target_grid.len() != cells {
        world.target_grid = vec![Vec::new(); cells];
    } else {
        for cell in &mut world.target_grid {
            cell.clear();
        }
    }
    for entity in world.entities.iter() {
        if entity.hp <= 0 {
            continue;
        }
        let tile = entity.pos.tile();
        let (x, y) = (usize::from(tile.x), usize::from(tile.y));
        if x < w && y < h {
            world.target_grid[y * w + x].push(entity.id);
        }
    }
}

/// Entities whose tile lies within `radius` tiles of `center`, in deterministic order.
fn nearby(world: &World, center: Pos, sight: i64) -> Vec<EntityId> {
    let w = i32::from(world.map.width());
    let h = i32::from(world.map.height());
    let tile = center.tile();
    let radius = i32::try_from((sight.max(0) + 999) / 1000 + 1).unwrap_or(w.max(h));
    let cx = i32::from(tile.x);
    let cy = i32::from(tile.y);
    let x0 = (cx - radius).max(0);
    let x1 = (cx + radius).min(w - 1);
    let y0 = (cy - radius).max(0);
    let y1 = (cy + radius).min(h - 1);
    let mut ids = Vec::new();
    if w <= 0 || h <= 0 {
        return ids;
    }
    let wu = w as usize;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let index = y as usize * wu + x as usize;
            if let Some(cell) = world.target_grid.get(index) {
                ids.extend_from_slice(cell);
            }
        }
    }
    ids
}

/// Idle unit: validate its target, acquire one if needed, otherwise rest or (when
/// Defensive) walk back to its home post.
fn idle(world: &mut World, id: EntityId) {
    let Some(info) = unit_info(world, id) else {
        return;
    };
    if !stance::may_acquire(info.stance) {
        if let Some(unit) = unit_mut(world, id) {
            halt(unit, info.pos);
        }
        return;
    }
    if let Some(target) = info.target {
        if target_in_sight(world, &info, target) {
            // Combat drives firing and chasing; keep the target and its movement.
            return;
        }
        if let Some(unit) = unit_mut(world, id) {
            halt(unit, info.pos);
        }
    }
    if let Some(target) = acquire(world, id, &info) {
        if let Some(unit) = unit_mut(world, id) {
            engage(unit, target, info.pos);
        }
        return;
    }
    if info.stance == Stance::Defensive
        && info.pos != info.home
        && let Some(unit) = unit_mut(world, id)
    {
        walk_to(unit, info.home);
    }
}

/// Attack-move unit: keep a valid target, stop to fight a newly acquired one, and
/// otherwise keep travelling to `to`. When a target dies or leaves, the unit
/// resumes its march on the same tick.
fn attack_move(world: &mut World, id: EntityId, to: Pos) {
    let Some(info) = unit_info(world, id) else {
        return;
    };
    if !stance::may_acquire(info.stance) {
        if let Some(unit) = unit_mut(world, id) {
            unit.target = None;
            if unit.dest != to {
                walk_to(unit, to);
            }
        }
        return;
    }
    if let Some(target) = info.target {
        // An attack-moving unit pursues its target regardless of sight distance,
        // so only existence, life and hostility invalidate it here.
        if target_alive(world, &info, target) {
            return;
        }
        if let Some(unit) = unit_mut(world, id) {
            unit.target = None;
        }
    }
    if let Some(target) = acquire(world, id, &info) {
        if let Some(unit) = unit_mut(world, id) {
            engage(unit, target, info.pos);
        }
        return;
    }
    if let Some(unit) = unit_mut(world, id)
        && unit.dest != to
    {
        walk_to(unit, to);
    }
}

/// Snapshot of the unit's fields, or `None` when the entity is gone or is not a
/// real unit with unit state.
fn unit_info(world: &World, id: EntityId) -> Option<UnitInfo> {
    let entity = world.entities.get(id)?;
    let unit = entity.unit.as_ref()?;
    if unit.garrisoned.is_some() {
        return None;
    }
    let def = world.data.unit(entity.def)?;
    let mut sight =
        i64::from(world.unit_stat(entity.owner, def, Stat::SightTiles)).saturating_mul(SIGHT_SCALE);
    if def.special.iter().any(|special| special == "convert") {
        sight = sight.max(i64::from(def.range).saturating_mul(SIGHT_SCALE));
    }
    Some(UnitInfo {
        owner: entity.owner,
        pos: entity.pos,
        stance: unit.stance,
        target: unit.target,
        home: unit.home,
        sight,
    })
}

/// Mutable unit state of a live unit entity.
fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}

/// Stops the unit where it stands and forgets its target and routing state.
fn halt(unit: &mut UnitState, pos: Pos) {
    unit.target = None;
    unit.moving = false;
    unit.dest = pos;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// Stops the unit where it stands and records `target` as the entity it fights.
fn engage(unit: &mut UnitState, target: EntityId, pos: Pos) {
    halt(unit, pos);
    unit.target = Some(target);
}

/// Makes the unit walk toward `to`, clearing the old route whenever the destination
/// tile changes. The current destination is kept when it is already `to`.
fn walk_to(unit: &mut UnitState, to: Pos) {
    if unit.dest.tile() != to.tile() {
        unit.route = Route::None;
        unit.path.clear();
        unit.wait_ticks = 0;
        unit.repaths = 0;
    }
    unit.dest = to;
    unit.moving = true;
}

/// True when `target` exists, is alive, is hostile and is within the unit's sight.
fn target_in_sight(world: &World, info: &UnitInfo, target: EntityId) -> bool {
    target_alive(world, info, target)
        && world
            .entities
            .get(target)
            .is_some_and(|entity| info.pos.dist(entity.pos) <= info.sight)
}

/// True when `target` exists, is alive and is hostile (no distance check).
fn target_alive(world: &World, info: &UnitInfo, target: EntityId) -> bool {
    world
        .entities
        .get(target)
        .is_some_and(|entity| entity.hp > 0 && world.hostile(info.owner, entity.owner))
}

/// Picks the best hostile in sight: priority class first, then nearest, then the
/// smallest `EntityId`. Ties never fall back to another class.
fn acquire(world: &World, me: EntityId, info: &UnitInfo) -> Option<EntityId> {
    let def = world
        .entities
        .get(me)
        .and_then(|entity| world.data.unit(entity.def))?;
    let convert = def.special.iter().any(|special| special == "convert");
    if !convert && world.unit_stat(info.owner, def, Stat::Attack) <= 0 {
        return None;
    }
    let mut best: Option<(u8, i64, EntityId)> = None;
    for candidate_id in nearby(world, info.pos, info.sight) {
        let Some(entity) = world.entities.get(candidate_id) else {
            continue;
        };
        if entity.id == me || entity.hp <= 0 || !world.hostile(info.owner, entity.owner) {
            continue;
        }
        if entity
            .unit
            .as_ref()
            .is_some_and(|unit| unit.garrisoned.is_some())
        {
            continue;
        }
        if world.is_stationary_stealthed(entity.id) {
            continue;
        }
        if convert && (entity.unit.is_none() || entity.resource.is_some()) {
            continue;
        }
        let distance = info.pos.dist(entity.pos);
        if distance > info.sight {
            continue;
        }
        let Some(class) = priority_class(world, entity, me) else {
            continue;
        };
        let candidate = (class, distance, entity.id);
        if best.is_none_or(|current| candidate < current) {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, id)| id)
}

/// Acquisition priority of a candidate, or `None` when it is neither a qualifying
/// real unit nor a building.
///
/// 1. hostiles already targeting `me`; 2. military units; 3. civilians; 4. buildings.
fn priority_class(world: &World, entity: &Entity, me: EntityId) -> Option<u8> {
    let unit_def = if entity.unit.is_some() {
        world.data.unit(entity.def)
    } else {
        None
    };
    let building = entity.building.is_some() && world.data.building(entity.def).is_some();
    if unit_def.is_none() && !building {
        return None;
    }
    if entity
        .unit
        .as_ref()
        .is_some_and(|unit| unit.target == Some(me))
    {
        return Some(1);
    }
    if let Some(def) = unit_def {
        if def
            .tags
            .iter()
            .any(|tag| MILITARY_TAGS.contains(&tag.as_str()))
        {
            return Some(2);
        }
        if def
            .tags
            .iter()
            .any(|tag| CIVILIAN_TAGS.contains(&tag.as_str()))
            || CIVILIAN_KEYS.contains(&def.key.as_str())
        {
            return Some(3);
        }
        return None;
    }
    Some(4)
}
