//! Hunting, herding and carcass decay for animals (phase 07, task 6.4).
//!
//! Runs after movement and gathering each tick: goats are claimed and herded by
//! nearby units, elks flee, tuskers chase and bite, and elk carcasses decay.

use hf_core::{EntityId, PlayerId, Pos};

use crate::entity::{Entity, Route};
use crate::event::SimEvent;
use crate::world::World;

use super::contact;

/// A goat is claimed by the nearest real unit within this many tiles.
const GOAT_CLAIM_TILES: i32 = 3;
/// Another player's unit within this many tiles steals a goat's claim.
const GOAT_STEAL_TILES: i32 = 2;
/// A claimed goat follows the owner's nearest unit while within this many tiles.
const GOAT_FOLLOW_TILES: i32 = 4;
/// A goat stops following once this close to its claimer's unit.
const GOAT_STOP_DISTANCE: i64 = 1_500;
/// An elk flees a real unit within this many tiles.
const ELK_FLEE_TILES: i32 = 3;
/// Distance an elk moves away from the unit it flees, in position units.
const ELK_FLEE_STEP: i32 = 4_000;
/// A tusker chases a real unit within this many tiles.
const TUSKER_CHASE_TILES: i32 = 2;
/// Damage dealt by one tusker bite.
const TUSKER_BITE_DAMAGE: i32 = 4;
/// Elk carcass decay added to the accumulator every tick.
const ELK_DECAY_PER_TICK: i64 = 250;
/// Accumulator units per thousandth of decay (20 ticks per second).
const DECAY_DIVISOR: i64 = 20;

/// What kind of live animal an entity is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Animal {
    Goat,
    Elk,
    Tusker,
    Other,
}

/// Snapshot of a real unit used while searching for the nearest one.
#[derive(Copy, Clone, Debug)]
struct UnitSnapshot {
    id: EntityId,
    owner: PlayerId,
    pos: Pos,
}

/// Runs one tick of animal herding, hunting and carcass decay.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    contact::prune(world);
    let animal_ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.resource.as_ref().is_some_and(|r| r.animal))
        .map(|entity| entity.id)
        .collect();
    for id in animal_ids {
        run_animal(world, id, events);
    }
    decay_elk_carcasses(world);
}

/// Dispatches one live animal by its node key.
fn run_animal(world: &mut World, id: EntityId, events: &mut Vec<SimEvent>) {
    match classify(world, id) {
        Some(Animal::Goat) => run_goat(world, id),
        Some(Animal::Elk) => run_elk(world, id),
        Some(Animal::Tusker) => run_tusker(world, id, events),
        Some(Animal::Other) | None => {}
    }
}

/// Classifies a live animal from its node definition, `None` for non-animals.
fn classify(world: &World, id: EntityId) -> Option<Animal> {
    let entity = world.entities.get(id)?;
    let resource = entity.resource.as_ref()?;
    if !resource.animal {
        return None;
    }
    let node = world.data.node(resource.node)?;
    Some(match node.key.as_str() {
        "goat" => Animal::Goat,
        "elk" => Animal::Elk,
        "tusker" => Animal::Tusker,
        _ => Animal::Other,
    })
}

/// Claims a goat and herds it after the owner's nearest unit.
fn run_goat(world: &mut World, id: EntityId) {
    let Some((pos, current)) = world.entities.get(id).and_then(|entity| {
        let resource = entity.resource.as_ref()?;
        Some((entity.pos, resource.owner))
    }) else {
        return;
    };
    let claim = updated_claim(world, pos, current);
    if let Some(entity) = world.entities.get_mut(id)
        && let Some(resource) = entity.resource.as_mut()
    {
        resource.owner = claim;
    }
    let Some(player) = claim else {
        stop(world, id);
        return;
    };
    let nearest = nearest_unit(world, pos, i32::MAX, |unit| unit.owner == player);
    match nearest {
        Some(unit)
            if pos.chebyshev_tiles(unit.pos) <= GOAT_FOLLOW_TILES
                && pos.dist(unit.pos) > GOAT_STOP_DISTANCE =>
        {
            follow(world, id, unit.pos);
        }
        _ => stop(world, id),
    }
}

/// Applies the goat claim rules to the claim held before this tick.
fn updated_claim(world: &World, pos: Pos, current: Option<PlayerId>) -> Option<PlayerId> {
    if let Some(owner) = current {
        // Any other player's unit within two tiles steals the claim, even when
        // the current owner's unit is closer.
        if let Some(thief) = nearest_unit(world, pos, GOAT_STEAL_TILES, |unit| unit.owner != owner)
        {
            return Some(thief.owner);
        }
        // Keep the claim while the owner still has a unit within claim reach.
        if nearest_unit(world, pos, GOAT_CLAIM_TILES, |unit| unit.owner == owner).is_some() {
            return Some(owner);
        }
    }
    // Unclaimed, or the owner's units left: the nearest unit within three tiles
    // claims the goat.
    nearest_unit(world, pos, GOAT_CLAIM_TILES, |_| true).map(|unit| unit.owner)
}

