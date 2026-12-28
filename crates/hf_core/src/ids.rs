//! Typed entity and player identifiers.

use serde::{Deserialize, Serialize};

use crate::consts::{NATURE_RAW, PLAYER_MAX};

/// Handle to an entity slot, versioned by its generation.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId {
    pub index: u32,
    pub generation: u32,
}

/// Player slot, or the special nature player.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

/// Index into the loaded definition tables.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DefId(pub u16);

impl PlayerId {
    /// Owner of trees, mines and other natural objects.
    pub const NATURE: PlayerId = PlayerId(NATURE_RAW);

    /// Player slot as an index into `World::players`.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// True for the nature player.
    pub const fn is_nature(self) -> bool {
        self.0 == NATURE_RAW
    }

    /// True for a playable player slot.
    pub const fn is_player(self) -> bool {
        self.0 < PLAYER_MAX as u8
    }
}

#[cfg(test)]
mod tests {
    use super::{DefId, EntityId, PlayerId};

    #[test]
    fn player_predicates() {
        assert!(PlayerId::NATURE.is_nature());
        assert_eq!(PlayerId::NATURE.0, 255);
        assert_eq!(PlayerId::NATURE.index(), 255);
        assert!(!PlayerId::NATURE.is_player());

        for raw in 0..8u8 {
            let id = PlayerId(raw);
            assert!(id.is_player());
            assert!(!id.is_nature());
            assert_eq!(id.index(), usize::from(raw));
        }
        assert!(!PlayerId(8).is_player());
        assert!(!PlayerId(8).is_nature());
        assert!(!PlayerId(254).is_player());
        assert!(!PlayerId(254).is_nature());
    }

    #[test]
    fn entity_id_orders_by_index_then_generation() {
        let lower = EntityId {
            index: 0,
            generation: u32::MAX,
        };
        let higher = EntityId {
            index: 1,
            generation: 0,
        };
        assert!(lower < higher);
        assert!(
            EntityId {
                index: 4,
                generation: 1
            } < EntityId {
                index: 4,
                generation: 2
            }
        );
        assert_eq!(
            EntityId::default(),
            EntityId {
                index: 0,
                generation: 0
            }
        );

        let mut ids = vec![
            EntityId {
                index: 2,
                generation: 0,
            },
            EntityId {
                index: 1,
                generation: 3,
            },
            EntityId {
                index: 1,
                generation: 1,
            },
        ];
        ids.sort();
        assert_eq!(
            ids,
            vec![
                EntityId {
                    index: 1,
                    generation: 1
                },
                EntityId {
                    index: 1,
                    generation: 3
                },
                EntityId {
                    index: 2,
                    generation: 0
                }
            ]
        );
    }

    #[test]
    fn other_ids_compare_by_value() {
        assert!(PlayerId(0) < PlayerId(1));
        assert!(PlayerId(0) < PlayerId::NATURE);
        assert!(DefId(1) < DefId(2));
        assert!(DefId(0) < DefId(u16::MAX));
        assert_eq!(DefId(7), DefId(7));
    }
}
