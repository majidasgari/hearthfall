//! Entity spawning on `World`: units, resource nodes and buildings.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_data::Stat;

use crate::entity::{BuildingState, ResourceState, UnitState};
use crate::world::World;

impl World {
    /// Spawns a unit of `def` owned by `owner` at `pos`.
    ///
    /// Returns `None` unless `def` names a unit definition in `self.data`.
    pub fn spawn_unit(&mut self, def: DefId, owner: PlayerId, pos: Pos) -> Option<EntityId> {
        let hp = {
            let unit = self.data.unit(def)?;
            self.unit_stat(owner, unit, Stat::Hp)
        };
        let id = self.entities.insert(def, owner, pos, hp);
        if owner.is_player() {
            self.participants[owner.index()] = true;
        }
        if let Some(entity) = self.entities.get_mut(id) {
            let mut unit = UnitState::idle();
            unit.dest = pos;
            unit.home = pos;
            entity.unit = Some(unit);
        }
        Some(id)
    }
    /// Spawns a resource node (or animal) of `node` on `tile`.
    ///
    /// Returns `None` unless `node` names a node definition and `tile` is on the
    /// map. `hp` is 1 for ordinary nodes, except the tusker which starts with 20
    /// HP as required by hunting (spec 6.2/6.4). Animals get an idle `UnitState`
    /// so movement can walk them at the node definition's speed; plain nodes
    /// stay without unit state.
    pub fn spawn_resource(&mut self, node: DefId, tile: Tile) -> Option<EntityId> {
        if !self.map.in_bounds(tile) {
            return None;
        }
        let (amount, animal, is_tusker) = {
            let def = self.data.node(node)?;
            (def.amount_milli, def.is_animal(), def.key == "tusker")
        };
        let hp = if is_tusker { 20 } else { 1 };
        let id = self
            .entities
            .insert(node, PlayerId::NATURE, Pos::tile_center(tile), hp);
        if let Some(entity) = self.entities.get_mut(id) {
            entity.resource = Some(ResourceState {
                node,
                remaining: amount,
                max: amount,
                variant: ((u32::from(tile.x) + u32::from(tile.y)) % 4) as u8,
                owner: None,
                animal,
                decay_acc: 0,
            });
            entity.building = None;
            if animal {
                entity.unit = Some(UnitState::idle());
            }
        }
        Some(id)
    }
    /// Spawns a finished building of `def` owned by `owner` with its footprint's
    /// top-left tile at `tile`.
    ///
    /// Returns `None` unless `def` names a building definition with a non-empty
    /// footprint and the whole `w`×`h` footprint lies on the map. A `field`
    /// building also carries its 200-food field resource, owned by `owner`.
    pub fn spawn_building(&mut self, def: DefId, owner: PlayerId, tile: Tile) -> Option<EntityId> {
        let (w, h, is_field, field_node) = {
            let building = self.data.building(def)?;
            (
                building.w,
                building.h,
                building.key == "field",
                self.data.node_key("field"),
            )
        };
        let hp = {
            let building = self.data.building(def)?;
            self.building_hp_max(owner, building)
        };
        if w == 0 || h == 0 {
            return None;
        }
        let max_x = i32::from(tile.x) + i32::from(w);
        let max_y = i32::from(tile.y) + i32::from(h);
        if max_x > i32::from(self.map.width()) || max_y > i32::from(self.map.height()) {
            return None;
        }
        let pos = Pos::new(
            i32::from(tile.x) * 1000 + i32::from(w) * 500,
            i32::from(tile.y) * 1000 + i32::from(h) * 500,
        );
        let id = self.entities.insert(def, owner, pos, hp);
        if owner.is_player() {
            self.participants[owner.index()] = true;
        }
        if let Some(entity) = self.entities.get_mut(id) {
            entity.building = Some(BuildingState::complete());
            entity.resource = if is_field {
                field_node.map(|node| ResourceState {
                    node,
                    remaining: 200_000,
                    max: 200_000,
                    variant: 0,
                    owner: Some(owner),
                    animal: false,
                    decay_acc: 0,
                })
            } else {
                None
            };
        }
        crate::apply_naval::attach_trap_resource(self, id);
        Some(id)
    }
}
