//! Tower and keep attacks: cooldowns, target choice and garrison arrows (task 12.2).

use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_data::Stat;

use crate::event::SimEvent;
use crate::systems::projectile::{Projectile, ProjectileKind};
use crate::world::World;

/// Building key that fires a splashing Bullet instead of an Arrow.
const BOMBARD_KEY: &str = "bombard_tower";
/// Splash radius of a bombard-tower Bullet ("Boulder-like", 500 units).
const BOMBARD_SPLASH: i32 = 500;
/// Attack of one extra arrow fired by a garrisoned archer or settler.
const GARRISON_ARROW_ATTACK: i32 = 4;

/// Runs one tower tick.
///
/// Every complete building with `def.attack > 0` counts its cooldown down and,
/// once ready, fires at the nearest hostile in range (units before buildings,
/// then nearest, then smallest `EntityId`). Each garrisoned archer or settler
/// adds one extra Arrow projectile at the same target.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.hp > 0
                && entity
                    .building
                    .as_ref()
                    .is_some_and(|building| building.is_complete())
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| def.attack > 0)
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        fire_building(world, events, id);
    }
}

/// Ticks one qualifying building: tech gate, cooldown, target and volley.
fn fire_building(world: &mut World, events: &mut Vec<SimEvent>, id: EntityId) {
    let (owner, pos, def_id, cooldown, garrison) = {
        let Some(entity) = world.entities.get(id) else {
            return;
        };
        let Some(building) = entity.building.as_ref() else {
            return;
        };
        (
            entity.owner,
            entity.pos,
            entity.def,
            building.attack_cd,
            building.garrison.clone(),
        )
    };
    let (attack, reload_ticks, bombard, range) = {
        let Some(def) = world.data.building(def_id) else {
            return;
        };
        if def
            .requires_tech
            .is_some_and(|tech| !world.has_tech(owner, tech))
        {
            return;
        }
        (
            world.building_stat(owner, def, Stat::Attack),
            def.reload_ticks,
            def.key == BOMBARD_KEY,
            world.building_stat(owner, def, Stat::RangeTiles),
        )
    };
    if cooldown > 0 {
        let next = cooldown - 1;
        if let Some(building) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.building.as_mut())
        {
            building.attack_cd = next;
        }
        if next > 0 {
            return;
        }
    }
    let Some(target) = pick_target(world, id, owner, pos, i64::from(range) * 1000) else {
        return;
    };
    let Some(target_pos) = world.entities.get(target).map(|entity| entity.pos) else {
        return;
    };
    let kind = if bombard {
        ProjectileKind::Bullet
    } else {
        ProjectileKind::Arrow
    };
    let primary = shot(owner, pos, target, target_pos, attack, kind, def_id);
    let arrows = garrison_arrows(world, &garrison);
    if let Some(building) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.building.as_mut())
    {
        building.attack_cd = reload_ticks.max(1);
    }
    world.projectiles.push(primary);
    events.push(SimEvent::ProjectileFired {
        from: pos,
        to: target_pos,
        kind: kind.code(),
    });
    for unit_def in arrows {
        let arrow = shot(
            owner,
            pos,
            target,
            target_pos,
            GARRISON_ARROW_ATTACK,
            ProjectileKind::Arrow,
            unit_def,
        );
        events.push(SimEvent::ProjectileFired {
            from: pos,
            to: target_pos,
            kind: ProjectileKind::Arrow.code(),
        });
        world.projectiles.push(arrow);
    }
}

/// Builds one projectile; `splash_radius` is taken from the kind, except that
/// the bombard tower's Bullet uses its larger boulder-like splash.
fn shot(
    owner: PlayerId,
    from: Pos,
    target: EntityId,
    target_pos: Pos,
    attack: i32,
    kind: ProjectileKind,
    built_from_def: DefId,
) -> Projectile {
    Projectile {
        owner,
        pos: from,
        from,
        target_pos,
        target: Some(target),
        speed: kind.speed(),
        attack,
        kind,
        accuracy_permille: 1000,
        splash_radius: splash_for(kind),
        pierce: false,
        built_from_def,
    }
}

/// Splash used by a tower projectile of `kind`.
fn splash_for(kind: ProjectileKind) -> i32 {
    if kind == ProjectileKind::Bullet {
        BOMBARD_SPLASH
    } else {
        kind.splash_radius()
    }
}

/// Nearest hostile in range: real units (class 0) before buildings (class 1),
/// then nearest distance, then smallest `EntityId`.
fn pick_target(
    world: &World,
    id: EntityId,
    owner: PlayerId,
    pos: Pos,
    range: i64,
) -> Option<EntityId> {
    let mut best: Option<(u8, i64, EntityId)> = None;
    for entity in world.entities.iter() {
        if entity.id == id || entity.hp <= 0 || !world.hostile(owner, entity.owner) {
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
        let class = if world.data.unit(entity.def).is_some() {
            0
        } else if world.data.building(entity.def).is_some() {
            1
        } else {
            continue;
        };
        let distance = pos.dist(entity.pos);
        if distance > range {
            continue;
        }
        let candidate = (class, distance, entity.id);
        if best.is_none_or(|current| candidate < current) {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, id)| id)
}

/// Definition ids of the building's garrisoned units that add an arrow this
/// volley. Missing (stale), dead and non-unit ids are ignored.
fn garrison_arrows(world: &World, garrison: &[EntityId]) -> Vec<DefId> {
    let mut arrows = Vec::new();
    for &unit_id in garrison {
        let Some(entity) = world.entities.get(unit_id) else {
            continue;
        };
        if entity.hp <= 0 || entity.unit.is_none() {
            continue;
        }
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        if def.key == "settler" || def.tags.iter().any(|tag| tag == "archer") {
            arrows.push(entity.def);
        }
    }
    arrows
}
