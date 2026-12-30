//! The complete simulation world: tick, RNG, entities, players, map and data.

use hf_core::consts::PLAYER_MAX;
use hf_core::{DefId, EntityId, Pcg32, PlayerId, Pos, Tile};
use hf_data::{GameData, Stat};
use serde::{Deserialize, Serialize};

use crate::apply;
use crate::checksum;
use crate::command::{Command, Relation};
use crate::entity::{BuildingState, ResourceState, UnitState};
use crate::event::SimEvent;
use crate::map::{Map, Terrain};
use crate::match_state::{GameState, MatchSettings, PlayerStats, VictoryState};
use crate::path::flowfield::FlowField;
use crate::path::queue::PathQueue;
use crate::path::{MoveLayer, PassGrid};
use crate::player::Player;
use crate::store::EntityStore;
use crate::systems;
use crate::systems::market::MarketState;
use crate::systems::projectile::Projectile;

pub use crate::world_default::building_footprint;
pub(crate) use crate::world_default::building_origin;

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
    /// Tusker contact counters: `(tusker, unit, contact ticks since last strike)`.
    pub tusk_contacts: Vec<(EntityId, EntityId, u16)>,
    /// Projectiles in flight, resolved in insertion order.
    pub projectiles: Vec<Projectile>,
    /// Entity positions at the end of the previous tick, for the Trajectory lead.
    pub last_pos: Vec<(EntityId, Pos)>,
    /// Per-tile buckets of unit ids, rebuilt by the separation pass every tick.
    #[serde(skip)]
    pub sep_grid: Vec<Vec<EntityId>>,
    /// Global market prices in thousandths of gold per 100 units (task 14.3).
    pub market: MarketState,
    /// Symmetric pairwise diplomacy matrix between the eight player slots.
    pub diplomacy: [[Relation; 8]; 8],
    /// Victory condition bookkeeping (phase 19).
    pub victory: VictoryState,
    /// Running or ended (phase 19).
    pub state: GameState,
    /// Lobby options used for this match (phase 19).
    pub settings: MatchSettings,
    /// Per-player score statistics (phase 19).
    pub stats: [PlayerStats; 8],
    /// Ticks remaining in the opening non-aggression treaty.
    pub treaty_ticks_left: u32,
    /// Monarch entity per player in Crown mode.
    pub crown_unit: [Option<EntityId>; 8],
    /// Owners of entities removed this tick, for event-only statistics.
    #[serde(skip)]
    pub dead_owners: Vec<(EntityId, PlayerId, DefId)>,
    /// Player slots that have ever spawned a unit or building this match.
    #[serde(default)]
    pub participants: [bool; 8],
}

