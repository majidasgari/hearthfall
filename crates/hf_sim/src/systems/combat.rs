//! Melee attacks, attack cooldowns and ranged fire orders.

use hf_core::{EntityId, PlayerId, Pos};
use hf_data::{Stat, UnitDef};

use crate::entity::{Order, Route};
use crate::event::SimEvent;
use crate::systems::{faction, projectile, stance};
use crate::world::World;

/// Ticks until the next shot for a unit with definition `def`.
fn reload_ticks(world: &World, owner: PlayerId, def: &UnitDef) -> u32 {
    (world.unit_stat(owner, def, Stat::ReloadPermille) / 50).max(1) as u32
}

fn has_special(def: &UnitDef, key: &str) -> bool {
    def.special.iter().any(|special| special.as_str() == key)
}

/// Runs one combat tick.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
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
    for &id in &ids {
        if let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
            && unit.attack_cd > 0
        {
            unit.attack_cd -= 1;
        }
    }
    for &id in &ids {
        process_unit(world, events, id, &ids);
    }
}

/// Returns `(position, target_radius)` for a hostile live target.
fn resolve_target(world: &World, owner: PlayerId, target: EntityId) -> Option<(Pos, i64)> {
    let entity = world.entities.get(target)?;
    if entity.hp <= 0 || !world.hostile(owner, entity.owner) {
        return None;
    }
    if entity
        .unit
        .as_ref()
        .is_some_and(|unit| unit.garrisoned.is_some())
    {
        return None;
    }
    let radius = if entity.unit.is_some() {
        300
    } else if let Some(building) = world.data.building(entity.def) {
        i64::from(building.w.max(building.h)) * 500
    } else {
        300
    };
    Some((entity.pos, radius))
}

/// Clears a target that no longer exists, is dead or is not hostile.
fn clear_invalid_target(world: &mut World, id: EntityId, pos: Pos, order: Order, had_target: bool) {
    let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    else {
        return;
    };
    match order {
        Order::Attack { .. } => {
            unit.order = Order::Idle;
            unit.target = None;
            unit.moving = false;
            unit.dest = pos;
            unit.route = Route::None;
            unit.path.clear();
            unit.wait_ticks = 0;
            unit.repaths = 0;
        }
        Order::Idle => {
            if had_target {
                unit.target = None;
                unit.moving = false;
                unit.dest = pos;
            }
        }
        _ => unit.target = None,
    }
}

fn stop_moving(world: &mut World, id: EntityId, pos: Pos) {
    if let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.moving = false;
        unit.dest = pos;
    }
}

