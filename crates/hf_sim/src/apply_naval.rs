//! Naval helpers shared by building placement, construction and spawning.

use hf_core::EntityId;

use crate::entity::ResourceState;
use crate::world::World;

/// Resource node key carried by a finished Fish Trap building.
const FISH_TRAP_NODE: &str = "fish_trap";

/// True when `def` is a water building (its `special` contains `water`).
pub(crate) fn is_water_building(def: &hf_data::BuildingDef) -> bool {
    def.special.iter().any(|special| special == "water")
}

/// Special ability a builder needs for `def` (`build_trap` for water traps).
pub(crate) fn builder_special(def: &hf_data::BuildingDef) -> &'static str {
    if is_water_building(def) {
        "build_trap"
    } else {
        "build"
    }
}

/// Attaches the data-driven `fish_trap` resource node to a finished Fish Trap
/// building, seeded from the node definition's `amount_milli`.
pub(crate) fn attach_trap_resource(world: &mut World, id: EntityId) {
    let Some(owner) = world.entities.get(id).map(|entity| entity.owner) else {
        return;
    };
    let Some(def) = world.entities.get(id).and_then(|entity| {
        world
            .data
            .building(entity.def)
            .filter(|def| def.key == FISH_TRAP_NODE)
    }) else {
        return;
    };
    let _ = def;
    let Some(node_id) = world.data.node_key(FISH_TRAP_NODE) else {
        return;
    };
    let Some(amount) = world.data.node(node_id).map(|node| node.amount_milli) else {
        return;
    };
    if let Some(entity) = world.entities.get_mut(id) {
        entity.resource = Some(ResourceState {
            node: node_id,
            remaining: amount,
            max: amount,
            variant: 0,
            owner: Some(owner),
            animal: false,
            decay_acc: 0,
        });
    }
}
