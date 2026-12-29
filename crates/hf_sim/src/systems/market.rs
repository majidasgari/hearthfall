//! Market buy/sell and tribute handling (task 14.3).

use hf_core::{PlayerId, Resource};
use serde::{Deserialize, Serialize};

use crate::event::SimEvent;
use crate::world::World;

/// Price step applied after each buy or sell, in thousandths of gold.
const PRICE_STEP: i64 = 3_000;
/// Lowest price a resource can reach.
const PRICE_MIN: i64 = 20_000;
/// Highest price a resource can reach.
const PRICE_MAX: i64 = 9_999_000;
/// Amount bought or sold per market order, in thousandths.
const TRADE_UNIT: i64 = 100_000;
/// Market buy costs 1.3x the listed price (13/10).
const BUY_NUMER: i64 = 13;
/// Market sell returns 0.7x the listed price (7/10).
const SELL_NUMER: i64 = 7;
/// Tribute recipient keeps 70% of the sent amount (7/10 tax).
const TRIBUTE_NUMER: i64 = 7;
const DENOM: i64 = 10;

/// Global market prices in thousandths of gold per 100 units of each resource.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketState {
    pub price: [i32; 4],
}

impl Default for MarketState {
    fn default() -> Self {
        Self {
            price: [100_000; 4],
        }
    }
}

/// True when `issuer` owns at least one complete `market` building.
fn has_market(world: &World, issuer: PlayerId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == issuer
            && entity
                .building
                .as_ref()
                .is_some_and(|building| building.is_complete())
            && world
                .data
                .building(entity.def)
                .is_some_and(|def| def.key == "market" || def.special.iter().any(|s| s == "market"))
    })
}

/// Computes `value * numer / denom` without overflowing for non-negative values.
fn scale(value: i64, numer: i64) -> i64 {
    (value / DENOM) * numer + (value % DENOM) * numer / DENOM
}

/// `MarketBuy`: spends gold to receive 100 units of `res`.
pub fn buy(world: &mut World, issuer: PlayerId, res: Resource) -> bool {
    if !has_market(world, issuer) {
        return false;
    }
    let idx = res.index();
    let price = i64::from(world.market.price[idx]);
    let cost = price * BUY_NUMER / DENOM;
    let gold_idx = Resource::Gold.index();
    let Some(player) = world.players.get_mut(issuer.index()) else {
        return false;
    };
    if player.resources[gold_idx] < cost {
        return false;
    }
    player.resources[gold_idx] -= cost;
    player.resources[idx] += TRADE_UNIT;
    let next = (price + PRICE_STEP).min(PRICE_MAX);
    world.market.price[idx] = next as i32;
    true
}

/// `MarketSell`: trades 100 units of `res` for gold.
pub fn sell(world: &mut World, issuer: PlayerId, res: Resource) -> bool {
    if !has_market(world, issuer) {
        return false;
    }
    let idx = res.index();
    let price = i64::from(world.market.price[idx]);
    let revenue = price * SELL_NUMER / DENOM;
    let gold_idx = Resource::Gold.index();
    let Some(player) = world.players.get_mut(issuer.index()) else {
        return false;
    };
    if player.resources[idx] < TRADE_UNIT {
        return false;
    }
    player.resources[idx] -= TRADE_UNIT;
    player.resources[gold_idx] += revenue;
    let next = (price - PRICE_STEP).max(PRICE_MIN);
    world.market.price[idx] = next as i32;
    true
}

/// `Tribute`: sends `amount` of `res` from `from` to `to`, taxing 30%.
pub fn tribute(
    world: &mut World,
    from: PlayerId,
    to: PlayerId,
    res: Resource,
    amount: i64,
    events: &mut Vec<SimEvent>,
) -> bool {
    if amount <= 0 || from == to {
        return false;
    }
    let from_index = from.index();
    let to_index = to.index();
    let sender_ok = world
        .players
        .get(from_index)
        .is_some_and(|player| player.active && player.resources[res.index()] >= amount);
    if !sender_ok {
        return false;
    }
    let receiver_ok = world
        .players
        .get(to_index)
        .is_some_and(|player| player.active);
    if !receiver_ok {
        return false;
    }
    let received = scale(amount, TRIBUTE_NUMER);
    if let Some(sender) = world.players.get_mut(from_index) {
        sender.resources[res.index()] -= amount;
    }
    if let Some(receiver) = world.players.get_mut(to_index) {
        receiver.resources[res.index()] += received;
    }
    events.push(SimEvent::Tribute {
        from,
        to,
        res,
        amount,
    });
    true
}
