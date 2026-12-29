//! Chaplain conversion (task 14.1).

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::{Stat, UnitDef};

use crate::entity::UnitState;
use crate::event::SimEvent;
use crate::world::World;

/// Conversion reach in position units (8 tiles).
const CONVERT_RANGE: i64 = 8_000;
/// Base faith cooldown after an attempt: 1200 ticks (60 s).
const BASE_RECHARGE_TICKS: i64 = 1_200;
/// Rolled conversion duration bounds in milliseconds (inclusive).
const MIN_ROLL_MS: i32 = 4_000;
const MAX_ROLL_MS: i32 = 10_000;
/// Milliseconds per tick.
const MS_PER_TICK: i64 = 50;

/// Advances and starts chaplain conversion attempts.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.hp > 0
                && entity.resource.is_none()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| has_special(def, "convert"))
        })
        .map(|entity| entity.id)
        .collect();
    for &id in &ids {
        if let Some(unit) = unit_mut(world, id)
            && unit.faith_cd > 0
        {
            unit.faith_cd -= 1;
        }
    }
    for id in ids {
        process(world, events, id);
    }
}

/// Values a chaplain's tick needs, read before any mutation.
struct Snapshot {
    owner: PlayerId,
    pos: Pos,
    faith_cd: u32,
    progress: u32,
    target: Option<EntityId>,
    recharge: u32,
    permille: i32,
}

fn snapshot(world: &World, id: EntityId) -> Option<Snapshot> {
    let entity = world.entities.get(id)?;
    if entity.hp <= 0 {
        return None;
    }
    let unit = entity.unit.as_ref()?;
    if unit.garrisoned.is_some() {
        return None;
    }
    let def = world.data.unit(entity.def)?;
    let recharge_permille = world
        .unit_stat(entity.owner, def, Stat::FaithRechargePermille)
        .max(1);
    let recharge = (BASE_RECHARGE_TICKS * i64::from(recharge_permille) / 1000).max(1) as u32;
    let permille = world
        .unit_stat(entity.owner, def, Stat::ConversionPermille)
        .max(1);
    Some(Snapshot {
        owner: entity.owner,
        pos: entity.pos,
        faith_cd: unit.faith_cd,
        progress: unit.convert_progress,
        target: unit.target,
        recharge,
        permille,
    })
}

fn process(world: &mut World, events: &mut Vec<SimEvent>, id: EntityId) {
    let Some(info) = snapshot(world, id) else {
        return;
    };
    let Some(target) = info.target else {
        if info.progress > 0 {
            reset_progress(world, id);
        }
        return;
    };
    let valid = valid_target(world, info.owner, info.pos, target);
    if info.progress > 0 {
        if !valid {
            reset_progress(world, id);
            return;
        }
        if info.progress > 1 {
            if let Some(unit) = unit_mut(world, id) {
                unit.convert_progress = info.progress - 1;
            }
            return;
        }
        complete(world, events, id, info.owner, target, info.recharge);
        return;
    }
    if info.faith_cd > 0 || !valid {
        return;
    }
    if immune_or_resists(world, info.owner, target) {
        if let Some(unit) = unit_mut(world, id) {
            unit.faith_cd = info.recharge;
        }
        return;
    }
    let ms = world.rng.range(MIN_ROLL_MS, MAX_ROLL_MS);
    let ticks = ((i64::from(ms) * i64::from(info.permille) / 1000) / MS_PER_TICK).max(1) as u32;
    if let Some(unit) = unit_mut(world, id) {
        unit.convert_progress = ticks;
    }
}

fn valid_target(world: &World, owner: PlayerId, pos: Pos, target: EntityId) -> bool {
    let Some(entity) = world.entities.get(target) else {
        return false;
    };
    entity.hp > 0
        && world.hostile(owner, entity.owner)
        && pos.dist(entity.pos) <= CONVERT_RANGE
        && (world.data.unit(entity.def).is_some() || world.data.building(entity.def).is_some())
}

/// Checks target immunities and `steadfast_heart`; a `true` result consumes the
/// attempt without rolling the RNG.
fn immune_or_resists(world: &World, owner: PlayerId, target: EntityId) -> bool {
    let Some(entity) = world.entities.get(target) else {
        return true;
    };
    let target_owner = entity.owner;
    let is_building = entity.building.is_some() || world.data.building(entity.def).is_some();
    if is_building && !has_tech_key(world, owner, "building_conversion") {
        return true;
    }
    if let Some(def) = world.data.unit(entity.def) {
        if def.tags.iter().any(|tag| tag == "monarch") {
            return true;
        }
        if def.tags.iter().any(|tag| tag == "siege")
            && !has_tech_key(world, owner, "siege_conversion")
        {
            return true;
        }
    }
    world.data.tech_key("steadfast_heart").is_some_and(|tech| {
        world
            .player(target_owner)
            .is_some_and(|player| player.active)
            && world.has_tech(target_owner, tech)
    })
}

fn has_tech_key(world: &World, owner: PlayerId, key: &str) -> bool {
    world
        .data
        .tech_key(key)
        .is_some_and(|tech| world.has_tech(owner, tech))
}

fn complete(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    chaplain: EntityId,
    new_owner: PlayerId,
    target: EntityId,
    recharge: u32,
) {
    let Some(old_owner) = world.entities.get(target).map(|entity| entity.owner) else {
        reset_progress(world, chaplain);
        return;
    };
    if let Some(entity) = world.entities.get_mut(target) {
        entity.owner = new_owner;
    }
    crate::systems::relic::on_building_converted(world, target, old_owner, new_owner);
    events.push(SimEvent::Converted {
        target,
        by: chaplain,
    });
    if let Some(unit) = unit_mut(world, chaplain) {
        unit.convert_progress = 0;
        unit.faith_cd = recharge;
    }
}

fn reset_progress(world: &mut World, id: EntityId) {
    if let Some(unit) = unit_mut(world, id) {
        unit.convert_progress = 0;
    }
}

fn has_special(def: &UnitDef, key: &str) -> bool {
    def.special.iter().any(|special| special == key)
}

fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}
