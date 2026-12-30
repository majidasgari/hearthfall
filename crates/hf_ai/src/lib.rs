#![deny(clippy::float_arithmetic)]
//! Hearthfall computer opponents and the match shell that owns the world.

pub mod build_order;
mod build_order_parse;
mod build_place;
pub mod difficulty;
pub mod economy;
mod economy_gather;
mod fog_view;
pub mod game;
pub mod military;
mod military_ops;
pub mod naval;
mod naval_shore;
pub mod scout;
mod scout_queries;
pub mod state;

pub use difficulty::AiDifficulty;
pub use game::Game;
pub use state::{AiPhase, AiState};
