//! Diplomacy command handling (task 14.5).

use hf_core::PlayerId;

use crate::command::Relation;
use crate::world::World;

/// `SetDiplomacy`: sets the relation in both directions between issuer and `to`.
///
/// Both slots must be active players and distinct; invalid commands are
/// ignored and return `false`. Only the two matrix entries between the pair
/// change.
pub fn set_diplomacy(
    world: &mut World,
    issuer: PlayerId,
    to: PlayerId,
    relation: Relation,
) -> bool {
    if issuer == to {
        return false;
    }
    let (Some(from_player), Some(to_player)) = (world.player(issuer), world.player(to)) else {
        return false;
    };
    if !from_player.active || !to_player.active {
        return false;
    }
    let from = issuer.index();
    let target = to.index();
    if from >= 8 || target >= 8 {
        return false;
    }
    world.diplomacy[from][target] = relation;
    world.diplomacy[target][from] = relation;
    true
}
