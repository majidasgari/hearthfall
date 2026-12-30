//! Lookup helpers for the gather system: target nodes, replacement nodes and
//! drop-off buildings with footprint-accurate distances.

use hf_core::{EntityId, PlayerId, Pos, Resource};

use crate::entity::{GatherPhase, Route};
use crate::event::SimEvent;
use crate::world::World;

/// Chebyshev tile radius searched for a replacement node of the same key.
const RETARGET_TILES: i32 = 8;
/// Timber paid by the field owner to reseed an emptied field.
const FIELD_RESEED_COST: i64 = 70_000;

/// Snapshot of a target node, used to run one unit's tick.
pub(super) struct TargetInfo {
    pub(super) pos: Pos,
    pub(super) key: String,
    pub(super) rate: i64,
    pub(super) live: bool,
}

/// Reads a target node, returning `None` when the target is gone, carries no
/// resource, or its node definition is missing.
pub(super) fn target_info(world: &World, target: EntityId) -> Option<TargetInfo> {
    let entity = world.entities.get(target)?;
    let resource = entity.resource.as_ref()?;
    let def = world.data.node(resource.node)?;
    Some(TargetInfo {
        pos: entity.pos,
        key: def.key.clone(),
        rate: i64::from(def.rate_per_tick),
        live: resource.animal,
    })
}

/// Removes `id` after recording its owner and definition in `dead_owners`.
pub(super) fn remove_recording_dead_owner(world: &mut World, id: EntityId) -> bool {
    let owner_def = world
        .entities
        .get(id)
        .map(|entity| (entity.owner, entity.def));
    if world.entities.remove(id).is_none() {
        return false;
    }
    if let Some((owner, def)) = owner_def {
        world.dead_owners.push((id, owner, def));
    }
    true
}

/// Turns an animal into a stationary carcass: zero hp, no longer an animal and
/// no leftover movement intent or routing.
pub(super) fn kill_animal(world: &mut World, id: EntityId) {
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    entity.hp = 0;
    if let Some(resource) = entity.resource.as_mut() {
        resource.animal = false;
    }
    if let Some(unit) = entity.unit.as_mut() {
        unit.moving = false;
        unit.route = Route::None;
        unit.path.clear();
    }
}

/// Nearest entity carrying a resource with `key` within eight tiles of the unit.
pub(super) fn nearest_same_node(world: &World, unit_pos: Pos, key: &str) -> Option<EntityId> {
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

/// Nearest own building accepting `res`, with the squared footprint distance.
pub(super) fn nearest_dropoff(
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

/// Starts the trip to a drop-off building from a full load.
pub(super) fn start_dropoff(world: &mut World, id: EntityId, building_pos: Pos) {
    if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
        unit.dest = building_pos;
        unit.moving = true;
        unit.route = Route::None;
        unit.path.clear();
        if let Some(gather) = unit.gather.as_mut() {
            gather.phase = GatherPhase::ToDropoff;
        }
    }
}

/// Deducts the field reseed cost from `payer`'s timber; `false` if unaffordable.
pub(super) fn pay_field_reseed(world: &mut World, payer: PlayerId) -> bool {
    let Some(player) = world.players.get_mut(payer.index()) else {
        return false;
    };
    let timber = Resource::Timber.index();
    if player.resources[timber] < FIELD_RESEED_COST {
        return false;
    }
    player.resources[timber] -= FIELD_RESEED_COST;
    true
}

/// Squared Euclidean distance from `pos` to a building's footprint rectangle.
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

/// Credits `carrying` (times the owner's harvest bonus) at a drop-off and emits
/// `Deposited`; returns the credited amount.
pub(crate) fn deposit(
    world: &mut World,
    owner: PlayerId,
    res: Resource,
    carrying: i64,
    events: &mut Vec<SimEvent>,
) -> i64 {
    let deposited = {
        let mut deposited = carrying;
        if let Some(player) = world.players.get_mut(owner.index()) {
            let bonus = i64::from(player.harvest_bonus_permille);
            deposited = carrying * bonus / 1000;
            player.resources[res.index()] += deposited;
        }
        deposited
    };
    events.push(SimEvent::Deposited {
        player: owner,
        res,
        amount: deposited,
    });
    deposited
}
