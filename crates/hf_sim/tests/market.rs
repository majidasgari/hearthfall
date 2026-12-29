//! Integration tests for the global market and player tribute (task 14.3).

use hf_sim::{Command, PlayerId, Resource, SimEvent, Tile, World, apply_command};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_market(world: &mut World, owner: PlayerId, x: u16, y: u16) -> hf_sim::EntityId {
    let def = world.data.building_key("market").expect("market def");
    world
        .spawn_building(def, owner, Tile { x, y })
        .expect("spawn market")
}

fn run(world: &mut World, issuer: PlayerId, cmd: Command) -> bool {
    apply_command(world, issuer, &cmd, &mut Vec::new())
}

fn resources(world: &World, player: PlayerId) -> [i64; 4] {
    world.player(player).expect("player").resources
}

#[test]
fn initial_prices_and_market_requirement() {
    let mut world = World::new(1);
    assert_eq!(world.market.price, [100_000; 4]);

    // No market at all: both orders are ignored.
    world.players[0].resources = [500_000, 500_000, 500_000, 500_000];
    let before_res = resources(&world, P0);
    let before_price = world.market.price;
    assert!(!run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert!(!run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Food
        }
    ));
    assert_eq!(resources(&world, P0), before_res);
    assert_eq!(world.market.price, before_price);

    // An enemy-owned market does not count.
    spawn_market(&mut world, P1, 0, 0);
    assert!(!run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert!(!run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Food
        }
    ));
    assert_eq!(resources(&world, P0), before_res);
    assert_eq!(world.market.price, before_price);

    // An incomplete own market does not count.
    let incomplete = spawn_market(&mut world, P0, 10, 10);
    world
        .entities
        .get_mut(incomplete)
        .expect("market entity")
        .building
        .as_mut()
        .expect("building state")
        .build_ticks_left = 10;
    assert!(!run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert!(!run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Food
        }
    ));
    assert_eq!(resources(&world, P0), before_res);
    assert_eq!(world.market.price, before_price);

    // Completing it enables trading.
    world
        .entities
        .get_mut(incomplete)
        .expect("market entity")
        .building
        .as_mut()
        .expect("building state")
        .build_ticks_left = 0;
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
}

#[test]
fn buy_contract_costs_moves_price_and_clamps() {
    let mut world = World::new(2);
    world.players[0].resources = [0, 0, 1_000_000, 0];
    spawn_market(&mut world, P0, 0, 0);

    // First buy: price 100_000 -> cost 130_000, +100_000 food, price 103_000.
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    let res = resources(&world, P0);
    assert_eq!(res[Resource::Food.index()], 100_000);
    assert_eq!(res[Resource::Gold.index()], 870_000);
    assert_eq!(world.market.price[Resource::Food.index()], 103_000);
    assert_eq!(world.market.price[Resource::Timber.index()], 100_000);

    // Second buy: cost 103_000 * 13 / 10 = 133_900.
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    let res = resources(&world, P0);
    assert_eq!(res[Resource::Food.index()], 200_000);
    assert_eq!(res[Resource::Gold.index()], 736_100);
    assert_eq!(world.market.price[Resource::Food.index()], 106_000);

    // Unaffordable buy is ignored without changing anything.
    world.players[0].resources = [0, 0, 129_999, 0];
    world.market.price = [100_000; 4];
    let before_res = resources(&world, P0);
    let before_price = world.market.price;
    assert!(!run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert_eq!(resources(&world, P0), before_res);
    assert_eq!(world.market.price, before_price);

    // Buy with res == Gold pays the cost then adds 100_000 gold.
    world.players[0].resources = [0, 0, 1_000_000, 0];
    world.market.price = [100_000; 4];
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Gold
        }
    ));
    assert_eq!(
        resources(&world, P0)[Resource::Gold.index()],
        1_000_000 - 130_000 + 100_000
    );
    assert_eq!(world.market.price[Resource::Gold.index()], 103_000);

    // Price clamps at 9_999_000 after repeated buys at the cap.
    world.players[0].resources = [0, 0, 1_000_000_000, 0];
    world.market.price[Resource::Food.index()] = 9_998_000;
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert_eq!(world.market.price[Resource::Food.index()], 9_999_000);
    let gold_after_first = resources(&world, P0)[Resource::Gold.index()];
    assert_eq!(gold_after_first, 1_000_000_000 - 12_997_400);
    assert!(run(
        &mut world,
        P0,
        Command::MarketBuy {
            res: Resource::Food
        }
    ));
    assert_eq!(world.market.price[Resource::Food.index()], 9_999_000);
    assert_eq!(
        resources(&world, P0)[Resource::Gold.index()],
        gold_after_first - 12_998_700
    );
}

