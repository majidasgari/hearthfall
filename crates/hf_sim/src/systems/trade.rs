//! Trade wagon and trade barge routes (task 14.4).
//!
//! A trade unit shuttles between its home building and the nearest allied or
//! own building of the matching type, paying gold to its owner on each arrival
//! at the far building only.

use hf_core::{EntityId, PlayerId, Pos, Resource};

use crate::entity::{Order, Route, UnitState};
use crate::event::SimEvent;
use crate::world::World;

/// Squared position-unit reach for arriving at a building footprint (1 tile).
const TRADE_REACH_SQ: i64 = 1_000_000;
/// Minimum credited trade distance in tiles.
const MIN_DISTANCE_TILES: i32 = 10;
/// Gold thousandths paid per tile of trade distance.
const GOLD_PER_TILE: i64 = 300;

/// Runs one tick of trade journeys.
pub fn run(world: &mut World, _events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.is_some()
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.special.iter().any(|s| s == "trade"))
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        process_unit(world, id);
    }
}

/// Building facts needed by trade logic.
struct BuildingInfo {
    owner: PlayerId,
    pos: Pos,
    w: u8,
    h: u8,
}

/// Read a live, complete building with the expected key.
fn building_info(world: &World, id: EntityId, key: &str) -> Option<BuildingInfo> {
    let entity = world.entities.get(id)?;
    if !entity.building.as_ref().is_some_and(|b| b.is_complete()) {
        return None;
    }
    let def = world.data.building(entity.def)?;
    if def.key != key {
        return None;
    }
    Some(BuildingInfo {
        owner: entity.owner,
        pos: entity.pos,
        w: def.w,
        h: def.h,
    })
}

/// Runs one trade unit's tick.
fn process_unit(world: &mut World, id: EntityId) {
    let Some(entity) = world.entities.get(id) else {
        return;
    };
    if entity.hp <= 0 {
        return;
    }
    let Some(unit) = entity.unit.as_ref() else {
        return;
    };
    if !matches!(unit.order, Order::Gather { .. })
        || unit.gather.is_none()
        || unit.garrisoned.is_some()
    {
        return;
    }
    let Some(unit_def) = world.data.unit(entity.def) else {
        return;
    };
    let owner = entity.owner;
    let unit_pos = entity.pos;
    let home_id = unit.trade_home;
    let expected_key = if crate::gather_rules::is_ship(unit_def) {
        "harbor"
    } else {
        "market"
    };

    // The home building must be an own, complete building of the right type.
    let Some(home_id) = home_id else {
        stop_trading(world, id);
        return;
    };
    let Some(home) = building_info(world, home_id, expected_key) else {
        stop_trading(world, id);
        return;
    };
    if home.owner != owner {
        stop_trading(world, id);
        return;
    }

    // Keep a stored far building while it stays eligible; otherwise pick nearest.
    let stored_far = world
        .entities
        .get(id)
        .and_then(|e| e.unit.as_ref())
        .and_then(|u| u.trade_far);
    let far = match stored_far {
        Some(far_id) if far_id != home_id => building_info(world, far_id, expected_key)
            .filter(|far| world.allied(owner, far.owner))
            .map(|info| (far_id, info)),
        _ => None,
    };
    let far = match far {
        Some(found) => Some(found),
        None => {
            let picked = nearest_far(world, owner, home_id, home.pos, expected_key);
            if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
                unit.trade_far = picked.as_ref().map(|(far_id, _)| *far_id);
            }
            picked
        }
    };

    let Some((far_id, far)) = far else {
        // No eligible market: wait at home and retry next tick without paying.
        if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
            unit.trade_leg = 0;
            let at_home = reached(unit_pos, &home);
            set_destination(unit, home.pos, !at_home);
        }
        return;
    };

    let leg = world
        .entities
        .get(id)
        .and_then(|e| e.unit.as_ref())
        .map_or(0, |u| u.trade_leg);
    if leg == 1 {
        // Returning home.
        if reached(unit_pos, &home) {
            if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
                unit.trade_leg = 0;
                set_destination(unit, far.pos, true);
            }
        } else if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
            unit.trade_leg = 1;
            set_destination(unit, home.pos, true);
        }
        return;
    }

    // Outbound to the far building.
    if reached(unit_pos, &far) {
        let distance = tile_distance(home.pos, far.pos).max(MIN_DISTANCE_TILES);
        let permille = i64::from(world.trade_gold_permille(owner).max(0));
        let amount = i64::from(distance) * GOLD_PER_TILE * permille / 1000;
        credit_gold(world, owner, amount);
        if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
            unit.trade_far = Some(far_id);
            unit.trade_leg = 1;
            set_destination(unit, home.pos, true);
        }
    } else if let Some(unit) = world.entities.get_mut(id).and_then(|e| e.unit.as_mut()) {
        unit.trade_leg = 0;
        set_destination(unit, far.pos, true);
    }
}

