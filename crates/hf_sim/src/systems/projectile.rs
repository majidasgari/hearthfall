//! Ranged projectiles: flight, accuracy, Trajectory lead and hit resolution.

use hf_core::consts::TICKS_PER_SECOND;
use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_data::UnitDef;
use serde::{Deserialize, Serialize};

use crate::entity::Entity;
use crate::event::SimEvent;
use crate::world::World;

const TICKS_PER_SECOND_I32: i32 = TICKS_PER_SECOND as i32;
const MIN_HIT_RADIUS: i32 = 250;
const SCATTER_STEP: i32 = 300;
const PIERCE_HALF_WIDTH: i64 = 300;

/// The visual and mechanical kind of a projectile.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectileKind {
    Arrow,
    Boulder,
    Bolt,
    Bullet,
    Stone,
    Fire,
    PowderBurst,
}

impl ProjectileKind {
    /// Stable u8 code used in events.
    pub const fn code(self) -> u8 {
        match self {
            Self::Arrow => 0,
            Self::Boulder => 1,
            Self::Bolt => 2,
            Self::Bullet => 3,
            Self::Stone => 4,
            Self::Fire => 5,
            Self::PowderBurst => 6,
        }
    }

    /// Inverse of [`ProjectileKind::code`].
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Arrow),
            1 => Some(Self::Boulder),
            2 => Some(Self::Bolt),
            3 => Some(Self::Bullet),
            4 => Some(Self::Stone),
            5 => Some(Self::Fire),
            6 => Some(Self::PowderBurst),
            _ => None,
        }
    }

    /// Flight speed in position units per second.
    pub const fn speed(self) -> i32 {
        match self {
            Self::Arrow => 1500,
            Self::Bolt => 1800,
            Self::Bullet => 2500,
            Self::Stone => 900,
            Self::Boulder => 700,
            Self::Fire => 900,
            Self::PowderBurst => 0,
        }
    }

    /// Splash radius of the hit in position units.
    pub const fn splash_radius(self) -> i32 {
        match self {
            Self::Arrow | Self::Bolt | Self::Bullet => 250,
            Self::Stone => 700,
            Self::Boulder => 1000,
            Self::Fire => 600,
            Self::PowderBurst => 1200,
        }
    }
}

/// One projectile in flight. Serialized as part of the world state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projectile {
    pub owner: PlayerId,
    pub pos: Pos,
    pub from: Pos,
    pub target_pos: Pos,
    pub target: Option<EntityId>,
    /// Position units per second.
    pub speed: i32,
    pub attack: i32,
    pub kind: ProjectileKind,
    pub accuracy_permille: u16,
    pub splash_radius: i32,
    pub pierce: bool,
    pub built_from_def: DefId,
}

/// Fires a projectile from `attacker` at `target`; returns false when it cannot fire.
pub fn fire(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    attacker: EntityId,
    target: EntityId,
    base_attack: i32,
) -> bool {
    let Some(attacker_entity) = world.entities.get(attacker) else {
        return false;
    };
    let Some(def) = world.data.unit(attacker_entity.def) else {
        return false;
    };
    let Some(target_entity) = world.entities.get(target) else {
        return false;
    };
    let attacker_ok = attacker_entity.hp > 0 && attacker_entity.unit.is_some();
    if !attacker_ok || target_entity.hp <= 0 || !is_combatant(world, target_entity) {
        return false;
    }

    let attacker_pos = attacker_entity.pos;
    let owner = attacker_entity.owner;
    let target_pos = target_entity.pos;
    let built_from_def = def.def_id;
    let accuracy_permille = def.accuracy_permille;
    let kind = kind_for(def);

    let mut aim = lead_target(world, owner, target, target_pos, attacker_pos, kind.speed());
    if world.rng.below(1000) >= u32::from(accuracy_permille) {
        aim = scatter(world, aim);
    }

    world.projectiles.push(Projectile {
        owner,
        pos: attacker_pos,
        from: attacker_pos,
        target_pos: aim,
        target: Some(target),
        speed: kind.speed(),
        attack: base_attack,
        kind,
        accuracy_permille,
        splash_radius: kind.splash_radius(),
        pierce: kind == ProjectileKind::Bolt,
        built_from_def,
    });
    events.push(SimEvent::ProjectileFired {
        from: attacker_pos,
        to: aim,
        kind: kind.code(),
    });
    true
}

