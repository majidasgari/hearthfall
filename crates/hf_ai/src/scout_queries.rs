//! Shared fog-aware enemy queries and own-entity lookup helpers for the AI.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Entity, World};

use crate::state::AiState;

/// True when `entity` is own, the AI ignores fog, or its tile is visible to it.
pub(crate) fn is_known(world: &World, state: &AiState, entity: &Entity) -> bool {
    if entity.owner == state.player {
        return true;
    }
    !state.difficulty.use_fog() || world.is_visible(state.player, entity.pos.tile())
}

/// Key of an entity's building definition, if it is a building.
pub(crate) fn building_key<'a>(world: &'a World, entity: &Entity) -> Option<&'a str> {
    entity.building.as_ref()?;
    world.data.building(entity.def).map(|def| def.key.as_str())
}

/// Key of an entity's unit definition, if it is a unit.
pub(crate) fn unit_key<'a>(world: &'a World, entity: &Entity) -> Option<&'a str> {
    entity.unit.as_ref()?;
    world.data.unit(entity.def).map(|def| def.key.as_str())
}

/// Own Hall entity, lowest id first.
pub(crate) fn own_hall(world: &World, player: PlayerId) -> Option<&Entity> {
    world
        .entities
        .iter()
        .find(|e| e.owner == player && building_key(world, e) == Some("hall"))
}

/// Position of the own Hall, if any.
pub(crate) fn own_hall_pos(world: &World, player: PlayerId) -> Option<Pos> {
    own_hall(world, player).map(|e| e.pos)
}

/// Centre of the map.
pub(crate) fn map_centre(world: &World) -> Pos {
    Pos::tile_center(Tile {
        x: world.map.width() / 2,
        y: world.map.height() / 2,
    })
}

/// Average position of `units`, or the map centre when empty.
pub(crate) fn army_centre(world: &World, units: &[EntityId]) -> Pos {
    let mut sx = 0i64;
    let mut sy = 0i64;
    let mut count = 0i64;
    for &id in units {
        if let Some(e) = world.entities.get(id) {
            sx += i64::from(e.pos.x);
            sy += i64::from(e.pos.y);
            count += 1;
        }
    }
    if count == 0 {
        return map_centre(world);
    }
    let clamp = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    Pos::new(clamp(sx / count), clamp(sy / count))
}

/// Own non-garrisoned military units in entity order.
pub(crate) fn own_military(world: &World, player: PlayerId) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|e| {
            e.owner == player
                && e.resource.is_none()
                && e.unit.as_ref().is_some_and(|u| u.garrisoned.is_none())
                && is_military(world, e)
        })
        .map(|e| e.id)
        .collect()
}

/// True for combat units; settlers, chaplains, traders and ships are excluded.
fn is_military(world: &World, entity: &Entity) -> bool {
    let Some(unit) = world.data.unit(entity.def) else {
        return false;
    };
    if unit.tags.iter().any(|t| t == "civilian" || t == "ship")
        || matches!(
            unit.key.as_str(),
            "chaplain" | "trade_wagon" | "fishing_skiff" | "ferry" | "trade_barge"
        )
    {
        return false;
    }
    unit.attack > 0
        || unit.tags.iter().any(|t| {
            matches!(
                t.as_str(),
                "military" | "infantry" | "cavalry" | "archer" | "siege"
            )
        })
}

/// True when any own building (complete or site) has key `key`.
pub(crate) fn own_has_building(world: &World, player: PlayerId, key: &str) -> bool {
    world
        .entities
        .iter()
        .any(|e| e.owner == player && building_key(world, e) == Some(key))
}

/// True when an own building with one of `keys` stands within `radius` of `center`.
pub(crate) fn own_building_near(
    world: &World,
    player: PlayerId,
    keys: &[&str],
    center: Pos,
    radius: i32,
) -> bool {
    world.entities.iter().any(|e| {
        e.owner == player
            && building_key(world, e).is_some_and(|k| keys.contains(&k))
            && e.pos.chebyshev_tiles(center) <= radius
    })
}

/// True when an own ungarrisoned settler stands within `radius` tiles of `center`.
pub(crate) fn settler_near(world: &World, player: PlayerId, center: Pos, radius: i32) -> bool {
    world.entities.iter().any(|e| {
        e.owner == player
            && e.resource.is_none()
            && unit_key(world, e) == Some("settler")
            && e.unit.as_ref().is_some_and(|u| u.garrisoned.is_none())
            && e.pos.chebyshev_tiles(center) <= radius
    })
}

/// Own complete Abbeys as `(id, pos)`.
pub(crate) fn own_complete_abbeys(world: &World, player: PlayerId) -> Vec<(EntityId, Pos)> {
    world
        .entities
        .iter()
        .filter(|e| {
            e.owner == player
                && building_key(world, e) == Some("abbey")
                && e.building.as_ref().is_some_and(|b| b.is_complete())
        })
        .map(|e| (e.id, e.pos))
        .collect()
}

/// How enemy sightings shape the next wave.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum EnemyMix {
    Archers,
    Cavalry,
    Balanced,
}

/// Classifies enemy sightings into archer, cavalry or mixed threat.
pub(crate) fn enemy_mix(world: &World, state: &AiState) -> EnemyMix {
    let (mut archers, mut cavalry, mut units) = (0u32, 0u32, 0u32);
    for &(def, count) in &state.enemy_seen {
        let Some(unit) = world.data.unit(def) else {
            continue;
        };
        let count = u32::from(count);
        units = units.saturating_add(count);
        if unit.tags.iter().any(|t| t == "archer") {
            archers = archers.saturating_add(count);
        } else if unit.tags.iter().any(|t| t == "cavalry" || t == "mounted") {
            cavalry = cavalry.saturating_add(count);
        }
    }
    if units == 0 {
        EnemyMix::Balanced
    } else if archers.saturating_mul(2) > units {
        EnemyMix::Archers
    } else if cavalry.saturating_mul(2) > units {
        EnemyMix::Cavalry
    } else {
        EnemyMix::Balanced
    }
}

/// Nearest known hostile to `near`; `buildings_only` restricts it to buildings.
pub(crate) fn nearest_hostile(
    world: &World,
    state: &AiState,
    near: Pos,
    buildings_only: bool,
) -> Option<EntityId> {
    let mut best: Option<(i64, EntityId)> = None;
    for entity in world.entities.iter() {
        if !world.hostile(state.player, entity.owner) || !is_known(world, state, entity) {
            continue;
        }
        let kind_ok = if buildings_only {
            entity.building.is_some()
        } else {
            entity.building.is_some() || (entity.unit.is_some() && entity.resource.is_none())
        };
        if !kind_ok {
            continue;
        }
        let dist = entity.pos.dist_sq(near);
        if best.is_none_or(|(d, id)| (dist, entity.id) < (d, id)) {
            best = Some((dist, entity.id));
        }
    }
    best.map(|(_, id)| id)
}