/// Nearest allied-or-own eligible building to `home_pos`, excluding `home_id`.
fn nearest_far(
    world: &World,
    owner: PlayerId,
    home_id: EntityId,
    home_pos: Pos,
    key: &str,
) -> Option<(EntityId, BuildingInfo)> {
    let ids: Vec<EntityId> = world.entities.iter().map(|e| e.id).collect();
    let mut best: Option<(i32, EntityId, BuildingInfo)> = None;
    for id in ids {
        if id == home_id {
            continue;
        }
        let Some(info) = building_info(world, id, key) else {
            continue;
        };
        if !world.allied(owner, info.owner) {
            continue;
        }
        let dist = tile_distance(home_pos, info.pos);
        let better = match &best {
            None => true,
            Some((best_dist, best_id, _)) => {
                dist < *best_dist || (dist == *best_dist && id < *best_id)
            }
        };
        if better {
            best = Some((dist, id, info));
        }
    }
    best.map(|(_, id, info)| (id, info))
}

/// Chebyshev distance in tiles between two building positions' tiles.
fn tile_distance(a: Pos, b: Pos) -> i32 {
    Pos::tile_center(a.tile()).chebyshev_tiles(Pos::tile_center(b.tile()))
}

/// True when `pos` is within one tile of the building footprint.
fn reached(pos: Pos, building: &BuildingInfo) -> bool {
    footprint_dist_sq(pos, building) <= TRADE_REACH_SQ
}

/// Squared Euclidean distance from `pos` to a building footprint rectangle.
fn footprint_dist_sq(pos: Pos, building: &BuildingInfo) -> i64 {
    let w = i64::from(building.w);
    let h = i64::from(building.h);
    let px = i64::from(pos.x);
    let py = i64::from(pos.y);
    let origin_x = (i64::from(building.pos.x) - w * 500).div_euclid(1000);
    let origin_y = (i64::from(building.pos.y) - h * 500).div_euclid(1000);
    let x0 = origin_x * 1000;
    let x1 = (origin_x + w) * 1000;
    let y0 = origin_y * 1000;
    let y1 = (origin_y + h) * 1000;
    let dx = (x0 - px).max(0).max(px - x1);
    let dy = (y0 - py).max(0).max(py - y1);
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

/// Sets travel intent, resetting routing when the destination changes.
fn set_destination(unit: &mut UnitState, dest: Pos, moving: bool) {
    if unit.dest != dest {
        unit.dest = dest;
        unit.route = Route::None;
        unit.path.clear();
        unit.wait_ticks = 0;
        unit.repaths = 0;
    }
    unit.moving = moving;
}

/// Pays `amount` gold thousandths to `owner`.
fn credit_gold(world: &mut World, owner: PlayerId, amount: i64) {
    if let Some(player) = world.players.get_mut(owner.index()) {
        let gold = Resource::Gold.index();
        player.resources[gold] = player.resources[gold].saturating_add(amount);
    }
}

/// Stops trading and idles the unit at its current position.
fn stop_trading(world: &mut World, id: EntityId) {
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let pos = entity.pos;
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    unit.order = Order::Idle;
    unit.gather = None;
    unit.trade_home = None;
    unit.trade_far = None;
    unit.trade_leg = 0;
    unit.moving = false;
    unit.dest = pos;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
}