/// Advances every projectile and resolves the ones that arrived.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let in_flight = std::mem::take(&mut world.projectiles);
    let mut survivors = Vec::with_capacity(in_flight.len());
    for mut projectile in in_flight {
        let step = projectile.speed / TICKS_PER_SECOND_I32;
        let remaining = projectile.pos.dist(projectile.target_pos);
        if projectile.speed <= 0 || remaining <= i64::from(step) {
            projectile.pos = projectile.target_pos;
            resolve(world, events, &projectile);
        } else {
            advance(&mut projectile, step, remaining);
            survivors.push(projectile);
        }
    }
    world.projectiles = survivors;
}

/// Picks the projectile kind a unit fires from its definition.
fn kind_for(def: &UnitDef) -> ProjectileKind {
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
    } else if def.key == "gunner" || def.key == "bombard" {
        ProjectileKind::Bullet
    } else {
        ProjectileKind::Arrow
    }
}

/// True for entities a projectile may damage: real units and buildings.
fn is_combatant(world: &World, entity: &Entity) -> bool {
    world.data.unit(entity.def).is_some() || world.data.building(entity.def).is_some()
}

/// Owner rule for a projectile hit: Boulder hurts every combatant including the
/// firing player's own; PowderBurst hurts everyone except its owner's own;
/// others hit only hostiles.
fn can_hit(world: &World, projectile: &Projectile, owner: PlayerId) -> bool {
    match projectile.kind {
        ProjectileKind::Boulder => true,
        ProjectileKind::PowderBurst => owner != projectile.owner,
        _ => world.hostile(projectile.owner, owner),
    }
}

/// Applies the Trajectory tech lead to the target's current position.
fn lead_target(
    world: &World,
    owner: PlayerId,
    target: EntityId,
    target_pos: Pos,
    attacker_pos: Pos,
    speed: i32,
) -> Pos {
    let Some(tech) = world.data.tech_key("trajectory") else {
        return target_pos;
    };
    if !world.has_tech(owner, tech) {
        return target_pos;
    }
    let Some(previous) = world
        .last_pos
        .iter()
        .find_map(|(id, pos)| (*id == target).then_some(*pos))
    else {
        return target_pos;
    };
    let vx = i64::from(target_pos.x) - i64::from(previous.x);
    let vy = i64::from(target_pos.y) - i64::from(previous.y);
    if vx == 0 && vy == 0 {
        return target_pos;
    }
    let step = i64::from(speed / TICKS_PER_SECOND_I32);
    if step <= 0 {
        return target_pos;
    }
    let distance = attacker_pos.dist(target_pos);
    let ticks = (distance + step - 1) / step;
    let x = i128::from(target_pos.x) + i128::from(vx) * i128::from(ticks);
    let y = i128::from(target_pos.y) + i128::from(vy) * i128::from(ticks);
    Pos::new(clamp_i32(x), clamp_i32(y))
}

/// Scatters a missed shot by `(-1..=1) * 300` on each axis, x roll first.
fn scatter(world: &mut World, aim: Pos) -> Pos {
    let dx = world.rng.range(-1, 1) * SCATTER_STEP;
    let dy = world.rng.range(-1, 1) * SCATTER_STEP;
    Pos::new(aim.x.saturating_add(dx), aim.y.saturating_add(dy))
}

/// Moves a projectile `step` units toward `target_pos` using the full delta.
fn advance(projectile: &mut Projectile, step: i32, remaining: i64) {
    let dx = i64::from(projectile.target_pos.x) - i64::from(projectile.pos.x);
    let dy = i64::from(projectile.target_pos.y) - i64::from(projectile.pos.y);
    let nx =
        i128::from(projectile.pos.x) + i128::from(dx) * i128::from(step) / i128::from(remaining);
    let ny =
        i128::from(projectile.pos.y) + i128::from(dy) * i128::from(step) / i128::from(remaining);
    projectile.pos = Pos::new(clamp_i32(nx), clamp_i32(ny));
}