/// An elk flees the nearest real unit within three tiles, one step per tick.
fn run_elk(world: &mut World, id: EntityId) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    let Some(unit) = nearest_unit(world, pos, ELK_FLEE_TILES, |_| true) else {
        stop(world, id);
        return;
    };
    let dir_x = (i64::from(pos.x) - i64::from(unit.pos.x)).signum() as i32;
    let dir_y = (i64::from(pos.y) - i64::from(unit.pos.y)).signum() as i32;
    let dest = Pos::new(
        pos.x.saturating_add(dir_x.saturating_mul(ELK_FLEE_STEP)),
        pos.y.saturating_add(dir_y.saturating_mul(ELK_FLEE_STEP)),
    );
    flee(world, id, dest);
}

/// A tusker chases the nearest real unit within two tiles and bites every unit
/// in contact whose own 40-tick contact timer is due.
fn run_tusker(world: &mut World, id: EntityId, events: &mut Vec<SimEvent>) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    match nearest_unit(world, pos, TUSKER_CHASE_TILES, |_| true) {
        Some(unit) => follow(world, id, unit.pos),
        None => stop(world, id),
    }
    // A unit gathering from this tusker takes its own retaliation damage in the
    // gather system; skip it here so it is not hurt twice in the same tick.
    let victims: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.is_some()
                && world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
                && !gathers(entity, id)
                && pos.chebyshev_tiles(entity.pos) <= contact::CONTACT_TILES
        })
        .map(|entity| entity.id)
        .collect();
    for victim in victims {
        if !contact::strike(world, id, victim) {
            continue;
        }
        let killed = match world.entities.get_mut(victim) {
            Some(entity) if entity.unit.is_some() => {
                entity.hp = entity.hp.saturating_sub(TUSKER_BITE_DAMAGE);
                entity.hp <= 0
            }
            _ => false,
        };
        if killed {
            crate::systems::garrison::eject_before_death(world, victim);
            let owner_def = world
                .entities
                .get(victim)
                .map(|entity| (entity.owner, entity.def));
            if world.entities.remove(victim).is_some() {
                if let Some((owner, def)) = owner_def {
                    world.dead_owners.push((victim, owner, def));
                }
                events.push(SimEvent::Died { id: victim });
            }
        }
    }
}

/// True when the unit's active gather cycle targets `target`.
fn gathers(entity: &Entity, target: EntityId) -> bool {
    entity
        .unit
        .as_ref()
        .and_then(|unit| unit.gather.as_ref())
        .is_some_and(|gather| gather.target == target)
}

/// Decays every elk carcass and removes it once nothing is left.
fn decay_elk_carcasses(world: &mut World) {
    let carcass_ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.resource.as_ref().is_some_and(|resource| {
                !resource.animal
                    && world
                        .data
                        .node(resource.node)
                        .is_some_and(|node| node.key == "elk")
            })
        })
        .map(|entity| entity.id)
        .collect();
    for id in carcass_ids {
        let remove = {
            let Some(entity) = world.entities.get_mut(id) else {
                continue;
            };
            let Some(resource) = entity.resource.as_mut() else {
                continue;
            };
            resource.decay_acc += ELK_DECAY_PER_TICK;
            let decay = resource.decay_acc / DECAY_DIVISOR;
            resource.decay_acc %= DECAY_DIVISOR;
            resource.remaining = resource.remaining.saturating_sub(decay).max(0);
            resource.remaining == 0
        };
        if remove {
            world.entities.remove(id);
        }
    }
}

/// Nearest real unit within `max_tiles` Chebyshev tiles of `from` matching `accept`.
///
/// Nearest means smallest Euclidean distance; ties go to the lower `EntityId`.
fn nearest_unit<F>(world: &World, from: Pos, max_tiles: i32, accept: F) -> Option<UnitSnapshot>
where
    F: Fn(&Entity) -> bool,
{
    let mut best: Option<(i64, UnitSnapshot)> = None;
    for entity in world.entities.iter() {
        if entity.unit.is_none() || world.data.unit(entity.def).is_none() {
            continue;
        }
        if entity
            .unit
            .as_ref()
            .is_some_and(|unit| unit.garrisoned.is_some())
        {
            continue;
        }
        if !accept(entity) || from.chebyshev_tiles(entity.pos) > max_tiles {
            continue;
        }
        let candidate = UnitSnapshot {
            id: entity.id,
            owner: entity.owner,
            pos: entity.pos,
        };
        let dist = from.dist(entity.pos);
        let better = match best {
            None => true,
            Some((best_dist, best_unit)) => {
                dist < best_dist || (dist == best_dist && candidate.id < best_unit.id)
            }
        };
        if better {
            best = Some((dist, candidate));
        }
    }
    best.map(|(_, unit)| unit)
}

/// Sends an animal toward `dest`, resetting stale routing when the destination changes.
fn follow(world: &mut World, id: EntityId, dest: Pos) {
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    if unit.dest != dest {
        unit.dest = dest;
        unit.route = Route::None;
        unit.path.clear();
    }
    unit.moving = true;
}

/// Sends an elk away toward `dest`, always starting from a fresh straight move.
fn flee(world: &mut World, id: EntityId, dest: Pos) {
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    unit.dest = dest;
    unit.route = Route::None;
    unit.path.clear();
    unit.moving = true;
}

/// Stops an animal without touching its remaining routing state.
fn stop(world: &mut World, id: EntityId) {
    if let Some(entity) = world.entities.get_mut(id)
        && let Some(unit) = entity.unit.as_mut()
    {
        unit.moving = false;
    }
}
