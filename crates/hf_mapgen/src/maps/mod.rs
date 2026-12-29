//! Map recipes (SPEC 5.10). One module per map name.

use crate::GeneratedMap;

pub mod coastline;
pub mod deepwood;
pub mod great_lake;
pub mod highlands;
pub mod islands;
pub mod open_plains;
pub mod twin_rivers;
pub mod walled_holds;

/// Dispatches a validated map name to its recipe.
pub fn build(name: &str, size: u16, players: u8, seed: u64, teams: &[u8]) -> Option<GeneratedMap> {
    Some(match name {
        "open_plains" => open_plains::generate(size, players, seed, teams),
        "deepwood" => deepwood::generate(size, players, seed, teams),
        "islands" => islands::generate(size, players, seed, teams),
        "twin_rivers" => twin_rivers::generate(size, players, seed, teams),
        "great_lake" => great_lake::generate(size, players, seed, teams),
        "walled_holds" => walled_holds::generate(size, players, seed, teams),
        "highlands" => highlands::generate(size, players, seed, teams),
        "coastline" => coastline::generate(size, players, seed, teams),
        _ => return None,
    })
}