fn clamp_i32(value: i128) -> i32 {
    value.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

/// Resolves an arrived projectile: primary hit, splash and Bolt pierce.
fn resolve(world: &mut World, events: &mut Vec<SimEvent>, projectile: &Projectile) {
    events.push(SimEvent::ProjectileHit {
        to: projectile.target_pos,
        kind: projectile.kind.code(),
    });
    let Some(primary) = pick_primary(world, projectile) else {
        return;
    };
    let ranged = projectile.kind != ProjectileKind::Boulder;
    let primary_damage = hit_damage(world, projectile, primary, ranged);
    apply_damage(world, events, primary, primary_damage);

    let wide_bullet = projectile.kind == ProjectileKind::Bullet
        && projectile.splash_radius > ProjectileKind::Bullet.splash_radius();
    match projectile.kind {
        ProjectileKind::Stone
        | ProjectileKind::Boulder
        | ProjectileKind::Fire
        | ProjectileKind::PowderBurst => splash(world, events, projectile, primary, ranged),
        ProjectileKind::Bolt => pierce(world, events, projectile, primary, ranged),
        ProjectileKind::Bullet if wide_bullet => splash(world, events, projectile, primary, ranged),
        ProjectileKind::Arrow | ProjectileKind::Bullet => {}
    }
}

/// Nearest eligible entity within the primary hit tolerance, ties by EntityId.
fn pick_primary(world: &World, projectile: &Projectile) -> Option<EntityId> {
    let radius = i64::from(projectile.splash_radius.max(MIN_HIT_RADIUS));
    world
        .entities
        .iter()
        .filter(|entity| entity.hp > 0 && is_combatant(world, entity))
        .filter(|entity| can_hit(world, projectile, entity.owner))
        .map(|entity| (entity.pos.dist(projectile.target_pos), entity.id))
        .filter(|(distance, _)| *distance <= radius)
        .min_by_key(|(distance, id)| (*distance, *id))
        .map(|(_, id)| id)
}

/// Damage of a projectile hit on `target` with the kind's armor choice.
fn hit_damage(world: &World, projectile: &Projectile, target: EntityId, ranged: bool) -> i32 {
    world.damage_from_def(
        projectile.built_from_def,
        projectile.from,
        target,
        projectile.attack,
        ranged,
    )
}

/// Half damage to every other eligible entity within `splash_radius`.
fn splash(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    projectile: &Projectile,
    primary: EntityId,
    ranged: bool,
) {
    let radius = i64::from(projectile.splash_radius);
    let targets: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.id != primary
                && entity.hp > 0
                && is_combatant(world, entity)
                && can_hit(world, projectile, entity.owner)
        })
        .filter(|entity| entity.pos.dist(projectile.target_pos) <= radius)
        .map(|entity| entity.id)
        .collect();
    for target in targets {
        let damage = hit_damage(world, projectile, target, ranged);
        apply_damage(world, events, target, (damage / 2).max(1));
    }
}

/// Full damage to every other hostile entity inside the Bolt pierce corridor.
fn pierce(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    projectile: &Projectile,
    primary: EntityId,
    ranged: bool,
) {
    let targets: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.id != primary && entity.hp > 0 && is_combatant(world, entity))
        .filter(|entity| world.hostile(projectile.owner, entity.owner))
        .filter(|entity| within_pierce_line(projectile.from, projectile.target_pos, entity.pos))
        .map(|entity| entity.id)
        .collect();
    for target in targets {
        let damage = hit_damage(world, projectile, target, ranged);
        apply_damage(world, events, target, damage);
    }
}

/// True when `point` lies within 300 units of the `from`-`to` segment.
fn within_pierce_line(from: Pos, to: Pos, point: Pos) -> bool {
    let (ax, ay) = (i128::from(from.x), i128::from(from.y));
    let (bx, by) = (i128::from(to.x), i128::from(to.y));
    let (px, py) = (i128::from(point.x), i128::from(point.y));
    let (abx, aby) = (bx - ax, by - ay);
    let (apx, apy) = (px - ax, py - ay);
    let limit = i128::from(PIERCE_HALF_WIDTH) * i128::from(PIERCE_HALF_WIDTH);
    let len2 = abx.saturating_mul(abx) + aby.saturating_mul(aby);
    let dot = apx * abx + apy * aby;
    let ap2 = apx.saturating_mul(apx) + apy.saturating_mul(apy);
    if len2 == 0 || dot <= 0 {
        return ap2 <= limit;
    }
    if dot >= len2 {
        let bpx = px - bx;
        let bpy = py - by;
        return bpx.saturating_mul(bpx) + bpy.saturating_mul(bpy) <= limit;
    }
    let cross = apx * aby - apy * abx;
    cross.saturating_mul(cross) <= limit.saturating_mul(len2)
}

fn apply_damage(world: &mut World, events: &mut Vec<SimEvent>, target: EntityId, amount: i32) {
    if let Some(entity) = world.entities.get_mut(target) {
        entity.hp = entity.hp.saturating_sub(amount);
        events.push(SimEvent::Dealt { target, amount });
    }
}
