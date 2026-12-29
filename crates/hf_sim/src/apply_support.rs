//! `MarketBuy`, `MarketSell`, `Tribute` and `SetDiplomacy` command handlers.

use hf_core::{PlayerId, Resource};

use crate::command::Relation;
use crate::entity::UnitState;
use crate::event::SimEvent;
use crate::world::World;

pub(crate) fn market_buy(world: &mut World, issuer: PlayerId, res: Resource) -> bool {
    crate::systems::market::buy(world, issuer, res)
}

pub(crate) fn market_sell(world: &mut World, issuer: PlayerId, res: Resource) -> bool {
    crate::systems::market::sell(world, issuer, res)
}

pub(crate) fn tribute(
    world: &mut World,
    issuer: PlayerId,
    to: PlayerId,
    res: Resource,
    amount: i64,
    events: &mut Vec<SimEvent>,
) -> bool {
    crate::systems::market::tribute(world, issuer, to, res, amount, events)
}

pub(crate) fn set_diplomacy(
    world: &mut World,
    issuer: PlayerId,
    to: PlayerId,
    relation: Relation,
) -> bool {
    crate::systems::diplomacy::set_diplomacy(world, issuer, to, relation)
}

/// Clears conversion progress and trade route bookkeeping when an order changes.
pub(crate) fn clear_support(unit: &mut UnitState) {
    unit.convert_progress = 0;
    unit.heal_acc = 0;
    unit.heal_target = None;
    unit.trade_home = None;
    unit.trade_far = None;
    unit.trade_leg = 0;
}
