//! The core entity record stored in the simulation world.

use hf_core::{DefId, EntityId, PlayerId, Pos};
use serde::{Deserialize, Serialize};

/// A live object in the world: a unit, building or resource node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    pub def: DefId,
    pub owner: PlayerId,
    pub pos: Pos,
    pub hp: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_postcard_roundtrip() {
        let entity = Entity {
            id: EntityId {
                index: 7,
                generation: 3,
            },
            def: DefId(42),
            owner: PlayerId(2),
            pos: Pos::new(1500, -250),
            hp: 350,
        };
        let bytes = postcard::to_allocvec(&entity).expect("serialize entity");
        let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize entity");
        assert_eq!(restored, entity);
    }
}
