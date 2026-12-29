//! Garrison, Town Bell, garrison healing and death ejection (phase 13, task 12.3).

use hf_core::consts::TILE_POS;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_data::Stat;

use crate::entity::{Entity, Order, Route};
use crate::world::{World, building_footprint, building_origin};

/// Special tag that keeps a unit (the Ram) out of garrisons.
const CARRY_INFANTRY: &str = "carry_infantry";
/// Tag of the civilian units the Town Bell gathers.
const CIVILIAN_TAG: &str = "civilian";
/// Chebyshev tiles from the target footprint within which a unit may enter.
const GARRISON_REACH: i32 = 2;
/// Chebyshev tiles from the hall footprint that the Town Bell reaches.
const TOWN_BELL_REACH: i32 = 12;
/// Position units between ejected units in the 3-wide formation.
const EJECT_SPACING: i32 = 300;
/// Ticks between one-point heals.
const HEAL_TICKS: u8 = 10;

/// Rectangle of tiles covered by a building footprint.
struct Footprint {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl Footprint {
    /// Footprint of a building, or `None` when it has no building definition.
    fn of(world: &World, building: EntityId) -> Option<Self> {
        let entity = world.entities.get(building)?;
        let def = world.data.building(entity.def)?;
        let origin = building_origin(def, entity.pos)?;
        let (top_left, bottom_right) = building_footprint(def, origin);
        Some(Self {
            min_x: top_left.x.into(),
            min_y: top_left.y.into(),
            max_x: bottom_right.x.into(),
            max_y: bottom_right.y.into(),
        })
    }

    /// Chebyshev tile distance from `tile` to the nearest footprint tile.
    fn distance(&self, tile: Tile) -> i32 {
        let x = i32::from(tile.x);
        let y = i32::from(tile.y);
        let dx = (self.min_x - x).max(x - self.max_x).max(0);
        let dy = (self.min_y - y).max(y - self.max_y).max(0);
        dx.max(dy)
    }
}

/// A complete own building that accepts units, with its capacity.
struct GarrisonSite {
    pos: Pos,
    capacity: usize,
    footprint: Footprint,
}

/// Validates a Garrison or Town Bell target: own, complete, `garrison > 0`.
fn garrison_site(world: &World, issuer: PlayerId, building: EntityId) -> Option<GarrisonSite> {
    let entity = world.entities.get(building)?;
    let state = entity.building.as_ref()?;
    let def = world.data.building(entity.def)?;
    if entity.owner != issuer || !state.is_complete() || def.garrison == 0 {
        return None;
    }
    Some(GarrisonSite {
        pos: entity.pos,
        capacity: usize::from(def.garrison),
        footprint: Footprint::of(world, building)?,
    })
}

/// Position of a unit that may be ordered into a garrison.
///
/// Owned, live real unit, not already garrisoned and not a Ram.
fn garrisonable_position(world: &World, issuer: PlayerId, unit: EntityId) -> Option<Pos> {
    let entity = world.entities.get(unit)?;
    let state = entity.unit.as_ref()?;
    let def = world.data.unit(entity.def)?;
    if entity.owner != issuer || entity.hp <= 0 || state.garrisoned.is_some() {
        return None;
    }
    if def.special.iter().any(|special| special == CARRY_INFANTRY) {
        return None;
    }
    Some(entity.pos)
}

/// Number of units currently listed in a building's garrison.
fn garrison_len(world: &World, building: EntityId) -> usize {
    world
        .entities
        .get(building)
        .and_then(|entity| entity.building.as_ref())
        .map_or(0, |state| state.garrison.len())
}

/// Takes one eligible unit into `building`, saving its order and gathering state.
fn enter_garrison(world: &mut World, building: EntityId, building_pos: Pos, unit_id: EntityId) {
    let Some(entity) = world.entities.get_mut(unit_id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    let saved = unit.order;
    if !matches!(saved, Order::Gather { .. }) {
        unit.gather = None;
    }
    unit.saved_order = Some(saved);
    unit.order = Order::Idle;
    unit.garrisoned = Some(building);
    unit.moving = false;
    unit.dest = building_pos;
    unit.route = Route::None;
    unit.path.clear();
    unit.target = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
    entity.pos = building_pos;
    if let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|e| e.building.as_mut())
    {
        state.garrison.push(unit_id);
    }
}

/// `Command::Garrison`: up to capacity from the listed owner's nearby units.
pub fn garrison_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
) -> bool {
    let Some(site) = garrison_site(world, issuer, target) else {
        return false;
    };
    let mut seen: Vec<EntityId> = Vec::new();
    let mut entered = false;
    for &unit_id in units {
        if seen.contains(&unit_id) {
            continue;
        }
        seen.push(unit_id);
        if garrison_len(world, target) >= site.capacity {
            break;
        }
        let Some(pos) = garrisonable_position(world, issuer, unit_id) else {
            continue;
        };
        if site.footprint.distance(pos.tile()) > GARRISON_REACH {
            continue;
        }
        enter_garrison(world, target, site.pos, unit_id);
        entered = true;
    }
    entered
}

