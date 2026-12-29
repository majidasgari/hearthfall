//! Passability rules for walls and gates (phase 13, task 12.1).
//!
//! [`crate::world::World::pass_grid_for`] asks [`passable_for`] about every
//! building footprint: a gate is open to its owner and that owner's allies,
//! while walls and every other building always block.

use hf_core::PlayerId;
use hf_data::BuildingDef;

/// True when `def` is a gate (its `special` contains "gate").
pub fn is_gate(def: &BuildingDef) -> bool {
    def.special.iter().any(|special| special == "gate")
}

/// True when `def` is a wall (its `special` contains "wall").
pub fn is_wall(def: &BuildingDef) -> bool {
    def.special.iter().any(|special| special == "wall")
}

/// True when `viewer` may walk through a building of `def` owned by `owner`.
///
/// Gates are passable for the owner and for players allied to the owner
/// (`allied` is the parent's `World::allied(viewer, owner)`); walls and every
/// other building always block. Pure function: the answer depends only on the
/// arguments, never on module state.
pub fn passable_for(viewer: PlayerId, owner: PlayerId, def: &BuildingDef, allied: bool) -> bool {
    // A wall always blocks, even if a definition were ever tagged as both.
    if is_wall(def) {
        return false;
    }
    if is_gate(def) {
        return viewer == owner || allied;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn building_def<'a>(world: &'a World, key: &str) -> &'a BuildingDef {
        let id = world.data.building_key(key).expect("building definition");
        world.data.building(id).expect("building definition")
    }

    #[test]
    fn specials_identify_gates_and_walls() {
        let world = World::new(0);
        for key in ["timber_gate", "stone_gate"] {
            let def = building_def(&world, key);
            assert!(is_gate(def), "{key} is a gate");
            assert!(!is_wall(def), "{key} is not a wall");
        }
        for key in ["palisade", "stone_wall"] {
            let def = building_def(&world, key);
            assert!(is_wall(def), "{key} is a wall");
            assert!(!is_gate(def), "{key} is not a gate");
        }
        for key in ["hall", "field", "outpost"] {
            let def = building_def(&world, key);
            assert!(!is_gate(def), "{key} is not a gate");
            assert!(!is_wall(def), "{key} is not a wall");
        }
    }

    #[test]
    fn gates_open_only_for_owner_and_allies() {
        let world = World::new(0);
        let gate = building_def(&world, "timber_gate");
        let owner = PlayerId(0);
        assert!(passable_for(owner, owner, gate, false));
        assert!(passable_for(PlayerId(2), owner, gate, true));
        assert!(!passable_for(PlayerId(1), owner, gate, false));
        // `allied == true` only describes viewer and owner; the owner still passes alone.
        assert!(passable_for(owner, owner, gate, true));
    }

    #[test]
    fn walls_and_other_buildings_always_block() {
        let world = World::new(0);
        let owner = PlayerId(0);
        for key in ["palisade", "stone_wall", "hall", "outpost"] {
            let def = building_def(&world, key);
            assert!(
                !passable_for(owner, owner, def, false),
                "{key} blocks its owner"
            );
            assert!(
                !passable_for(owner, owner, def, true),
                "{key} blocks even with allied set"
            );
            assert!(
                !passable_for(PlayerId(1), owner, def, false),
                "{key} blocks enemies"
            );
        }
    }
}
