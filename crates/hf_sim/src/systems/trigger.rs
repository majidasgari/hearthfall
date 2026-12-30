//! Scenario trigger conditions and effects (phase 22, M21 task 21.2).

use serde::{Deserialize, Serialize};

use hf_core::{DefId, PlayerId, Pos, Tile};
use hf_data::TechKind;

use crate::command::{Relation, Resource};
use crate::entity::Entity;
use crate::event::SimEvent;
use crate::match_state::VictoryCondition;
use crate::path::PassGrid;
use crate::world::{World, building_footprint, building_origin};

/// Largest spawn-search ring, in tiles, around a `Spawn` effect's target tile.
const SPAWN_MAX_RADIUS: i32 = 8;

/// One trigger condition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    Timer {
        ticks: u32,
    },
    ObjectDestroyed {
        def: DefId,
        player: Option<u8>,
    },
    UnitsInArea {
        player: u8,
        tile: Tile,
        radius: u16,
        count: u16,
    },
    Resources {
        player: u8,
        res: crate::command::Resource,
        amount: i64,
    },
    Research {
        player: u8,
        tech: DefId,
    },
    Flag {
        id: u16,
    },
    BuildingComplete {
        def: DefId,
        player: u8,
    },
    Relics {
        player: u8,
        count: u8,
    },
}

/// One trigger effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    Message {
        text: String,
    },
    Spawn {
        def: DefId,
        player: u8,
        tile: Tile,
        count: u16,
    },
    GiveResources {
        player: u8,
        res: crate::command::Resource,
        amount: i64,
    },
    ChangeDiplomacy {
        a: u8,
        b: u8,
        relation: Relation,
    },
    MoveCamera {
        tile: Tile,
    },
    Win {
        player: Option<u8>,
    },
    Lose {
        player: u8,
    },
    SetFlag {
        id: u16,
    },
}

/// A trigger with AND conditions and ordered effects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub conditions: Vec<Condition>,
    pub effects: Vec<Effect>,
    pub once: bool,
    pub fired: bool,
}

/// Runs every trigger that should fire this tick.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let mut index = 0usize;
    while index < world.triggers.len() {
        let trigger = world.triggers[index].clone();
        if !(trigger.once && trigger.fired) && conditions_hold(world, &trigger.conditions) {
            for effect in &trigger.effects {
                apply_effect(world, effect, events);
            }
            if let Some(slot) = world.triggers.get_mut(index) {
                slot.fired = true;
            }
            events.push(SimEvent::TriggerFired {
                index: index as u16,
            });
        }
        index += 1;
    }
}

/// True when every condition holds; an empty list is all true.
fn conditions_hold(world: &World, conditions: &[Condition]) -> bool {
    conditions
        .iter()
        .all(|condition| condition_holds(world, condition))
}

fn condition_holds(world: &World, condition: &Condition) -> bool {
    match condition {
        Condition::Timer { ticks } => world.tick >= *ticks,
        Condition::ObjectDestroyed { def, player } => object_destroyed(world, *def, *player),
        Condition::UnitsInArea {
            player,
            tile,
            radius,
            count,
        } => units_in_area(world, *player, *tile, *radius) >= *count,
        Condition::Resources {
            player,
            res,
            amount,
        } => world
            .players
            .get(usize::from(*player))
            .is_some_and(|entry| entry.resources[res.index()] >= *amount),
        Condition::Research { player, tech } => {
            let Some(entry) = world.players.get(usize::from(*player)) else {
                return false;
            };
            if let Some(def) = world.data.tech(*tech)
                && matches!(def.kind, TechKind::Era)
            {
                return entry.era > def.era;
            }
            entry.techs.contains(tech)
        }
        Condition::Flag { id } => world.flags.contains(id),
        Condition::BuildingComplete { def, player } => building_complete(world, *def, *player),
        Condition::Relics { player, count } => world
            .players
            .get(usize::from(*player))
            .is_some_and(|entry| entry.relics >= *count),
    }
}

fn is_live(entity: &Entity) -> bool {
    entity.hp > 0
}

fn is_unit(entity: &Entity) -> bool {
    entity.unit.is_some() && entity.resource.is_none() && is_live(entity)
}

fn building_complete(world: &World, def: DefId, player: u8) -> bool {
    let owner = PlayerId(player);
    world.entities.iter().any(|entity| {
        is_live(entity)
            && entity.owner == owner
            && entity.def == def
            && entity
                .building
                .as_ref()
                .is_some_and(|building| building.is_complete())
    })
}

fn object_destroyed(world: &World, def: DefId, player: Option<u8>) -> bool {
    !world.entities.iter().any(|entity| {
        let owner_matches = match player {
            None => true,
            Some(raw) => entity.owner == PlayerId(raw),
        };
        is_live(entity) && entity.def == def && owner_matches
    })
}