/// `Command::Ungarrison`: eject an owned building's occupants back to its spawn point.
pub fn ungarrison_command(world: &mut World, issuer: PlayerId, building: EntityId) -> bool {
    ungarrison_owned(world, issuer, building)
}

/// True for an owned live real civilian unit under `issuer`.
fn bell_candidate(world: &World, issuer: PlayerId, entity: &Entity) -> bool {
    if entity.owner != issuer || entity.hp <= 0 {
        return false;
    }
    let Some(state) = entity.unit.as_ref() else {
        return false;
    };
    if state.garrisoned.is_some() || !matches!(state.order, Order::Gather { .. } | Order::Idle) {
        return false;
    }
    let Some(def) = world.data.unit(entity.def) else {
        return false;
    };
    def.tags.iter().any(|tag| tag == CIVILIAN_TAG)
        && !def.special.iter().any(|special| special == CARRY_INFANTRY)
}

/// `Command::TownBell`: ring gathers nearby civilians into the hall; unring ejects all.
pub fn town_bell_command(world: &mut World, issuer: PlayerId, hall: EntityId, ring: bool) -> bool {
    if !ring {
        return ungarrison_owned(world, issuer, hall);
    }
    let Some(site) = garrison_site(world, issuer, hall) else {
        return false;
    };
    let candidates: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| bell_candidate(world, issuer, entity))
        .map(|entity| entity.id)
        .collect();
    let mut changed = false;
    for unit_id in candidates {
        if garrison_len(world, hall) >= site.capacity {
            break;
        }
        let Some(pos) = garrisonable_position(world, issuer, unit_id) else {
            continue;
        };
        if site.footprint.distance(pos.tile()) > TOWN_BELL_REACH {
            continue;
        }
        enter_garrison(world, hall, site.pos, unit_id);
        changed = true;
    }
    changed
}

/// Validates an ungarrison-style command and ejects into the building's spawn point.
fn ungarrison_owned(world: &mut World, issuer: PlayerId, building: EntityId) -> bool {
    let Some(entity) = world.entities.get(building) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some(state) = entity.building.as_ref() else {
        return false;
    };
    if state.garrison.is_empty() {
        return false;
    }
    let Some(spawn) = world.spawn_point_for(building) else {
        return false;
    };
    eject_occupants(world, building, spawn)
}

/// Ejects every occupant of `building` to `spawn`, restoring their saved orders.
///
/// Occupants are spread in a deterministic 3-wide formation 300 position units
/// apart, clamped on-map. Returns true when at least one occupant was ejected.
fn eject_occupants(world: &mut World, building: EntityId, spawn: Pos) -> bool {
    let listed: Vec<EntityId> = world
        .entities
        .get(building)
        .and_then(|entity| entity.building.as_ref())
        .map(|state| state.garrison.clone())
        .unwrap_or_default();
    if let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|e| e.building.as_mut())
    {
        state.garrison.clear();
    }
    let mut slot = 0usize;
    let mut ejected = false;
    for unit_id in listed {
        let pos = clamp_to_map(world, formation_position(spawn, slot));
        let Some(entity) = world.entities.get_mut(unit_id) else {
            continue;
        };
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        if unit.garrisoned != Some(building) {
            continue;
        }
        let order = unit.saved_order.take().unwrap_or(Order::Idle);
        unit.order = order;
        if !matches!(order, Order::Gather { .. }) {
            unit.gather = None;
        }
        unit.garrisoned = None;
        unit.dest = pos;
        unit.moving = false;
        unit.route = Route::None;
        unit.path.clear();
        unit.target = None;
        unit.wait_ticks = 0;
        unit.repaths = 0;
        entity.pos = pos;
        slot += 1;
        ejected = true;
    }
    ejected
}

