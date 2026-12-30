//! Victory condition evaluation (phase 19, task 18.1).

use hf_core::{PlayerId, Tile};

use crate::event::SimEvent;
use crate::match_state::{PlayerStats, VictoryCondition};
use crate::world::World;

/// Evaluates the configured victory condition every 20 ticks.
pub fn run(world: &mut World) -> Option<SimEvent> {
    if !world.is_running() || !world.tick.is_multiple_of(20) {
        return None;
    }
    match world.victory.condition {
        VictoryCondition::Conquest => conquest(world),
        VictoryCondition::Monument => monument(world),
        VictoryCondition::Relics => relics(world),
        VictoryCondition::Timed => timed(world),
        VictoryCondition::ScoreTarget => score_target(world),
        VictoryCondition::Crown => crown(world),
        VictoryCondition::Hilltop => hilltop(world),
    }
}

fn active_players(world: &World) -> Vec<PlayerId> {
    world
        .players
        .iter()
        .filter(|player| player.active && player.id.is_player())
        .map(|player| player.id)
        .collect()
}

fn eliminate(world: &mut World, player: PlayerId) -> bool {
    let Some(entry) = world.players.get_mut(player.index()) else {
        return false;
    };
    if !entry.active {
        return false;
    }
    entry.active = false;
    true
}

fn end(
    world: &mut World,
    winner: Option<PlayerId>,
    condition: VictoryCondition,
) -> Option<SimEvent> {
    let mut events = Vec::new();
    world.end_match(winner, condition, &mut events);
    events.into_iter().next()
}

/// `Some(outcome)` once at most one player or one allied group remains;
/// `None` while the match is still contested.
fn sole_survivor(world: &World, remaining: &[PlayerId]) -> Option<Option<PlayerId>> {
    let Some(&first) = remaining.first() else {
        return Some(None);
    };
    if remaining.len() == 1 || remaining.iter().all(|&player| world.allied(first, player)) {
        return Some(Some(first));
    }
    None
}

/// Adds 20 ticks to every qualifying player's hold counter and resets the rest.
fn advance_hold(world: &mut World, qualifies: [bool; 8], threshold: u32) -> Option<PlayerId> {
    let delta = if world.tick == 0 { 0 } else { 20 };
    for (idx, hold) in world.victory.hold.iter_mut().enumerate() {
        if qualifies[idx] {
            *hold = hold.saturating_add(delta);
        } else {
            *hold = 0;
        }
    }
    for (idx, &hold) in world.victory.hold.iter().enumerate() {
        if qualifies[idx] && hold >= threshold {
            return world.players.get(idx).map(|player| player.id);
        }
    }
    None
}

fn has_force(world: &World, player: PlayerId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity.hp > 0
            && (entity.unit.is_some() || entity.building.is_some())
    })
}

fn conquest(world: &mut World) -> Option<SimEvent> {
    let active = active_players(world);
    if active.is_empty() {
        return end(world, None, VictoryCondition::Conquest);
    }
    let mut live_participants = [false; 8];
    for entity in world.entities.iter() {
        if entity.hp > 0
            && entity.owner.is_player()
            && (entity.unit.is_some() || entity.building.is_some())
        {
            live_participants[entity.owner.index()] = true;
        }
    }
    for (idx, live) in live_participants.iter().enumerate() {
        if *live {
            world.participants[idx] = true;
        }
    }
    // A world with fewer than two participating slots is not a contested
    // match (and preserves single-player system tests and empty worlds).
    let participants = world.participants.iter().filter(|&&flag| flag).count();
    if participants < 2 {
        return None;
    }
    let mut newly = Vec::new();
    for player in active {
        if !has_force(world, player) && eliminate(world, player) {
            newly.push(player);
        }
    }
    let remaining = active_players(world);
    if let Some(winner) = sole_survivor(world, &remaining) {
        return end(world, winner, VictoryCondition::Conquest);
    }
    newly
        .into_iter()
        .next()
        .map(|player| SimEvent::Eliminated { player })
}

fn monument(world: &mut World) -> Option<SimEvent> {
    let mut qualifies = [false; 8];
    if let Some(def) = world.data.building_key("great_monument") {
        for entity in world.entities.iter() {
            if entity.hp <= 0 || entity.def != def || !entity.owner.is_player() {
                continue;
            }
            let Some(building) = entity.building.as_ref() else {
                continue;
            };
            if !building.is_complete() {
                continue;
            }
            let idx = entity.owner.index();
            if world.players.get(idx).is_some_and(|player| player.active) {
                qualifies[idx] = true;
            }
        }
    }
    let threshold = world.victory.monument_hold_ticks;
    if let Some(winner) = advance_hold(world, qualifies, threshold) {
        return end(world, Some(winner), VictoryCondition::Monument);
    }
    None
}