fn units_in_area(world: &World, player: u8, tile: Tile, radius: u16) -> u16 {
    let owner = PlayerId(player);
    let radius = i32::from(radius);
    let mut count = 0u16;
    for entity in world.entities.iter() {
        if entity.owner != owner || !is_unit(entity) {
            continue;
        }
        let at = entity.pos.tile();
        let dx = (i32::from(at.x) - i32::from(tile.x)).abs();
        let dy = (i32::from(at.y) - i32::from(tile.y)).abs();
        if dx.max(dy) <= radius {
            count = count.saturating_add(1);
        }
    }
    count
}

fn apply_effect(world: &mut World, effect: &Effect, events: &mut Vec<SimEvent>) {
    match effect {
        Effect::Message { text } => events.push(SimEvent::Message { text: text.clone() }),
        Effect::Spawn {
            def,
            player,
            tile,
            count,
        } => spawn_units(world, *def, *player, *tile, *count),
        Effect::GiveResources {
            player,
            res,
            amount,
        } => give_resources(world, *player, *res, *amount),
        Effect::ChangeDiplomacy { a, b, relation } => {
            change_diplomacy(world, *a, *b, *relation);
        }
        Effect::MoveCamera { tile } => events.push(SimEvent::MoveCamera { tile: *tile }),
        Effect::Win { player } => {
            let winner = Some(PlayerId(player.unwrap_or(0)));
            world.end_match(winner, VictoryCondition::Conquest, events);
        }
        Effect::Lose { .. } => {
            world.end_match(None, VictoryCondition::Conquest, events);
        }
        Effect::SetFlag { id } => {
            world.flags.insert(*id);
        }
    }
}

fn give_resources(world: &mut World, player: u8, res: Resource, amount: i64) {
    let Some(entry) = world.players.get_mut(usize::from(player)) else {
        return;
    };
    let slot = &mut entry.resources[res.index()];
    *slot = slot.saturating_add(amount);
}

fn change_diplomacy(world: &mut World, a: u8, b: u8, relation: Relation) {
    let (ai, bi) = (usize::from(a), usize::from(b));
    if ai >= 8 || bi >= 8 {
        return;
    }
    world.diplomacy[ai][bi] = relation;
    world.diplomacy[bi][ai] = relation;
}

/// Offsets ordered by growing square rings around the origin: radius 0 first,
/// then each ring `r` in row-major order (`dy` outer, `dx` inner).
fn spawn_offsets() -> Vec<(i32, i32)> {
    let mut offsets = Vec::new();
    for radius in 0..=SPAWN_MAX_RADIUS {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) == radius {
                    offsets.push((dx, dy));
                }
            }
        }
    }
    offsets
}

fn offset_tile(center: Tile, dx: i32, dy: i32) -> Option<Tile> {
    let x = i32::from(center.x) + dx;
    let y = i32::from(center.y) + dy;
    Some(Tile {
        x: u16::try_from(x).ok()?,
        y: u16::try_from(y).ok()?,
    })
}

/// True when a live entity stands on `tile` or a live building's footprint covers it.
fn tile_occupied(world: &World, tile: Tile) -> bool {
    world.entities.iter().any(|entity| {
        if !is_live(entity) {
            return false;
        }
        if entity.building.is_some()
            && let Some(def) = world.data.building(entity.def)
            && let Some(origin) = building_origin(def, entity.pos)
        {
            let (top_left, bottom_right) = building_footprint(def, origin);
            if tile.x >= top_left.x
                && tile.x <= bottom_right.x
                && tile.y >= top_left.y
                && tile.y <= bottom_right.y
            {
                return true;
            }
        }
        entity.pos.tile() == tile
    })
}

fn next_free_tile(
    world: &World,
    pass: &PassGrid,
    offsets: &[(i32, i32)],
    center: Tile,
    start: usize,
) -> Option<(usize, Tile)> {
    let total = offsets.len();
    if total == 0 {
        return None;
    }
    for step in 0..total {
        let index = (start + step) % total;
        let (dx, dy) = offsets[index];
        let Some(tile) = offset_tile(center, dx, dy) else {
            continue;
        };
        if !world.map.in_bounds(tile) || !pass.get(tile) {
            continue;
        }
        if !tile_occupied(world, tile) {
            return Some((index, tile));
        }
    }
    None
}

fn spawn_units(world: &mut World, def: DefId, player: u8, tile: Tile, count: u16) {
    if count == 0 {
        return;
    }
    let Some(unit) = world.data.unit(def) else {
        return;
    };
    let layer = crate::path::layer_for(unit);
    let owner = PlayerId(player);
    let pass = world.pass_grid_for(owner, layer);
    let offsets = spawn_offsets();
    let mut cursor = 0usize;
    for _ in 0..count {
        let Some((index, spot)) = next_free_tile(world, &pass, &offsets, tile, cursor) else {
            break;
        };
        cursor = (index + 1) % offsets.len();
        if world
            .spawn_unit(def, owner, Pos::tile_center(spot))
            .is_none()
        {
            break;
        }
    }
}
