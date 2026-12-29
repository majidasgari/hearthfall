//! Faction-specific unit behavior helpers: the Steppe Lasso slow status and
//! definition special lookups for unique units.

use hf_core::{DefId, EntityId};

use crate::world::World;

/// Ticks a Steppe Lasso slow lasts (5 seconds at 20 ticks per second).
const SLOW_TICKS: u32 = 100;
/// Movement-speed multiplier applied while slowed, in permille.
const SLOW_PERMILLE: u16 = 700;

/// Advances the slow status of every real unit by one tick.
pub fn run(world: &mut World) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.as_ref().is_some_and(|unit| unit.slow_ticks > 0)
                && world.data.unit(entity.def).is_some()
        })
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        if let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
        {
            unit.slow_ticks -= 1;
            if unit.slow_ticks == 0 {
                unit.slow_permille = 1000;
            }
        }
    }
}

/// Applies the slow status to `target` when it is a real unit; buildings and
/// resource nodes are ignored.
pub(crate) fn apply_slow(world: &mut World, target: EntityId) {
    let is_unit = world
        .entities
        .get(target)
        .is_some_and(|entity| entity.unit.is_some() && world.data.unit(entity.def).is_some());
    if !is_unit {
        return;
    }
    if let Some(unit) = world
        .entities
        .get_mut(target)
        .and_then(|entity| entity.unit.as_mut())
    {
        unit.slow_ticks = SLOW_TICKS;
        unit.slow_permille = SLOW_PERMILLE;
    }
}

/// True when the unit definition `def` carries the `slow` special.
pub(crate) fn slows(world: &World, def: DefId) -> bool {
    world
        .data
        .unit(def)
        .is_some_and(|unit| unit.special.iter().any(|special| special == "slow"))
}
