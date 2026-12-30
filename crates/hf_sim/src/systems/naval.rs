//! Naval fishing (phase 14, task 13.2): fishing ships gather `deep_fish` or a
//! completed `fish_trap` and drop food at an own Harbor; land gatherers stay in
//! [`super::gather`].

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource};
use hf_data::Stat;

use crate::entity::{GatherPhase, Order, ResourceState, Route, UnitState};
use crate::event::SimEvent;
use crate::world::World;

/// Chebyshev tile distance at which a fishing ship reaches its node.
const NODE_REACH_TILES: i32 = 1;
/// Chebyshev tile radius searched for a replacement node of the same key.
const RETARGET_TILES: i32 = 8;
/// Squared drop-off reach, compared with squared footprint distances.
const DROP_REACH_SQ: i64 = 1_000_000;

/// Snapshot of the unit fields one fishing tick needs.
struct Context {
    unit_def: DefId,
    owner: PlayerId,
    pos: Pos,
    target: EntityId,
}

/// Snapshot of a water fish node.
struct TargetInfo {
    pos: Pos,
    key: String,
    rate: i64,
}

/// Runs one tick of fishing-ship gathering in entity slot order.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let data = &world.data;
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            let Some(unit) = entity.unit.as_ref() else {
                return false;
            };
            if unit.garrisoned.is_some() || !matches!(unit.order, Order::Gather { .. }) {
                return false;
            }
            data.unit(entity.def).is_some_and(|def| {
                def.tags.iter().any(|tag| tag == "ship")
                    && def.special.iter().any(|special| special == "fishing")
            })
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        process_unit(world, id, events);
    }
}

fn process_unit(world: &mut World, id: EntityId, events: &mut Vec<SimEvent>) {
    let Some(context) = unit_context(world, id) else {
        return;
    };
    let Some(phase) = gather_phase(world, id) else {
        idle_unit(world, id);
        return;
    };
    if phase == GatherPhase::ToDropoff {
        // A final full load may be delivered after its node was removed.
        let node_pos = target_info(world, context.target).map(|target| target.pos);
        deliver(world, id, &context, node_pos);
        return;
    }
    let Some(target) = target_info(world, context.target) else {
        idle_unit(world, id);
        return;
    };
    if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
        gather.target = context.target;
    }
    match phase {
        GatherPhase::ToNode | GatherPhase::BackToNode => {
            approach_node(world, id, context.pos, target.pos);
        }
        GatherPhase::Working => work(world, id, &context, &target, events),
        GatherPhase::ToDropoff => {}
    }
}

fn unit_context(world: &World, id: EntityId) -> Option<Context> {
    let entity = world.entities.get(id)?;
    let unit = entity.unit.as_ref()?;
    if unit.garrisoned.is_some() {
        return None;
    }
    let Order::Gather { target } = unit.order else {
        return None;
    };
    let def = world.data.unit(entity.def)?;
    if !def.tags.iter().any(|tag| tag == "ship")
        || !def.special.iter().any(|special| special == "fishing")
    {
        return None;
    }
    Some(Context {
        unit_def: entity.def,
        owner: entity.owner,
        pos: entity.pos,
        target,
    })
}

fn target_info(world: &World, target: EntityId) -> Option<TargetInfo> {
    let entity = world.entities.get(target)?;
    if entity.hp <= 0 {
        return None;
    }
    let resource = entity.resource.as_ref()?;
    let def = world.data.node(resource.node)?;
    if def.key != "deep_fish" && def.key != "fish_trap" {
        return None;
    }
    Some(TargetInfo {
        pos: entity.pos,
        key: def.key.clone(),
        rate: i64::from(def.rate_per_tick),
    })
}

fn approach_node(world: &mut World, id: EntityId, unit_pos: Pos, target_pos: Pos) {
    if unit_pos.chebyshev_tiles(target_pos) <= NODE_REACH_TILES {
        if let Some(unit) = unit_mut(world, id) {
            unit.moving = false;
            if let Some(gather) = unit.gather.as_mut() {
                gather.phase = GatherPhase::Working;
            }
        }
    } else {
        set_destination(world, id, target_pos, true);
    }
}

