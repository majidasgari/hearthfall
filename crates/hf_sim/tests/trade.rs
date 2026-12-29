//! Trade wagon and trade barge integration tests (task 14.4).

use hf_sim::{
    Command, EntityId, Order, PlayerId, Pos, Relation, Resource, SimEvent, Terrain, Tile, World,
};

fn place(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn gather(owner: PlayerId, unit: EntityId, target: EntityId) -> (PlayerId, Command) {
    (
        owner,
        Command::Gather {
            units: vec![unit],
            target,
            queue: false,
        },
    )
}

fn step(world: &mut World, cmds: &[(PlayerId, Command)]) {
    let mut events: Vec<SimEvent> = Vec::new();
    world.step(cmds, &mut events);
}

fn step_empty(world: &mut World) {
    step(world, &[]);
}

fn gold(world: &World, player: u8) -> i64 {
    world.players[usize::from(player)].resources[Resource::Gold.index()]
}

fn unit(world: &World, id: EntityId) -> &hf_sim::UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state")
}

fn pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is alive").pos
}

/// Steps until `player`'s gold rises above `before`; returns the delta.
fn wait_for_yield(world: &mut World, player: u8, before: i64, max_ticks: usize) -> i64 {
    for _ in 0..max_ticks {
        step_empty(world);
        let now = gold(world, player);
        if now > before {
            return now - before;
        }
    }
    panic!("no trade yield within {max_ticks} ticks");
}

#[test]
fn wagon_trip_yields_distance_max_10_times_300_and_repeats() {
    let mut world = World::new(1);
    let p0 = PlayerId(0);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    let far = place(&mut world, "market", p0, Tile { x: 20, y: 4 });
    // Home center tile (6,6), far center tile (22,6): distance 16 tiles.
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    let start = gold(&world, 0);
    step(&mut world, &[gather(p0, wagon, home)]);
    assert_eq!(unit(&world, wagon).trade_far, Some(far));

    let first = wait_for_yield(&mut world, 0, start, 3000);
    assert_eq!(first, 16 * 300);
    let after_first = gold(&world, 0);
    assert_eq!(unit(&world, wagon).trade_leg, 1);
    assert_eq!(unit(&world, wagon).order, Order::Gather { target: home });
    assert_eq!(unit(&world, wagon).trade_home, Some(home));

    let second = wait_for_yield(&mut world, 0, after_first, 6000);
    assert_eq!(second, 16 * 300);
    assert_eq!(gold(&world, 0), start + 2 * 16 * 300);
    let u = unit(&world, wagon);
    assert_eq!(u.order, Order::Gather { target: home });
    assert!(u.gather.is_some());
    assert_eq!(u.trade_home, Some(home));
}