impl World {
    /// Creates an empty world with a seeded RNG, eight players and the
    /// embedded default definitions.
    pub fn new(seed: u64) -> Self {
        Self::new_with(seed, crate::world_default::default_data())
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
            tusk_contacts: Vec::new(),
            projectiles: Vec::new(),
            last_pos: Vec::new(),
            sep_grid: Vec::new(),
            market: MarketState::default(),
            diplomacy: crate::world_default::default_diplomacy(),
            victory: VictoryState::standard(),
            state: GameState::Running,
            settings: MatchSettings::default(),
            stats: std::array::from_fn(|_| PlayerStats::default()),
            treaty_ticks_left: 0,
            crown_unit: [None; 8],
            dead_owners: Vec::new(),
            participants: [false; 8],
        }
    }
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

    /// Applies one tick's commands in order, runs the systems and advances the
    /// tick counter.
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>) {
        let event_start = events.len();
        self.dead_owners.clear();
        for (issuer, cmd) in cmds {
            apply::apply_command(self, *issuer, cmd, events);
        }
        crate::order_flow::progress(self);
        systems::patrol::run(self);
        systems::faction::run(self);
        systems::garrison::run(self);
        systems::target::run(self);
        systems::movement::plan(self);
        systems::movement::run(self);
        systems::siege::run(self);
        systems::gather::run(self, events);
        systems::naval::run(self, events);
        systems::relic::run(self, events);
        systems::herd::run(self, events);
        systems::construct::run(self, events);
        systems::heal::run(self, events);
        systems::convert::run(self, events);
        systems::trade::run(self, events);
        systems::production::run(self, events);
        systems::research::run(self, events);
        systems::tower::run(self, events);
        systems::combat::run(self, events);
        systems::projectile::run(self, events);
        systems::death::run(self, events);
        systems::stats::run(self, &events[event_start..]);
        if self.treaty_ticks_left > 0 {
            self.treaty_ticks_left -= 1;
        }
        if let Some(event) = systems::victory::run(self) {
            events.push(event);
        }
        self.snapshot_positions();
        if self
            .tick
            .is_multiple_of(systems::vision::VISION_INTERVAL_TICKS)
        {
            systems::vision::run(self);
        }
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

    /// Movement speed of `entity` in position units per second.
    ///
    /// Units use their unit definition; live animal nodes use their node
    /// definition; buildings, plain nodes, carcasses and stale ids move at 0.
    pub fn speed_of(&self, entity: EntityId) -> i32 {
        let Some(entity) = self.entities.get(entity) else {
            return 0;
        };
        if let Some(unit) = self.data.unit(entity.def) {
            let speed = self.unit_stat(entity.owner, unit, Stat::SpeedPermille);
            if let Some(state) = entity.unit.as_ref()
                && state.slow_ticks > 0
            {
                return (i64::from(speed) * i64::from(state.slow_permille) / 1000) as i32;
            }
            return speed;
        }
        match self.data.node(entity.def) {
            Some(node)
                if node.is_animal()
                    && entity
                        .resource
                        .as_ref()
                        .is_some_and(|resource| resource.animal) =>
            {
                node.speed
            }
            _ => 0,
        }
    }

    /// Builds the passability grid for `layer` for a neutral observer.
    ///
    /// Every gate is closed for a neutral observer, so this is the placement
    /// grid; pathfinding uses [`World::pass_grid_for`] with the moving unit's owner.
    pub fn pass_grid(&self, layer: MoveLayer) -> PassGrid {
        self.pass_grid_for(PlayerId::NATURE, layer)
    }

    /// Builds the passability grid for `layer` as seen by `player`.
    ///
    /// Starts from the terrain grid, then blocks the tile of every resource
    /// entity whose node blocks movement (on all layers). On Land and
    /// Amphibious, every building footprint blocks except fields, which are
    /// walkable food (SPEC 5.3); a gate's footprint is passable for its owner
    /// and for players allied to the owner (`World::allied`) and blocked for
    /// everyone else, while walls always block. On Water, footprints of water
    /// buildings (special `water`, from site spawn to completion) block every
    /// player regardless of owner or gate logic; all other buildings never
    /// block Water.
    pub fn pass_grid_for(&self, player: PlayerId, layer: MoveLayer) -> PassGrid {
        let mut grid = PassGrid::from_map(&self.map, layer);
        for entity in self.entities.iter() {
            if let Some(resource) = entity.resource.as_ref()
                && self
                    .data
                    .node(resource.node)
                    .is_some_and(|node| node.blocks)
            {
                grid.set(entity.pos.tile(), false);
            }
            if entity.building.is_none() {
                continue;
            }
            let Some(def) = self.data.building(entity.def) else {
                continue;
            };
            let water_building = crate::apply_naval::is_water_building(def);
            let blocks = if layer == MoveLayer::Water {
                water_building
            } else {
                def.key != "field"
                    && (water_building
                        || !crate::systems::gate::passable_for(
                            player,
                            entity.owner,
                            def,
                            self.allied(player, entity.owner),
                        ))
            };
            if !blocks {
                continue;
            }
            let Some(origin) = building_origin(def, entity.pos) else {
                continue;
            };
            let (top_left, bottom_right) = building_footprint(def, origin);
            for y in top_left.y..=bottom_right.y {
                for x in top_left.x..=bottom_right.x {
                    grid.set(Tile { x, y }, false);
                }
            }
        }
        grid
    }
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "world_pass_tests.rs"]
mod pass_tests;
