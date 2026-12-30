//! Per-player match statistics (phase 19, task 18.3).

use std::collections::BTreeMap;

use hf_core::consts::PLAYER_MAX;
use hf_core::{DefId, EntityId, PlayerId};

use crate::event::SimEvent;
use crate::match_state::PlayerStats;
use crate::world::World;

/// Consumes one tick's events and updates `World::stats`.
pub fn run(world: &mut World, events: &[SimEvent]) {
    let mut attackers: BTreeMap<EntityId, PlayerId> = BTreeMap::new();
    for event in events {
        match *event {
            SimEvent::Trained { player, .. } => {
                if let Some(stats) = stats_mut(world, player) {
                    stats.units_trained = stats.units_trained.saturating_add(1);
                }
            }
            SimEvent::Built { id } => {
                if let Some(owner) = owner_of(world, id)
                    && let Some(stats) = stats_mut(world, owner)
                {
                    stats.buildings_built = stats.buildings_built.saturating_add(1);
                }
            }
            SimEvent::ResearchDone { player, .. } => {
                if let Some(stats) = stats_mut(world, player) {
                    stats.techs = stats.techs.saturating_add(1);
                }
            }
            SimEvent::Attacked { target, by } => {
                if let Some(owner) = owner_of(world, by) {
                    attackers.insert(target, owner);
                }
            }
            SimEvent::Dealt { target, amount, by } => {
                if by.is_player() {
                    if let Some(stats) = stats_mut(world, by) {
                        let damage = amount.max(0) as u32;
                        stats.damage_dealt = stats.damage_dealt.saturating_add(damage);
                    }
                    attackers.insert(target, by);
                }
            }
            SimEvent::Died { id } => handle_died(world, id, &attackers),
            SimEvent::Deposited {
                player,
                res,
                amount,
            } => {
                if let Some(stats) = stats_mut(world, player) {
                    let slot = &mut stats.resources_gathered[res.index()];
                    *slot = slot.saturating_add(amount);
                }
            }
            _ => {}
        }
    }
    sample_world_state(world);
}

/// `Died` handler: losses for a player-owned unit/building and a kill for the
/// last recorded attacker owner.
fn handle_died(world: &mut World, id: EntityId, attackers: &BTreeMap<EntityId, PlayerId>) {
    let Some((owner, def)) = owner_def_of(world, id) else {
        return;
    };
    if !owner.is_player() {
        return;
    }
    let is_unit = world.data.unit(def).is_some();
    let is_building = world.data.building(def).is_some();
    if !is_unit && !is_building {
        return;
    }
    if let Some(stats) = stats_mut(world, owner) {
        if is_unit {
            stats.losses = stats.losses.saturating_add(1);
        } else {
            stats.buildings_lost = stats.buildings_lost.saturating_add(1);
        }
    }
    if let Some(&killer) = attackers.get(&id)
        && let Some(stats) = stats_mut(world, killer)
    {
        stats.kills = stats.kills.saturating_add(1);
    }
}

/// Updates `pop_peak` and `relics` from the current world for every player slot.
fn sample_world_state(world: &mut World) {
    for index in 0..PLAYER_MAX {
        let player = PlayerId(index as u8);
        let pop = world.pop_used(player);
        let relics = world.players.get(index).map(|slot| slot.relics);
        if let Some(stats) = world.stats.get_mut(index) {
            stats.pop_peak = stats.pop_peak.max(pop);
            if let Some(relics) = relics {
                stats.relics = relics;
            }
        }
    }
}

fn stats_mut(world: &mut World, player: PlayerId) -> Option<&mut PlayerStats> {
    if !player.is_player() {
        return None;
    }
    world.stats.get_mut(player.index())
}

fn owner_of(world: &World, id: EntityId) -> Option<PlayerId> {
    if let Some(entity) = world.entities.get(id) {
        return Some(entity.owner);
    }
    dead_owner(world, id).map(|(owner, _)| owner)
}

fn owner_def_of(world: &World, id: EntityId) -> Option<(PlayerId, DefId)> {
    if let Some(entity) = world.entities.get(id) {
        return Some((entity.owner, entity.def));
    }
    dead_owner(world, id)
}

fn dead_owner(world: &World, id: EntityId) -> Option<(PlayerId, DefId)> {
    world
        .dead_owners
        .iter()
        .find(|(entity, _, _)| *entity == id)
        .map(|(_, owner, def)| (*owner, *def))
}