#[test]
fn sell_contract_revenue_stock_and_floor_clamp() {
    let mut world = World::new(3);
    world.players[0].resources = [0, 0, 0, 99_999];
    spawn_market(&mut world, P0, 0, 0);

    // Less than 100_000 units cannot be sold.
    assert!(!run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Stone
        }
    ));
    assert_eq!(resources(&world, P0), [0, 0, 0, 99_999]);
    assert_eq!(world.market.price[Resource::Stone.index()], 100_000);

    // Selling 100_000 stone returns 70_000 gold and drops price by 3_000.
    world.players[0].resources = [0, 0, 0, 200_000];
    assert!(run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Stone
        }
    ));
    let res = resources(&world, P0);
    assert_eq!(res[Resource::Stone.index()], 100_000);
    assert_eq!(res[Resource::Gold.index()], 70_000);
    assert_eq!(world.market.price[Resource::Stone.index()], 97_000);

    // Second sale uses the new price: 97_000 * 7 / 10 = 67_900.
    assert!(run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Stone
        }
    ));
    let res = resources(&world, P0);
    assert_eq!(res[Resource::Stone.index()], 0);
    assert_eq!(res[Resource::Gold.index()], 70_000 + 67_900);
    assert_eq!(world.market.price[Resource::Stone.index()], 94_000);

    // Price clamps at 20_000 when selling near the floor.
    world.players[0].resources = [0, 0, 0, 200_000];
    world.market.price[Resource::Stone.index()] = 21_000;
    assert!(run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Stone
        }
    ));
    assert_eq!(world.market.price[Resource::Stone.index()], 20_000);
    assert_eq!(
        resources(&world, P0)[Resource::Gold.index()],
        21_000 * 7 / 10
    );

    // Selling again at the floor keeps the price at 20_000.
    let gold_after_first = resources(&world, P0)[Resource::Gold.index()];
    world.players[0].resources = [0, 0, gold_after_first, 100_000];
    assert!(run(
        &mut world,
        P0,
        Command::MarketSell {
            res: Resource::Stone
        }
    ));
    assert_eq!(world.market.price[Resource::Stone.index()], 20_000);
    assert_eq!(
        resources(&world, P0)[Resource::Gold.index()],
        gold_after_first + 20_000 * 7 / 10
    );
    assert_eq!(resources(&world, P0)[Resource::Stone.index()], 0);
}

#[test]
fn tribute_taxes_and_emits_event() {
    let mut world = World::new(4);
    world.players[0].resources = [200_000, 0, 0, 0];
    world.players[1].resources = [0; 4];
    let mut events = Vec::new();

    assert!(apply_command(
        &mut world,
        P0,
        &Command::Tribute {
            to: P1,
            res: Resource::Food,
            amount: 100_000,
        },
        &mut events,
    ));
    assert_eq!(resources(&world, P0), [100_000, 0, 0, 0]);
    assert_eq!(resources(&world, P1), [70_000, 0, 0, 0]);
    assert_eq!(
        events,
        vec![SimEvent::Tribute {
            from: P0,
            to: P1,
            res: Resource::Food,
            amount: 100_000,
        }]
    );

    // Integer floor on the taxed amount: 100_001 * 7 / 10 = 70_000.
    events.clear();
    world.players[0].resources = [100_001, 0, 0, 0];
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Tribute {
            to: P1,
            res: Resource::Food,
            amount: 100_001,
        },
        &mut events,
    ));
    assert_eq!(resources(&world, P0), [0, 0, 0, 0]);
    assert_eq!(resources(&world, P1), [140_000, 0, 0, 0]);
    assert_eq!(
        events,
        vec![SimEvent::Tribute {
            from: P0,
            to: P1,
            res: Resource::Food,
            amount: 100_001,
        }]
    );
}

#[test]
fn tribute_rejections_leave_state_untouched() {
    let mut world = World::new(5);
    world.players[0].resources = [100_000, 0, 0, 0];
    world.players[1].resources = [0; 4];
    let before0 = resources(&world, P0);
    let before1 = resources(&world, P1);

    let try_tribute = |world: &mut World, from: PlayerId, to: PlayerId, amount: i64| {
        let mut events = Vec::new();
        let ok = apply_command(
            world,
            from,
            &Command::Tribute {
                to,
                res: Resource::Food,
                amount,
            },
            &mut events,
        );
        assert!(!ok);
        assert!(events.is_empty());
    };

    // Non-positive amounts.
    try_tribute(&mut world, P0, P1, 0);
    try_tribute(&mut world, P0, P1, -500);

    // Insufficient funds.
    try_tribute(&mut world, P0, P1, 100_001);

    // Self tribute.
    try_tribute(&mut world, P0, P0, 1);

    // Non-existent player slot and nature.
    try_tribute(&mut world, P0, PlayerId(8), 1_000);
    try_tribute(&mut world, P0, PlayerId::NATURE, 1_000);

    // Inactive recipient.
    world.players[2].active = false;
    try_tribute(&mut world, P0, PlayerId(2), 1_000);

    // Inactive sender.
    world.players[0].active = false;
    try_tribute(&mut world, P0, P1, 1_000);
    world.players[0].active = true;

    assert_eq!(resources(&world, P0), before0);
    assert_eq!(resources(&world, P1), before1);
    assert_eq!(
        resources(&world, PlayerId(2)),
        [200_000, 200_000, 100_000, 200_000]
    );
}
