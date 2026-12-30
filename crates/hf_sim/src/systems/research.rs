//! Technology research progress and completion.

use hf_core::{DefId, EntityId, PlayerId};

use hf_data::{Stat, TechKind};

use crate::event::SimEvent;
use crate::world::World;

/// Advances every active research project by one tick, completing it at zero.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    let mut projects: Vec<EntityId> = Vec::new();
    for entity in world.entities.iter() {
        if entity
            .building
            .as_ref()
            .is_some_and(|state| state.research.is_some())
        {
            projects.push(entity.id);
        }
    }
    for id in projects {
        advance(world, id, events);
    }
}

/// Ticks one project down; an unfinished building keeps its research untouched.
fn advance(world: &mut World, building: EntityId, events: &mut Vec<SimEvent>) {
    let Some(owner) = world.entities.get(building).map(|entity| entity.owner) else {
        return;
    };
    let Some((tech, left)) = take_tick(world, building) else {
        return;
    };
    if left == 0 {
        complete(world, owner, tech, events);
    }
}

/// Decrements the building's research timer, clearing it when it reaches zero.
fn take_tick(world: &mut World, building: EntityId) -> Option<(DefId, u32)> {
    let state = world
        .entities
        .get_mut(building)
        .and_then(|entity| entity.building.as_mut())?;
    if !state.is_complete() {
        return None;
    }
    let (tech, ticks_left) = state.research?;
    let left = ticks_left.saturating_sub(1);
    if left == 0 {
        state.research = None;
        state.research_free = false;
    } else {
        state.research = Some((tech, left));
    }
    Some((tech, left))
}

/// Applies a finished technology to its owner and emits `ResearchDone`.
fn complete(world: &mut World, owner: PlayerId, tech: DefId, events: &mut Vec<SimEvent>) {
    let Some(def) = world.data.tech(tech).cloned() else {
        // A missing definition cannot be applied; drop the project quietly.
        return;
    };
    if world.player(owner).is_none() {
        return;
    }
    match def.kind {
        TechKind::Era => {
            let Some(player) = world.players.get_mut(owner.index()) else {
                return;
            };
            // A stale completion (the player is already past `def.era`) must
            // not skip an era or emit a second `ResearchDone`.
            if player.era != def.era {
                return;
            }
            player.era = player.era.saturating_add(1).min(4);
        }
        TechKind::Normal => apply_normal(world, owner, tech),
    }
    events.push(SimEvent::ResearchDone {
        player: owner,
        def: tech,
    });
}

/// Records a normal technology and raises existing units' current HP by the
/// amount their effective maximum grew.
pub(crate) fn apply_normal(world: &mut World, owner: PlayerId, tech: DefId) {
    // Effective maxima before the technology enters `player.techs`.
    let mut before: Vec<(EntityId, DefId, i32)> = Vec::new();
    for entity in world.entities.iter() {
        if entity.owner != owner || entity.unit.is_none() || entity.hp <= 0 {
            continue;
        }
        let Some(unit_def) = world.data.unit(entity.def) else {
            continue;
        };
        let max = world.unit_stat(owner, unit_def, Stat::Hp);
        before.push((entity.id, entity.def, max));
    }
    if let Some(player) = world.players.get_mut(owner.index()) {
        player.techs.push(tech);
        player.techs.sort_unstable();
        player.techs.dedup();
    }
    for (id, def, old_max) in before {
        let Some(unit_def) = world.data.unit(def) else {
            continue;
        };
        let new_max = world.unit_stat(owner, unit_def, Stat::Hp);
        if new_max > old_max
            && let Some(entity) = world.entities.get_mut(id)
        {
            entity.hp = entity.hp.saturating_add(new_max - old_max).min(new_max);
        }
    }
}