fn work(
    world: &mut World,
    id: EntityId,
    context: &Context,
    target: &TargetInfo,
    events: &mut Vec<SimEvent>,
) {
    let Some(carrying) = gather_carry(world, id) else {
        return;
    };
    let Some(unit_def) = world.data.unit(context.unit_def) else {
        return;
    };
    let carry_cap = i64::from(world.unit_stat(context.owner, unit_def, Stat::Carry)) * 1000;
    let gather_permille = world.gather_permille(context.owner, unit_def, &target.key);
    let rate = (target.rate * i64::from(gather_permille) / 1000).max(1);
    let Some(remaining) = resource(world, context.target).map(|r| r.remaining) else {
        idle_unit(world, id);
        return;
    };
    let take = rate
        .min(remaining.max(0))
        .min((carry_cap - carrying).max(0));
    if let Some(resource) = resource_mut(world, context.target) {
        resource.remaining -= take;
    }
    if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
        gather.carrying += take;
    }
    let remaining = resource(world, context.target).map_or(0, |r| r.remaining);
    if remaining == 0 {
        world.entities.remove(context.target);
        events.push(SimEvent::Died { id: context.target });
        match nearest_same_node(world, context.pos, &target.key) {
            Some(new_target) => retarget(world, id, new_target),
            None => {
                // Keep a full final load so the carry check below can deliver it
                // to the Harbor before the unit goes idle.
                let full = gather_carry(world, id).is_some_and(|load| load >= carry_cap);
                if !full {
                    idle_unit(world, id);
                    return;
                }
            }
        }
    }
    let Some((carrying, res)) = gather_load(world, id) else {
        return;
    };
    if carrying >= carry_cap {
        match nearest_dropoff(world, context.owner, context.pos, res) {
            Some((_, building_pos, _)) => start_dropoff(world, id, building_pos),
            None => idle_unit(world, id),
        }
    }
}

fn deliver(world: &mut World, id: EntityId, context: &Context, node_pos: Option<Pos>) {
    let Some((carrying, res)) = gather_load(world, id) else {
        return;
    };
    let Some((_, building_pos, dist_sq)) = nearest_dropoff(world, context.owner, context.pos, res)
    else {
        if node_pos.is_none() {
            idle_unit(world, id);
            return;
        }
        if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
            gather.phase = GatherPhase::ToNode;
        }
        return;
    };
    if dist_sq <= DROP_REACH_SQ {
        if let Some(player) = world.players.get_mut(context.owner.index()) {
            let bonus = i64::from(player.harvest_bonus_permille);
            player.resources[res.index()] += carrying * bonus / 1000;
        }
        match node_pos {
            Some(pos) => {
                set_destination(world, id, pos, true);
                if let Some(gather) = unit_mut(world, id).and_then(|unit| unit.gather.as_mut()) {
                    gather.carrying = 0;
                    gather.phase = GatherPhase::BackToNode;
                }
            }
            None => idle_unit(world, id),
        }
    } else if world
        .entities
        .get(id)
        .and_then(|entity| entity.unit.as_ref())
        .is_some_and(|unit| !unit.moving)
    {
        set_destination(world, id, building_pos, true);
    }
}

fn idle_unit(world: &mut World, id: EntityId) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    if let Some(unit) = unit_mut(world, id) {
        unit.order = Order::Idle;
        unit.gather = None;
        unit.moving = false;
        unit.dest = pos;
        unit.route = Route::None;
        unit.path.clear();
    }
}

fn retarget(world: &mut World, id: EntityId, new_target: EntityId) {
    if let Some(unit) = unit_mut(world, id) {
        unit.order = Order::Gather { target: new_target };
        unit.moving = false;
        unit.route = Route::None;
        unit.path.clear();
        if let Some(gather) = unit.gather.as_mut() {
            gather.target = new_target;
            gather.phase = GatherPhase::ToNode;
        }
    }
}

