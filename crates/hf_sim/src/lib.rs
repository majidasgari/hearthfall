#![deny(clippy::float_arithmetic)]
//! Hearthfall deterministic simulation: world state, entity store and commands.

pub mod apply;
mod apply_build;
mod apply_combat;
mod apply_naval;
mod apply_orders;
mod apply_research;
mod apply_rules;
mod apply_support;
pub mod checksum;
pub mod command;
pub mod entity;
pub mod event;
mod gather_rules;
pub mod map;
pub mod match_state;
pub mod mods;
mod mods_cost;
mod order_flow;
pub mod path;
pub mod player;
pub mod scenario;
pub mod store;
pub mod systems;
pub mod world;
pub mod world_build;
mod world_combat;
mod world_default;
mod world_faction;
mod world_relic;
mod world_spawn;
mod world_vision;

pub use apply::apply_command;
pub use command::{Command, Formation, Relation, Resource, Stance, Target};
pub use entity::{
    BuildingState, Entity, GatherPhase, GatherState, Order, QueueItem, ResourceState, Route,
    UnitState,
};
pub use event::SimEvent;
pub use hf_core::{DefId, EntityId, Pcg32, PlayerId, Pos, Tile};
pub use map::{Map, Terrain};
pub use match_state::{
    GameMode, GameState, MatchSettings, PlayerStats, VictoryCondition, VictoryState,
};
pub use player::Player;
pub use store::EntityStore;
pub use systems::projectile::{Projectile, ProjectileKind};
pub use world::{World, building_footprint};
