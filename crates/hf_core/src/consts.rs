//! Shared integer constants for the simulation.

/// Position units per tile.
pub const TILE_POS: i32 = 1000;
/// Simulation ticks per second.
pub const TICKS_PER_SECOND: u32 = 20;
/// Milliseconds per simulation tick.
pub const TICK_MS: u32 = 50;
/// Resources are stored in thousandths.
pub const RES_SCALE: i64 = 1000;
/// Number of player slots in a game.
pub const PLAYER_MAX: usize = 8;
/// Raw `PlayerId` value of the nature player.
pub const NATURE_RAW: u8 = 255;
/// Maximum number of entities in a selection.
pub const MAX_SELECTION: usize = 100;
/// Ticks per network turn.
pub const TURN_TICKS: u32 = 4;