fn relics(world: &mut World) -> Option<SimEvent> {
    let mut qualifies = [false; 8];
    for (idx, player) in world.players.iter().enumerate() {
        qualifies[idx] = player.active && player.relics >= 5;
    }
    let threshold = world.victory.relics_hold_ticks;
    if let Some(winner) = advance_hold(world, qualifies, threshold) {
        return end(world, Some(winner), VictoryCondition::Relics);
    }
    None
}

fn highest_score(world: &World, candidates: &[PlayerId]) -> Option<PlayerId> {
    let mut best: Option<(PlayerId, u32)> = None;
    let mut tied = false;
    for &player in candidates {
        let score = world
            .stats
            .get(player.index())
            .map_or(0, PlayerStats::score);
        match best {
            None => {
                best = Some((player, score));
                tied = false;
            }
            Some((_, best_score)) if score > best_score => {
                best = Some((player, score));
                tied = false;
            }
            Some((_, best_score)) if score == best_score => tied = true,
            Some(_) => {}
        }
    }
    if tied {
        None
    } else {
        best.map(|(player, _)| player)
    }
}

fn timed(world: &mut World) -> Option<SimEvent> {
    let limit = world.victory.time_limit_ticks;
    if limit == 0 || world.tick < limit {
        return None;
    }
    let active = active_players(world);
    let winner = highest_score(world, &active);
    end(world, winner, VictoryCondition::Timed)
}

fn score_target(world: &mut World) -> Option<SimEvent> {
    let target = world.victory.score_target;
    if target == 0 {
        return None;
    }
    let active = active_players(world);
    let qualified: Vec<PlayerId> = active
        .into_iter()
        .filter(|&player| {
            world
                .stats
                .get(player.index())
                .is_some_and(|stats| stats.score() >= target)
        })
        .collect();
    if qualified.is_empty() {
        return None;
    }
    let winner = highest_score(world, &qualified);
    end(world, winner, VictoryCondition::ScoreTarget)
}

fn crown(world: &mut World) -> Option<SimEvent> {
    let active = active_players(world);
    let mut newly = Vec::new();
    for player in active {
        let alive = world.crown_unit[player.index()]
            .is_some_and(|unit| world.entities.get(unit).is_some_and(|entity| entity.hp > 0));
        if !alive && eliminate(world, player) {
            newly.push(player);
        }
    }
    let remaining = active_players(world);
    if let Some(winner) = sole_survivor(world, &remaining) {
        return end(world, winner, VictoryCondition::Crown);
    }
    newly
        .into_iter()
        .next()
        .map(|player| SimEvent::Eliminated { player })
}

fn in_hill(tile: Tile, center: Tile, radius: u16) -> bool {
    tile.x.abs_diff(center.x).max(tile.y.abs_diff(center.y)) <= radius
}

fn hilltop(world: &mut World) -> Option<SimEvent> {
    let center = world.victory.hill_center;
    let radius = world.victory.hill_radius;
    let mut inside = [false; 8];
    for entity in world.entities.iter() {
        if entity.hp <= 0 || entity.unit.is_none() || entity.resource.is_some() {
            continue;
        }
        if !entity.owner.is_player() {
            continue;
        }
        let idx = entity.owner.index();
        if !world.players.get(idx).is_some_and(|player| player.active) {
            continue;
        }
        if in_hill(entity.pos.tile(), center, radius) {
            inside[idx] = true;
        }
    }
    let mut holders = active_players(world)
        .into_iter()
        .filter(|&player| inside[player.index()]);
    let Some(player) = holders.next() else {
        world.victory.hill_holder = None;
        world.victory.hold = [0; 8];
        return None;
    };
    let contested = holders.any(|other| !world.allied(player, other));
    if contested {
        world.victory.hill_holder = None;
        world.victory.hold = [0; 8];
        return None;
    }
    let idx = player.index();
    if world.victory.hill_holder != Some(player) {
        world.victory.hill_holder = Some(player);
        world.victory.hold = [0; 8];
    }
    for (other, hold) in world.victory.hold.iter_mut().enumerate() {
        if other != idx {
            *hold = 0;
        }
    }
    let delta = if world.tick == 0 { 0 } else { 20 };
    world.victory.hold[idx] = world.victory.hold[idx].saturating_add(delta);
    if world.victory.hold[idx] >= world.victory.hill_hold_ticks {
        return end(world, Some(player), VictoryCondition::Hilltop);
    }
    None
}
