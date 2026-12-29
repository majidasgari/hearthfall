//! Tusker contact timers (phase 07b): a hit lands after 40 ticks of contact.
//!
//! Each live tusker/unit pair owns a counter stored in `World::tusk_contacts`.
//! The counter advances once per tick in which the pair is within one tile and
//! resets when the pair separates; every 40th tick of contact a strike lands.

use hf_core::EntityId;

use crate::world::World;

/// Contact ticks per strike; strikes land on the 40th, 80th, 120th ... contact tick.
pub const STRIKE_TICKS: u16 = 40;
/// Chebyshev tile distance at which a unit is in contact with a tusker.
pub const CONTACT_TILES: i32 = 1;

/// Drops contact counters for pairs that are gone or no longer in contact.
///
/// Called once per tick after movement, so a pair that separates starts its
/// next contact count from zero.
pub fn prune(world: &mut World) {
    let contacts = std::mem::take(&mut world.tusk_contacts);
    world.tusk_contacts = contacts
        .into_iter()
        .filter(|&(tusker, unit, _)| in_contact(world, tusker, unit))
        .collect();
}

/// Advances the contact counter of `(tusker, unit)` by one tick.
///
/// Returns `true` when the pair reaches `STRIKE_TICKS`; the counter then starts
/// again from zero, so a pair still in contact is hit again 40 ticks later.
pub fn strike(world: &mut World, tusker: EntityId, unit: EntityId) -> bool {
    if let Some((_, _, ticks)) = world
        .tusk_contacts
        .iter_mut()
        .find(|(t, u, _)| *t == tusker && *u == unit)
    {
        return advance(ticks);
    }
    world.tusk_contacts.push((tusker, unit, 1));
    false
}

/// Counts one more contact tick and reports whether this tick is a strike.
fn advance(ticks: &mut u16) -> bool {
    *ticks = ticks.saturating_add(1);
    if *ticks >= STRIKE_TICKS {
        *ticks = 0;
        true
    } else {
        false
    }
}

/// True when `unit` is a real unit within one tile of the live tusker `tusker`.
fn in_contact(world: &World, tusker: EntityId, unit: EntityId) -> bool {
    let Some(tusker_entity) = world.entities.get(tusker) else {
        return false;
    };
    let Some(unit_entity) = world.entities.get(unit) else {
        return false;
    };
    tusker_entity
        .resource
        .as_ref()
        .is_some_and(|resource| resource.animal)
        && world.data.unit(unit_entity.def).is_some()
        && unit_entity.pos.chebyshev_tiles(tusker_entity.pos) <= CONTACT_TILES
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::{PlayerId, Pos, Tile};

    use crate::world::World;

    fn spawn_tusker(world: &mut World, tile: Tile) -> EntityId {
        let def = world.data.node_key("tusker").expect("tusker definition");
        world.spawn_resource(def, tile).expect("tusker spawns")
    }

    fn spawn_settler(world: &mut World, tile: Tile) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler definition");
        world
            .spawn_unit(def, PlayerId(0), Pos::tile_center(tile))
            .expect("settler spawns")
    }

    #[test]
    fn strike_lands_on_the_fortieth_contact_tick_and_restarts() {
        let mut world = World::new(71);
        let tusker = spawn_tusker(&mut world, Tile { x: 10, y: 10 });
        let settler = spawn_settler(&mut world, Tile { x: 11, y: 10 });
        for tick in 1..=STRIKE_TICKS {
            assert_eq!(
                strike(&mut world, tusker, settler),
                tick == STRIKE_TICKS,
                "contact tick {tick}"
            );
        }
        for tick in 1..=STRIKE_TICKS {
            assert_eq!(
                strike(&mut world, tusker, settler),
                tick == STRIKE_TICKS,
                "second window tick {tick}"
            );
        }
    }

    #[test]
    fn prune_resets_a_pair_that_left_range_or_died() {
        let mut world = World::new(72);
        let tusker = spawn_tusker(&mut world, Tile { x: 10, y: 10 });
        let settler = spawn_settler(&mut world, Tile { x: 11, y: 10 });
        for _ in 0..STRIKE_TICKS - 1 {
            assert!(!strike(&mut world, tusker, settler));
        }
        // Leaving the tile range drops the partial count.
        world
            .entities
            .get_mut(settler)
            .expect("settler is alive")
            .pos = Pos::tile_center(Tile { x: 20, y: 20 });
        prune(&mut world);
        assert!(world.tusk_contacts.is_empty());
        world
            .entities
            .get_mut(settler)
            .expect("settler is alive")
            .pos = Pos::tile_center(Tile { x: 11, y: 10 });
        for tick in 1..=STRIKE_TICKS {
            assert_eq!(
                strike(&mut world, tusker, settler),
                tick == STRIKE_TICKS,
                "fresh contact tick {tick}"
            );
        }
    }
}
