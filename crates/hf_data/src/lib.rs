//! Unit, building and resource-node data definitions, loading, validation and hashing.

#[macro_use]
mod error;
mod defs_building;
mod defs_node;
mod defs_unit;
mod hash;
mod load;
mod validate;
mod validate_nodes;

pub use defs_building::BuildingDef;
pub use defs_node::NodeDef;
pub use defs_unit::{Bonus, Cost, UnitDef};
pub use error::LoadError;
pub use hash::data_hash;
pub use load::{Def, GameData, load_default, load_from_dir, load_from_str};
