//! Headless checks for the `--demo pathing` setup and scripted order.

use hf_client::app::{App, Demo};
use hf_client::demo_map::choke_map;
use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Order, Route, Terrain};

const TARGET: Pos = Pos::new(50_500, 20_500);

#[test]
fn pathing_demo_spawns_100_settlers_on_the_choke_map() {
    let app = App::new(Demo::Pathing);
    let session = app.session.as_ref().expect("pathing demo owns a session");
    let world = session.world();
    assert_eq!((app.map.width(), app.map.height()), (60, 40));
    assert_eq!(world.map, choke_map());
    assert_eq!(
        world.map.terrain(Tile { x: 30, y: 0 }),
        Some(Terrain::Cliff)
    );
    assert_eq!(
        world.map.terrain(Tile { x: 30, y: 20 }),
        Some(Terrain::Grass)
    );
    let units: Vec<_> = world
        .entities
        .iter()
        .filter(|entity| entity.unit.is_some())
        .collect();
    assert_eq!(units.len(), 100);
    for entity in units {
        assert_eq!(entity.owner, PlayerId(0));
        let tile = entity.pos.tile();
        assert!((6..=15).contains(&tile.x), "tile x {}", tile.x);
        assert!((8..=17).contains(&tile.y), "tile y {}", tile.y);
    }
    assert!(app.selection.is_empty());
    assert_eq!(app.units_across(), 0);
    assert_eq!(session.turn(), 0);
}

#[test]
fn pathing_demo_selects_all_and_orders_the_move_on_turn_zero() {
    let mut app = App::new(Demo::Pathing);
    let mut events = Vec::new();
    for _ in 0..8 {
        app.sim_tick(&mut events);
    }
    assert_eq!(app.selection.len(), 100);
    {
        let session = app.session.as_ref().expect("session");
        assert_eq!(session.world().tick, 8);
        // The pathing demo submits one Move per settler so all 100 share a
        // destination under M19 formation spreading.
        assert_eq!(session.pending_bundle_len(2), 100);
        assert_eq!(session.world().flows.len(), 0);
    }
    assert_eq!(
        app.summary().as_deref(),
        Some("demo pathing: units 100 across 0 ticks 8")
    );

    // Tick 9 is the first tick of turn 2: the Move runs, the 100 shared-goal
    // units get one cached flow field and each unit has moved already.
    app.sim_tick(&mut events);
    let session = app.session.as_ref().expect("session");
    let world = session.world();
    assert_eq!(world.tick, 9);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(world.flows.len(), 1);
    let goal = TARGET.tile();
    for entity in world.entities.iter() {
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        assert_eq!(unit.order, Order::Move { to: TARGET });
        assert!(unit.moving);
        assert_eq!(unit.route, Route::Flow(goal));
        assert_ne!(entity.pos, Pos::tile_center(entity.pos.tile()));
    }
    assert_eq!(
        app.summary().as_deref(),
        Some("demo pathing: units 100 across 0 ticks 9")
    );
}
