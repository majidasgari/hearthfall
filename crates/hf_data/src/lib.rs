//! Unit and building data definitions, loading, validation and hashing.

mod defs_building;
mod defs_unit;
mod hash;
mod load;
mod validate;

pub use defs_building::BuildingDef;
pub use defs_unit::{Bonus, Cost, UnitDef};
pub use hash::data_hash;
pub use load::{Def, GameData, LoadError, load_default, load_from_dir, load_from_str};