/// Position of formation slot `slot` around `spawn`.
fn formation_position(spawn: Pos, slot: usize) -> Pos {
    let column = (slot % 3) as i32 - 1;
    let row = (slot / 3) as i32;
    Pos::new(
        spawn.x + column * EJECT_SPACING,
        spawn.y + row * EJECT_SPACING,
    )
}

/// Clamps a position into the map rectangle.
fn clamp_to_map(world: &World, pos: Pos) -> Pos {
    let max_x = (i32::from(world.map.width()) * TILE_POS - 1).max(0);
    let max_y = (i32::from(world.map.height()) * TILE_POS - 1).max(0);
    Pos::new(pos.x.clamp(0, max_x), pos.y.clamp(0, max_y))
}

/// Ejects all occupants of a dying building; they survive near its spawn point.
pub fn eject_before_death(world: &mut World, building: EntityId) {
    let Some(entity) = world.entities.get(building) else {
        return;
    };
    let Some(state) = entity.building.as_ref() else {
        return;
    };
    if state.garrison.is_empty() {
        return;
    }
    let Some(spawn) = world.spawn_point_for(building) else {
        return;
    };
    eject_occupants(world, building, spawn);
}

/// Per-tick stale-garrison cleanup and healing.
pub fn run(world: &mut World) {
    let buildings: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|e| e.building.as_ref().is_some_and(|b| !b.garrison.is_empty()))
        .map(|entity| entity.id)
        .collect();
    for building in buildings {
        clean_and_heal(world, building);
    }
}

/// Drops stale garrison entries and heals live occupants every ten ticks.
fn clean_and_heal(world: &mut World, building: EntityId) {
    let Some(entity) = world.entities.get(building) else {
        return;
    };
    let Some(state) = entity.building.as_ref() else {
        return;
    };
    let (complete, heal_acc) = (state.is_complete() && entity.hp > 0, state.heal_acc);
    let listed = state.garrison.clone();
    let live: Vec<EntityId> = listed
        .into_iter()
        .filter(|&unit_id| {
            world
                .entities
                .get(unit_id)
                .and_then(|entity| entity.unit.as_ref())
                .is_some_and(|unit| unit.garrisoned == Some(building))
        })
        .collect();
    let mut acc = heal_acc;
    let mut heal = false;
    if complete && !live.is_empty() {
        acc = acc.saturating_add(1);
        if acc >= HEAL_TICKS {
            acc -= HEAL_TICKS;
            heal = true;
        }
    }
    if heal {
        for &unit_id in &live {
            heal_one(world, unit_id);
        }
    }
    if let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|e| e.building.as_mut())
    {
        state.garrison = live;
        state.heal_acc = acc;
    }
}

/// Adds one hit point to a live unit, capped at its modified maximum.
fn heal_one(world: &mut World, unit_id: EntityId) {
    let Some((owner, def_id, hp)) = world.entities.get(unit_id).and_then(|entity| {
        (entity.hp > 0 && entity.unit.is_some()).then_some((entity.owner, entity.def, entity.hp))
    }) else {
        return;
    };
    let Some(def) = world.data.unit(def_id) else {
        return;
    };
    let max_hp = world.unit_stat(owner, def, Stat::Hp);
    if hp < max_hp
        && let Some(entity) = world.entities.get_mut(unit_id)
    {
        entity.hp = hp + 1;
    }
}
