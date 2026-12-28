//! The complete simulation world: tick, RNG, entities, players, map and data.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use hf_core::consts::PLAYER_MAX;
use hf_core::{DefId, EntityId, Pcg32, PlayerId, Pos, Tile};
use hf_data::{GameData, load_default};
use serde::{Deserialize, Serialize};

use crate::apply;
use crate::checksum;
use crate::command::Command;
use crate::entity::UnitState;
use crate::event::SimEvent;
use crate::map::{Map, Terrain};
use crate::path::flowfield::FlowField;
use crate::path::queue::PathQueue;
use crate::player::Player;
use crate::store::EntityStore;
use crate::systems;

/// Fixed PCG32 stream used by every world.
const WORLD_STREAM: u64 = 0x4846_4641_4c4c;

/// Everything that defines the simulation state and gets checksummed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub tick: u32,
    pub rng: Pcg32,
    pub entities: EntityStore,
    pub players: Vec<Player>,
    pub map: Map,
    pub data: GameData,
    /// Deterministic queue of A* requests.
    pub path_queue: PathQueue,
    /// Flow field cache: `(goal, layer as u8, field)`, newest last, at most 8 entries.
    pub flows: Vec<(Tile, u8, FlowField)>,
    /// Per-tile buckets of unit ids, rebuilt by the separation pass every tick.
    #[serde(skip)]
    pub sep_grid: Vec<Vec<EntityId>>,
}

impl World {
    /// Creates an empty world with a seeded RNG, eight players and the
    /// embedded default definitions.
    pub fn new(seed: u64) -> Self {
        Self::new_with(seed, default_data())
    }

    /// Creates an empty world with the given definitions.
    pub fn new_with(seed: u64, data: GameData) -> Self {
        Self {
            tick: 0,
            rng: Pcg32::new(seed, WORLD_STREAM),
            entities: EntityStore::new(),
            players: (0..PLAYER_MAX)
                .map(|index| Player::new(PlayerId(index as u8)))
                .collect(),
            map: Map::new(64, 64, Terrain::Grass),
            data,
            path_queue: PathQueue::default(),
            flows: Vec::new(),
            sep_grid: Vec::new(),
        }
    }

    /// Spawns a unit of `def` owned by `owner` at `pos`.
    ///
    /// Returns `None` unless `def` names a unit definition in `self.data`.
    pub fn spawn_unit(&mut self, def: DefId, owner: PlayerId, pos: Pos) -> Option<EntityId> {
        let hp = self.data.unit(def)?.hp;
        let id = self.entities.insert(def, owner, pos, hp);
        if let Some(entity) = self.entities.get_mut(id) {
            let mut unit = UnitState::idle();
            unit.dest = pos;
            entity.unit = Some(unit);
        }
        Some(id)
    }

    /// Applies one tick's commands in order, runs the systems and advances the
    /// tick counter.
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>) {
        for (issuer, cmd) in cmds {
            apply::apply_command(self, *issuer, cmd, events);
        }
        systems::movement::plan(self);
        systems::movement::run(self);
        self.tick = self.tick.wrapping_add(1);
    }

    /// FNV-1a 64 over the postcard encoding of the whole world.
    pub fn checksum(&self) -> u64 {
        checksum::checksum(self)
    }

    /// Returns the player with this id, if it is one of the eight player slots.
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id.index())
    }

    /// Tick number used to stamp events emitted during the current step.
    pub fn event_tick(&self) -> u32 {
        self.tick
    }
}

/// The embedded default definitions, loaded once and cloned per world.
fn default_data() -> GameData {
    static EMBEDDED: OnceLock<GameData> = OnceLock::new();
    EMBEDDED
        .get_or_init(|| {
            load_default().unwrap_or_else(|_| GameData {
                defs: Vec::new(),
                unit_ids: BTreeMap::new(),
                building_ids: BTreeMap::new(),
            })
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::Order;

    #[test]
    fn new_world_carries_default_data_and_eight_players() {
        let world = World::new(5);
        assert_eq!(world.tick, 0);
        assert_eq!(world.players.len(), PLAYER_MAX);
        assert_eq!(world.data.unit_count(), 38);
        assert_eq!(world.data.building_count(), 25);
        assert_eq!(world.event_tick(), 0);
    }

    #[test]
    fn spawn_unit_uses_definition_stats_and_rejects_buildings() {
        let mut world = World::new(5);
        let settler = world
            .data
            .unit_key("settler")
            .expect("default data has settlers");
        let id = world
            .spawn_unit(settler, PlayerId(0), Pos::new(1000, 2000))
            .expect("settler spawns");
        let entity = world.entities.get(id).expect("spawned entity is live");
        assert_eq!(entity.hp, 30);
        assert_eq!(entity.owner, PlayerId(0));
        assert_eq!(entity.pos, Pos::new(1000, 2000));
        let unit = entity.unit.as_ref().expect("spawned entity has unit state");
        assert_eq!(unit.facing, 0);
        assert_eq!(unit.order, Order::Idle);

        let hall = world
            .data
            .building_key("hall")
            .expect("default data has halls");
        assert!(
            world
                .spawn_unit(hall, PlayerId(0), Pos::new(0, 0))
                .is_none()
        );
        assert_eq!(world.entities.len(), 1);
    }

    #[test]
    fn step_runs_commands_then_movement_then_bumps_tick() {
        let mut world = World::new(9);
        let settler = world.data.unit_key("settler").expect("settler def");
        let id = world
            .spawn_unit(settler, PlayerId(0), Pos::new(0, 0))
            .expect("settler spawns");
        let mut events = Vec::new();
        let cmd = Command::Move {
            units: vec![id],
            to: Pos::new(900, 0),
            queue: false,
        };
        world.step(&[(PlayerId(0), cmd)], &mut events);
        let entity = world.entities.get(id).expect("settler is alive");
        assert_eq!(entity.pos.x, 45, "speed 900 / 20 = 45 per tick");
        assert_eq!(entity.pos.y, 0);
        assert_eq!(
            entity.unit.as_ref().map(|unit| unit.order),
            Some(Order::Move {
                to: Pos::new(900, 0)
            })
        );
        assert_eq!(world.tick, 1);
        assert_eq!(world.event_tick(), 1);
    }
}
