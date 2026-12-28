//! Generational entity storage for Hearthfall's simulation.

use hf_core::{DefId, EntityId, PlayerId, Pos};
use serde::{Deserialize, Serialize};

use crate::entity::Entity;

/// Generation assigned to the first occupant of a slot.
const FIRST_GENERATION: u32 = 1;

/// Slot-based entity storage.
///
/// `slots` holds the live entities, `generations` holds one generation counter
/// per slot, and `free` lists the indices of empty slots. The free list may be
/// in any order; reuse always takes the lowest free index. Removing an entity
/// bumps its slot's generation, so stale ids never resolve again.
///
/// Serialized state contains only fixed-width integers: the live entities in
/// `Vec<Option<Entity>>`, the free list `Vec<u32>` and the generation counters
/// `Vec<u32>`. No `usize` crosses the wire.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EntityStore {
    slots: Vec<Option<Entity>>,
    free: Vec<u32>,
    generations: Vec<u32>,
}

impl EntityStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts an entity and returns its fresh id.
    ///
    /// Reuses the lowest free slot if there is one, otherwise appends a new
    /// slot. A new slot starts at generation 1; a reused slot keeps its current
    /// generation.
    pub fn insert(&mut self, def: DefId, owner: PlayerId, pos: Pos, hp: i32) -> EntityId {
        let (index, generation) = match self.free.iter().enumerate().min_by_key(|&(_, slot)| slot) {
            Some((free_pos, &slot)) => {
                self.free.swap_remove(free_pos);
                (slot, self.generations[slot as usize])
            }
            None => {
                let slot = self.slots.len() as u32;
                self.slots.push(None);
                self.generations.push(FIRST_GENERATION);
                (slot, FIRST_GENERATION)
            }
        };
        let id = EntityId { index, generation };
        self.slots[index as usize] = Some(Entity {
            id,
            def,
            owner,
            pos,
            hp,
            unit: None,
            building: None,
            resource: None,
        });
        id
    }

    /// Returns the live entity for `id`, or `None` if `id` is stale.
    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        let entity = self.slots.get(id.index as usize)?.as_ref()?;
        (entity.id == id).then_some(entity)
    }

    /// Returns a mutable reference to the live entity for `id`.
    ///
    /// Returns `None` if `id` is stale. The returned reference allows field
    /// mutations; callers are expected to leave `Entity::id` untouched.
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        let entity = self.slots.get_mut(id.index as usize)?.as_mut()?;
        (entity.id == id).then_some(entity)
    }

    /// Removes the live entity for `id` and returns it.
    ///
    /// Removing bumps the slot's generation (saturating) and returns the slot
    /// to the free list, so `id` and all older ids for that slot are stale
    /// afterwards. Returns `None` without changes if `id` is stale.
    pub fn remove(&mut self, id: EntityId) -> Option<Entity> {
        let index = id.index as usize;
        if !matches!(self.slots.get(index), Some(Some(entity)) if entity.id == id) {
            return None;
        }
        let entity = self.slots.get_mut(index)?.take()?;
        let generation = self.generations.get_mut(index)?;
        *generation = generation.saturating_add(1);
        self.free.push(id.index);
        Some(entity)
    }

    /// Returns `true` if `id` currently resolves to a live entity.
    pub fn contains(&self, id: EntityId) -> bool {
        self.get(id).is_some()
    }

    /// Iterates live entities in slot order, skipping empty slots.
    pub fn iter(&self) -> impl Iterator<Item = &Entity> {
        self.slots.iter().flatten()
    }

    /// Number of live entities.
    pub fn len(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// Returns `true` when the store holds no live entities.
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(store: &mut EntityStore, def: u16) -> EntityId {
        store.insert(DefId(def), PlayerId(0), Pos::new(10, 20), 100)
    }

    #[test]
    fn new_store_is_empty() {
        let store = EntityStore::new();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
        assert_eq!(store.iter().count(), 0);
        let default_store = EntityStore::default();
        assert!(default_store.is_empty());
        assert_eq!(default_store.len(), 0);
    }

    #[test]
    fn insert_get_get_mut_remove_contains_iter_len() {
        let mut store = EntityStore::new();
        let id = store.insert(DefId(3), PlayerId(2), Pos::new(100, 200), 250);
        assert_eq!(
            id,
            EntityId {
                index: 0,
                generation: 1
            }
        );
        assert!(store.contains(id));
        assert_eq!(store.len(), 1);
        assert!(!store.is_empty());

        let entity = store.get(id).expect("inserted entity resolves");
        assert_eq!(entity.id, id);
        assert_eq!(entity.def, DefId(3));
        assert_eq!(entity.owner, PlayerId(2));
        assert_eq!(entity.pos, Pos::new(100, 200));
        assert_eq!(entity.hp, 250);

        store.get_mut(id).expect("live entity is mutable").hp = 123;
        assert_eq!(store.get(id).expect("still live").hp, 123);
        assert_eq!(store.get(id).expect("id unchanged").id, id);

        let removed = store.remove(id).expect("live entity is removed");
        assert_eq!(removed.id, id);
        assert_eq!(removed.hp, 123);
        assert!(!store.contains(id));
        assert!(store.get(id).is_none());
        assert!(store.get_mut(id).is_none());
        assert!(store.remove(id).is_none());
        assert_eq!(store.len(), 0);
        assert!(store.is_empty());
        assert_eq!(store.iter().count(), 0);
    }

    #[test]
    fn iter_yields_live_entities_in_slot_order() {
        let mut store = EntityStore::new();
        let a = sample(&mut store, 0);
        let b = sample(&mut store, 1);
        let c = sample(&mut store, 2);
        assert_eq!(store.remove(b).expect("b is live").id, b);
        let d = sample(&mut store, 3);
        assert_eq!(d.index, b.index);
        let ids: Vec<EntityId> = store.iter().map(|entity| entity.id).collect();
        assert_eq!(ids, [a, d, c]);
        assert_eq!(store.len(), 3);
    }

    #[test]
    fn default_and_stale_ids_never_resolve() {
        let mut store = EntityStore::new();
        let live = store.insert(DefId(0), PlayerId(0), Pos::new(1, 2), 3);
        assert_eq!(
            live,
            EntityId {
                index: 0,
                generation: 1
            }
        );
        let wrong_generation = EntityId {
            index: live.index,
            generation: live.generation + 1,
        };
        let zero_generation = EntityId {
            index: 0,
            generation: 0,
        };
        let out_of_range = EntityId {
            index: 7,
            generation: 1,
        };
        assert_eq!(EntityId::default(), zero_generation);
        for stale in [wrong_generation, zero_generation, out_of_range] {
            assert!(store.get(stale).is_none());
            assert!(store.get_mut(stale).is_none());
            assert!(!store.contains(stale));
            assert!(store.remove(stale).is_none());
        }
        assert!(store.contains(live));
        assert_eq!(store.len(), 1);
        // Failed removes must not have added slot 0 to the free list.
        let next = sample(&mut store, 1);
        assert_eq!(
            next,
            EntityId {
                index: 1,
                generation: 1
            }
        );
    }

    #[test]
    fn insert_reuses_lowest_free_index_before_appending() {
        let mut store = EntityStore::new();
        let a = sample(&mut store, 0);
        let b = sample(&mut store, 1);
        let c = sample(&mut store, 2);
        assert_eq!((a.index, b.index, c.index), (0, 1, 2));
        assert!(store.remove(c).is_some());
        assert!(store.remove(a).is_some());
        // The free list is now [2, 0]; slot 0 is the lowest free index.
        let reused_zero = sample(&mut store, 3);
        assert_eq!(
            reused_zero,
            EntityId {
                index: 0,
                generation: 2
            }
        );
        let reused_two = sample(&mut store, 4);
        assert_eq!(
            reused_two,
            EntityId {
                index: 2,
                generation: 2
            }
        );
        let appended = sample(&mut store, 5);
        assert_eq!(
            appended,
            EntityId {
                index: 3,
                generation: 1
            }
        );
        // Slot 1 was never removed and still holds the original entity.
        assert_eq!(store.get(b).map(|entity| entity.id), Some(b));
        assert_eq!(store.len(), 4);
    }

    #[test]
    fn removed_id_never_resolves_again() {
        let mut store = EntityStore::new();
        let first = store.insert(DefId(1), PlayerId(0), Pos::new(0, 0), 100);
        let second = store.insert(DefId(2), PlayerId(1), Pos::new(1, 1), 200);
        let removed = store.remove(first).expect("first is live");
        assert_eq!(removed.id, first);
        assert_eq!(removed.def, DefId(1));
        assert_eq!(removed.owner, PlayerId(0));
        assert_eq!(removed.pos, Pos::new(0, 0));
        assert_eq!(removed.hp, 100);
        assert!(!store.contains(first));
        assert!(store.get(first).is_none());
        assert!(store.get_mut(first).is_none());
        assert!(store.remove(first).is_none());

        let reused = sample(&mut store, 3);
        assert_eq!(
            reused,
            EntityId {
                index: first.index,
                generation: first.generation + 1
            }
        );
        // The old id stays stale even though its slot is occupied again.
        assert!(!store.contains(first));
        assert!(store.get(first).is_none());
        assert!(store.remove(first).is_none());
        assert!(store.contains(reused));
        // Removing the stale id twice must not free slot 0 a second time.
        let appended = sample(&mut store, 4);
        assert_eq!(
            appended,
            EntityId {
                index: 2,
                generation: 1
            }
        );
        assert!(store.contains(second));
        assert_eq!(store.len(), 3);
    }

    #[test]
    fn generation_starts_at_one_and_never_decreases() {
        let mut store = EntityStore::new();
        let mut previous_generation = 0;
        for round in 0..5 {
            let id = store.insert(DefId(0), PlayerId(0), Pos::new(round, round), round);
            assert_eq!(id.index, 0);
            assert_eq!(id.generation, previous_generation + 1);
            previous_generation = id.generation;
            assert_eq!(store.get(id).map(|entity| entity.id), Some(id));
            let removed = store.remove(id).expect("live entity is removed");
            assert_eq!(removed.id, id);
            assert!(store.remove(id).is_none());
        }
        assert_eq!(previous_generation, 5);
        assert!(store.is_empty());
    }

    #[test]
    fn postcard_roundtrip_preserves_free_list_and_generations() {
        let mut store = EntityStore::new();
        let a = store.insert(DefId(1), PlayerId(0), Pos::new(0, 0), 10);
        let b = store.insert(DefId(2), PlayerId(1), Pos::new(1000, 0), 20);
        let c = store.insert(DefId(3), PlayerId(2), Pos::new(2000, 0), 30);
        let d = store.insert(DefId(4), PlayerId(3), Pos::new(3000, 0), 40);
        assert_eq!((a.index, b.index, c.index, d.index), (0, 1, 2, 3));
        assert!(store.remove(c).is_some());
        assert!(store.remove(a).is_some());
        // The free list is deliberately unsorted ([2, 0]).
        store.get_mut(b).expect("b is live").hp = 77;

        let bytes = postcard::to_allocvec(&store).expect("serialize store");
        let mut restored: EntityStore = postcard::from_bytes(&bytes).expect("deserialize store");
        let reencoded = postcard::to_allocvec(&restored).expect("re-serialize store");
        assert_eq!(reencoded, bytes);

        assert_eq!(restored.len(), 2);
        assert!(restored.get(a).is_none());
        assert!(restored.get(c).is_none());
        assert_eq!(restored.get(b).expect("b survived").hp, 77);
        assert_eq!(restored.get(d).expect("d survived").def, DefId(4));

        // Reuse follows the restored unsorted free list, lowest index first,
        // and keeps the bumped generation of each slot.
        let reused_low = sample(&mut restored, 5);
        assert_eq!(
            reused_low,
            EntityId {
                index: 0,
                generation: 2
            }
        );
        let reused_high = sample(&mut restored, 6);
        assert_eq!(
            reused_high,
            EntityId {
                index: 2,
                generation: 2
            }
        );
        let appended = sample(&mut restored, 7);
        assert_eq!(
            appended,
            EntityId {
                index: 4,
                generation: 1
            }
        );
        assert!(restored.get(b).is_some());
        assert!(restored.get(d).is_some());
        assert_eq!(restored.len(), 5);
    }
}