fn process_unit(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    id: EntityId,
    unit_ids: &[EntityId],
) {
    let Some(entity) = world.entities.get(id) else {
        return;
    };
    // An entity killed earlier this tick must not act before death removes it.
    if entity.hp <= 0 {
        return;
    }
    let pos = entity.pos;
    let owner = entity.owner;
    let Some(unit) = entity.unit.as_ref() else {
        return;
    };
    let order = unit.order;
    let stored_target = unit.target;
    let unit_stance = unit.stance;
    let attack_cd = unit.attack_cd;
    let deployed = unit.deployed;
    let deploy_ticks = unit.deploy_ticks;
    let Some(def) = world.data.unit(entity.def) else {
        return;
    };
    if has_special(def, "convert") {
        return;
    }
    let range = world.unit_stat(owner, def, Stat::RangeTiles).max(0);
    let min_range = def.min_range;
    let splash = has_special(def, "splash");
    let slow = has_special(def, "slow");
    let charge = has_special(def, "charge");
    let self_destruct = has_special(def, "self_destruct");
    let deployable = has_special(def, "deploy");
    let base_attack = world.unit_stat(owner, def, Stat::Attack);
    let reload = reload_ticks(world, owner, def);

    let explicit_attack = match order {
        Order::Attack { target } => Some(target),
        _ => None,
    };
    // NoAttack may only fight a target named by an explicit Attack order; a
    // stale stored target must never be used for any other order.
    let requested = if stance::may_acquire(unit_stance) {
        stored_target.or(explicit_attack)
    } else {
        explicit_attack
    };
    let resolved = requested.and_then(|target_id| {
        let (target_pos, target_radius) = resolve_target(world, owner, target_id)?;
        Some((target_id, target_pos, target_radius))
    });
    let Some((target_id, target_pos, target_radius)) = resolved else {
        clear_invalid_target(world, id, pos, order, requested.is_some());
        return;
    };
    if base_attack <= 0 {
        clear_invalid_target(world, id, pos, order, true);
        return;
    }

    let ranged = def.range > 0;
    let base_reach = if ranged { i64::from(range) * 1000 } else { 800 };
    let reach = base_reach + target_radius;
    let min_reach = i64::from(min_range) * 1000;
    let distance = pos.dist(target_pos);

    // A deploying unit may neither move nor fire until its deployment finishes.
    if deploy_ticks > 0 {
        stop_moving(world, id, pos);
        return;
    }

    if distance > reach {
        let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
        else {
            return;
        };
        if stance::may_chase(unit_stance) {
            let destination_changed = unit.dest.tile() != target_pos.tile();
            unit.moving = true;
            unit.dest = target_pos;
            if destination_changed {
                unit.route = Route::None;
                unit.path.clear();
                unit.wait_ticks = 0;
                unit.repaths = 0;
            }
        } else {
            unit.moving = false;
            unit.dest = pos;
        }
        return;
    }
    if distance < min_reach {
        stop_moving(world, id, pos);
        return;
    }

    // In reach: stand still, fire when the cooldown is ready.
    stop_moving(world, id, pos);
    if attack_cd != 0 {
        return;
    }
    // A Great Sling must finish deploying before it may fire.
    if deployable && !deployed {
        return;
    }
    // Classify by the base definition so range bonuses never turn melee units
    // (e.g. the Ram after Long Barrels) into projectile shooters.
    if ranged || self_destruct {
        if !projectile::fire(world, events, id, target_id, base_attack) {
            return;
        }
        if let Some(entity) = world.entities.get_mut(id) {
            if self_destruct {
                entity.hp = 0;
            }
            if let Some(unit) = entity.unit.as_mut() {
                unit.attack_cd = reload;
                if self_destruct {
                    unit.target = None;
                    unit.order = Order::Idle;
                    unit.moving = false;
                    unit.dest = pos;
                }
            }
        }
        return;
    }

    let mut damage = world.compute_damage(id, target_id, base_attack, false);
    // Sun Lancer charge: +50% melee damage against a target at least 900 units away.
    if charge && distance >= 900 {
        damage = damage * 3 / 2;
    }
    if let Some(target) = world.entities.get_mut(target_id) {
        target.hp = target.hp.saturating_sub(damage);
    }
    events.push(SimEvent::Attacked {
        target: target_id,
        by: id,
    });
    events.push(SimEvent::Dealt {
        target: target_id,
        amount: damage,
        by: owner,
    });
    if slow {
        faction::apply_slow(world, target_id);
    }
    if splash {
        apply_splash(
            world, events, owner, target_id, target_pos, damage, unit_ids,
        );
    }
    if let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.attack_cd = reload;
    }
}

/// Damages every other hostile unit within 700 units of the primary target.
fn apply_splash(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    owner: PlayerId,
    primary: EntityId,
    origin: Pos,
    damage: i32,
    unit_ids: &[EntityId],
) {
    let splash_damage = (damage / 2).max(1);
    let victims: Vec<EntityId> = unit_ids
        .iter()
        .copied()
        .filter(|&victim| {
            if victim == primary {
                return false;
            }
            let Some(entity) = world.entities.get(victim) else {
                return false;
            };
            entity.hp > 0 && world.hostile(owner, entity.owner) && entity.pos.dist(origin) <= 700
        })
        .collect();
    for victim in victims {
        if !world
            .entities
            .get(victim)
            .is_some_and(|entity| entity.hp > 0)
        {
            continue;
        }
        if let Some(entity) = world.entities.get_mut(victim) {
            entity.hp = entity.hp.saturating_sub(splash_damage);
        }
        events.push(SimEvent::Dealt {
            target: victim,
            amount: splash_damage,
            by: owner,
        });
    }
}