#[test]
fn nearest_far_is_chosen_with_smallest_id_tie_break() {
    let mut world = World::new(2);
    let p0 = PlayerId(0);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    // Two own markets both 8 tiles from home center tile (6,6); first spawned wins.
    let tie_first = place(&mut world, "market", p0, Tile { x: 12, y: 8 });
    let _tie_second = place(&mut world, "market", p0, Tile { x: 12, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    step(&mut world, &[gather(p0, wagon, home)]);
    assert_eq!(unit(&world, wagon).trade_far, Some(tie_first));

    // Smaller distance beats a smaller EntityId.
    let mut world = World::new(3);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    let far_old = place(&mut world, "market", p0, Tile { x: 20, y: 4 });
    let far_near = place(&mut world, "market", p0, Tile { x: 12, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    step(&mut world, &[gather(p0, wagon, home)]);
    let chosen = unit(&world, wagon).trade_far;
    assert_eq!(chosen, Some(far_near));
    assert_ne!(chosen, Some(far_old));
}

#[test]
fn enemy_or_neutral_market_is_ignored_until_allied() {
    let mut world = World::new(4);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    let foreign = place(&mut world, "market", p1, Tile { x: 20, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    let start = gold(&world, 0);
    step(&mut world, &[gather(p0, wagon, home)]);
    for _ in 0..150 {
        step_empty(&mut world);
    }
    assert_eq!(gold(&world, 0), start);
    let u = unit(&world, wagon);
    assert_eq!(u.trade_far, None);
    assert_eq!(u.order, Order::Gather { target: home });
    assert_eq!(u.trade_home, Some(home));
    assert_eq!(u.dest, pos(&world, home));
    assert!(!u.moving);

    // Becoming allied enables the route.
    step(
        &mut world,
        &[(
            p0,
            Command::SetDiplomacy {
                to: p1,
                relation: Relation::Ally,
            },
        )],
    );
    assert_eq!(unit(&world, wagon).trade_far, Some(foreign));
    let yield_amount = wait_for_yield(&mut world, 0, start, 3000);
    assert_eq!(yield_amount, 16 * 300);

    // An enemy relation keeps the foreign market excluded from the start.
    let mut world = World::new(5);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    let _foreign = place(&mut world, "market", p1, Tile { x: 20, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    let start = gold(&world, 0);
    step(
        &mut world,
        &[
            (
                p0,
                Command::SetDiplomacy {
                    to: p1,
                    relation: Relation::Enemy,
                },
            ),
            gather(p0, wagon, home),
        ],
    );
    for _ in 0..150 {
        step_empty(&mut world);
    }
    assert_eq!(gold(&world, 0), start);
    assert_eq!(unit(&world, wagon).trade_far, None);
}

#[test]
fn gather_rejects_enemy_market_wrong_unit_and_wrong_building() {
    let mut world = World::new(6);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let enemy_market = place(&mut world, "market", p1, Tile { x: 4, y: 4 });
    let _own_market = place(&mut world, "market", p0, Tile { x: 20, y: 4 });
    let own_harbor = place(&mut world, "harbor", p0, Tile { x: 30, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    let settler = spawn(&mut world, "settler", p0, Tile { x: 9, y: 5 });

    // Enemy market target is not accepted.
    step(&mut world, &[gather(p0, wagon, enemy_market)]);
    assert!(!matches!(unit(&world, wagon).order, Order::Gather { .. }));
    assert!(unit(&world, wagon).gather.is_none());
    assert_eq!(unit(&world, wagon).trade_home, None);

    // Non-trade unit cannot target a market.
    let own_market = world
        .entities
        .iter()
        .find(|e| e.building.is_some() && e.owner == p0 && e.id != own_harbor)
        .map(|e| e.id)
        .expect("own market");
    step(&mut world, &[gather(p0, settler, own_market)]);
    assert!(!matches!(unit(&world, settler).order, Order::Gather { .. }));
    assert_eq!(unit(&world, settler).trade_home, None);

    // Wagon cannot use a harbor as its home market.
    step(&mut world, &[gather(p0, wagon, own_harbor)]);
    assert!(!matches!(unit(&world, wagon).order, Order::Gather { .. }));
    assert_eq!(unit(&world, wagon).trade_home, None);

    let start = gold(&world, 0);
    for _ in 0..50 {
        step_empty(&mut world);
    }
    assert_eq!(gold(&world, 0), start);
}

#[test]
fn losing_home_building_stops_trading() {
    let mut world = World::new(7);
    let p0 = PlayerId(0);
    let home = place(&mut world, "market", p0, Tile { x: 4, y: 4 });
    let _far = place(&mut world, "market", p0, Tile { x: 20, y: 4 });
    let wagon = spawn(&mut world, "trade_wagon", p0, Tile { x: 8, y: 5 });
    step(&mut world, &[gather(p0, wagon, home)]);
    step_empty(&mut world);
    assert_eq!(unit(&world, wagon).trade_home, Some(home));

    world.entities.remove(home);
    step_empty(&mut world);
    let u = unit(&world, wagon);
    assert_eq!(u.order, Order::Idle);
    assert!(u.gather.is_none());
    assert_eq!(u.trade_home, None);
    assert_eq!(u.trade_far, None);
    assert_eq!(u.trade_leg, 0);
    assert!(!u.moving);
    assert_eq!(u.dest, pos(&world, wagon));
}

#[test]
fn barge_trades_between_own_and_allied_harbors_on_water() {
    let mut world = World::new(8);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            world.map.set_terrain(Tile { x, y }, Terrain::DeepWater);
        }
    }
    let home = place(&mut world, "harbor", p0, Tile { x: 4, y: 4 });
    let far = place(&mut world, "harbor", p1, Tile { x: 20, y: 4 });
    let barge = spawn(&mut world, "trade_barge", p0, Tile { x: 7, y: 5 });
    let start = gold(&world, 0);
    step(
        &mut world,
        &[
            (
                p0,
                Command::SetDiplomacy {
                    to: p1,
                    relation: Relation::Ally,
                },
            ),
            gather(p0, barge, home),
        ],
    );
    assert_eq!(unit(&world, barge).trade_far, Some(far));

    let first = wait_for_yield(&mut world, 0, start, 4000);
    assert_eq!(first, 16 * 300);
    let after_first = gold(&world, 0);
    assert_eq!(unit(&world, barge).trade_leg, 1);

    let second = wait_for_yield(&mut world, 0, after_first, 8000);
    assert_eq!(second, 16 * 300);
    assert_eq!(gold(&world, 0), start + 2 * 16 * 300);
    let u = unit(&world, barge);
    assert_eq!(u.order, Order::Gather { target: home });
    assert_eq!(u.trade_home, Some(home));
    assert_eq!(u.trade_far, Some(far));
}
