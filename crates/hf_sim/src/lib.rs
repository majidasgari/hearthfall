#![deny(clippy::float_arithmetic)]
//! Hearthfall deterministic simulation: world state, entity store and commands.

pub mod apply;
pub mod checksum;
pub mod command;
pub mod entity;
pub mod event;
pub mod map;
pub mod path;
pub mod player;
pub mod store;
pub mod systems;
pub mod world;

pub use apply::apply_command;
pub use command::{Command, Formation, Relation, Resource, Stance, Target};
pub use entity::{
    BuildingState, Entity, GatherPhase, GatherState, Order, ResourceState, Route, UnitState,
};
pub use event::SimEvent;
pub use hf_core::{DefId, EntityId, Pcg32, PlayerId, Pos, Tile};
pub use map::{Map, Terrain};
pub use player::Player;
pub use store::EntityStore;
pub use world::{World, building_footprint};
