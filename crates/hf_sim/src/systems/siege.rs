//! Siege deployment (phase 13, task 12.4).
//!
//! The `Deploy` command and the firing/movement gates live in `apply.rs`,
//! `combat.rs` and `movement.rs`; this system only advances the deployment
//! countdown of units that are deployed and standing still.

use hf_core::EntityId;
use hf_data::UnitDef;

use crate::entity::Route;
use crate::world::World;

/// Ticks a deployable unit needs to deploy (6 s at 20 ticks/s).
pub const DEPLOY_TICKS: u32 = 120;

/// True when `def` is a deployable unit (its `special` contains "deploy").
pub fn deployable(def: &UnitDef) -> bool {
    def.special
        .iter()
        .any(|special| special.as_str() == "deploy")
}

/// Counts down `deploy_ticks` for deployed units that are standing still.
pub fn run(world: &mut World) {
    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.unit.as_ref().is_some_and(|unit| unit.deployed))
        .map(|entity| entity.id)
        .collect();
    for id in ids {
        let Some((def, pos)) = world
            .entities
            .get(id)
            .map(|entity| (entity.def, entity.pos))
        else {
            continue;
        };
        // Only real units tick down; buildings, nodes and stale ids are ignored.
        if world.data.unit(def).is_none() {
            continue;
        }
        let Some(unit) = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
        else {
            continue;
        };
        if unit.deployed && unit.deploy_ticks > 0 {
            // A deployable that is still deploying cannot walk; snap it
            // stationary (like combat::stop_moving plus routing cleanup) so a
            // Move/Gather/AttackMove issued mid-deploy cannot deadlock it.
            unit.moving = false;
            unit.dest = pos;
            unit.route = Route::None;
            unit.path.clear();
            unit.deploy_ticks -= 1;
        }
    }
}
