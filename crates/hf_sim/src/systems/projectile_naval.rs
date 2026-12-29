//! Naval projectile helpers: ship projectile kinds and the Powder Raft trigger.

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::{Stat, UnitDef};

use crate::entity::Order;
use crate::event::SimEvent;
use crate::world::World;

use super::{ProjectileKind, fire};

/// Picks the projectile kind a unit fires from its definition.
pub(super) fn kind_for(def: &UnitDef) -> ProjectileKind {
    let has = |tag: &str| def.special.iter().any(|special| special == tag);
    if has("self_destruct") {
        ProjectileKind::PowderBurst
    } else if has("splash_area") || has("friendly_fire") {
        ProjectileKind::Boulder
    } else if has("pierce_line") {
        ProjectileKind::Bolt
    } else if def.key == "great_sling" || has("deploy") {
        ProjectileKind::Stone
    } else if def.key == "fireship" {
        ProjectileKind::Fire
    } else if def.key == "gunner"
        || def.key == "bombard"
        || def.key == "gun_carrack"
        || has("splash")
    {
        ProjectileKind::Bullet
    } else {
        ProjectileKind::Arrow
    }
}

/// Detonates every self-destructing unit ordered to Move within 1 tile of a
/// hostile ship. Runs before in-flight projectiles so the burst resolves in the
/// same tick.
pub(super) fn trigger_powder_rafts(world: &mut World, events: &mut Vec<SimEvent>) {
    let mut rafts: Vec<(EntityId, PlayerId, Pos, i32)> = Vec::new();
    for entity in world.entities.iter() {
        if entity.hp <= 0 {
            continue;
        }
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        if unit.garrisoned.is_some() || !matches!(unit.order, Order::Move { .. }) {
            continue;
        }
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        if !def.special.iter().any(|tag| tag == "self_destruct") {
            continue;
        }
        let attack = world.unit_stat(entity.owner, def, Stat::Attack);
        rafts.push((entity.id, entity.owner, entity.pos, attack));
    }
    for (raft, owner, pos, attack) in rafts {
        if !world.entities.get(raft).is_some_and(|entity| entity.hp > 0) {
            continue;
        }
        let mut best: Option<(i64, EntityId)> = None;
        for ship in world.entities.iter() {
            if ship.hp <= 0 || ship.unit.is_none() || !world.hostile(owner, ship.owner) {
                continue;
            }
            let is_ship = world
                .data
                .unit(ship.def)
                .is_some_and(|def| def.tags.iter().any(|tag| tag == "ship"));
            if !is_ship || pos.chebyshev_tiles(ship.pos) > 1 {
                continue;
            }
            let candidate = (pos.dist(ship.pos), ship.id);
            if best.is_none_or(|current| candidate < current) {
                best = Some(candidate);
            }
        }
        let Some((_, ship)) = best else {
            continue;
        };
        fire(world, events, raft, ship, attack);
        if let Some(entity) = world.entities.get_mut(raft) {
            entity.hp = 0;
            if let Some(unit) = entity.unit.as_mut() {
                unit.target = None;
                unit.order = Order::Idle;
                unit.moving = false;
                unit.dest = pos;
            }
        }
    }
}
