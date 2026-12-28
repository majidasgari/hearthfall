#![deny(clippy::float_arithmetic)]
//! Core integer types, identifiers, random numbers and math for Hearthfall.
//!
//! Everything here is deterministic and integer-only: positions are measured
//! in thousandths of a tile, resources in thousandths, and all randomness
//! comes from the single PCG32 generator.

pub mod consts;
pub mod ids;
pub mod math;
pub mod pos;
pub mod resource;
pub mod rng;

pub use consts::{
    MAX_SELECTION, NATURE_RAW, PLAYER_MAX, RES_SCALE, TICK_MS, TICKS_PER_SECOND, TILE_POS,
    TURN_TICKS,
};
pub use ids::{DefId, EntityId, PlayerId};
pub use math::{clamp_i32, facing_from_delta, isqrt};
pub use pos::{Pos, Tile};
pub use resource::Resource;
pub use rng::Pcg32;