fn set_destination(world: &mut World, id: EntityId, dest: Pos, moving: bool) {
    if let Some(unit) = unit_mut(world, id) {
        if unit.dest != dest {
            unit.dest = dest;
            unit.route = Route::None;
            unit.path.clear();
        }
        unit.moving = moving;
    }
}

fn start_dropoff(world: &mut World, id: EntityId, building_pos: Pos) {
    if let Some(unit) = unit_mut(world, id) {
        if unit.dest != building_pos {
            unit.dest = building_pos;
            unit.route = Route::None;
            unit.path.clear();
        }
        unit.moving = true;
        if let Some(gather) = unit.gather.as_mut() {
            gather.phase = GatherPhase::ToDropoff;
        }
    }
}

fn nearest_same_node(world: &World, unit_pos: Pos, key: &str) -> Option<EntityId> {
    let mut best: Option<(i32, EntityId)> = None;
    for entity in world.entities.iter() {
        let Some(resource) = entity.resource.as_ref() else {
            continue;
        };
        let Some(def) = world.data.node(resource.node) else {
            continue;
        };
        if def.key != key {
            continue;
        }
        let dist = unit_pos.chebyshev_tiles(entity.pos);
        if dist > RETARGET_TILES {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_dist, best_id)) => {
                dist < best_dist || (dist == best_dist && entity.id < best_id)
            }
        };
        if better {
            best = Some((dist, entity.id));
        }
    }
    best.map(|(_, id)| id)
}

fn nearest_dropoff(
    world: &World,
    owner: PlayerId,
    unit_pos: Pos,
    res: Resource,
) -> Option<(EntityId, Pos, i64)> {
    let mut best: Option<(i64, EntityId, Pos)> = None;
    for entity in world.entities.iter() {
        if entity.owner != owner || entity.building.is_none() {
            continue;
        }
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        if !def.dropoff.contains(&res) {
            continue;
        }
        let dist_sq = footprint_dist_sq(unit_pos, entity.pos, def.w, def.h);
        let better = match best {
            None => true,
            Some((best_dist, best_id, _)) => {
                dist_sq < best_dist || (dist_sq == best_dist && entity.id < best_id)
            }
        };
        if better {
            best = Some((dist_sq, entity.id, entity.pos));
        }
    }
    best.map(|(dist_sq, id, pos)| (id, pos, dist_sq))
}

fn footprint_dist_sq(pos: Pos, building_pos: Pos, w: u8, h: u8) -> i64 {
    let w = i64::from(w);
    let h = i64::from(h);
    let px = i64::from(pos.x);
    let py = i64::from(pos.y);
    let origin_x = (i64::from(building_pos.x) - w * 500).div_euclid(1000);
    let origin_y = (i64::from(building_pos.y) - h * 500).div_euclid(1000);
    let x0 = origin_x * 1000;
    let x1 = (origin_x + w) * 1000;
    let y0 = origin_y * 1000;
    let y1 = (origin_y + h) * 1000;
    let dx = (x0 - px).max(0).max(px - x1);
    let dy = (y0 - py).max(0).max(py - y1);
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}

fn resource(world: &World, id: EntityId) -> Option<&ResourceState> {
    world.entities.get(id)?.resource.as_ref()
}

fn resource_mut(world: &mut World, id: EntityId) -> Option<&mut ResourceState> {
    world.entities.get_mut(id)?.resource.as_mut()
}

fn gather_phase(world: &World, id: EntityId) -> Option<GatherPhase> {
    let gather = world.entities.get(id)?.unit.as_ref()?.gather.as_ref()?;
    Some(gather.phase)
}

fn gather_load(world: &World, id: EntityId) -> Option<(i64, Resource)> {
    let gather = world.entities.get(id)?.unit.as_ref()?.gather.as_ref()?;
    Some((gather.carrying, gather.res))
}

fn gather_carry(world: &World, id: EntityId) -> Option<i64> {
    gather_load(world, id).map(|(carrying, _)| carrying)
}
