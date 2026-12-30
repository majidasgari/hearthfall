//! Headless checks for the `--demo match` glue: spawning, scripted selection,
//! scripted move timing and the final summary line.

use hf_client::app::{App, Demo};

#[test]
fn match_demo_spawns_the_scripted_army_on_the_terrain_map() {
    let app = App::new(Demo::Match);
    let session = app.session.as_ref().expect("match demo owns a session");
    assert_eq!(session.world().entities.len(), 15);
    assert_eq!(session.world().data.unit_count(), 55);
    assert_eq!(session.local_player(), hf_core::PlayerId(0));
    assert_eq!((app.map.width(), app.map.height()), (64, 64));
    assert!(app.selection.is_empty());
    assert_eq!(app.session.as_ref().map(|s| s.turn()), Some(0));
}

#[test]
fn scripted_match_selects_six_settlers_and_orders_two_moves() {
    let mut app = App::new(Demo::Match);
    let mut events = Vec::new();

    // First tick of turn 0 (tick 1) selects the six settlers and queues the
    // first Move for turn 2. Nothing has moved yet.
    app.sim_tick(&mut events);
    assert_eq!(app.selection.len(), 6);
    {
        let session = app.session.as_ref().expect("session");
        assert_eq!(session.world().tick, 1);
        assert_eq!(session.pending_bundle_len(2), 1);
    }
    assert_eq!(
        app.match_summary().as_deref(),
        Some("demo match: units 15 selected 6 ticks 1 moved 0")
    );

    // Through the end of turn 1 (tick 8) the move has still not run.
    for _ in 0..7 {
        app.sim_tick(&mut events);
    }
    assert_eq!(
        app.match_summary().as_deref(),
        Some("demo match: units 15 selected 6 ticks 8 moved 0")
    );

    // First tick of turn 2 (tick 9) executes the first Move.
    app.sim_tick(&mut events);
    assert_eq!(
        app.match_summary().as_deref(),
        Some("demo match: units 15 selected 6 ticks 9 moved 6")
    );

    // Ticks 10..=12 finish turn 2; the first tick of turn 3 is tick 13 and
    // queues the second Move for turn 5.
    for _ in 0..3 {
        app.sim_tick(&mut events);
    }
    assert_eq!(app.session.as_ref().expect("session").turn(), 3);
    assert_eq!(
        app.session.as_ref().expect("session").pending_bundle_len(5),
        0
    );
    app.sim_tick(&mut events);
    let session = app.session.as_ref().expect("session");
    assert_eq!(session.world().tick, 13);
    assert_eq!(session.tick_in_turn(), 1);
    assert_eq!(session.pending_bundle_len(5), 1);

    // Up to the acceptance screenshot frame count (150 ticks): still 6 selected,
    // all 6 settlers displaced, all 15 units alive.
    for _ in 13..150 {
        app.sim_tick(&mut events);
    }
    assert_eq!(
        app.match_summary().as_deref(),
        Some("demo match: units 15 selected 6 ticks 150 moved 6")
    );
}

#[test]
fn demos_without_a_session_ignore_simulation_ticks() {
    let mut app = App::new(Demo::Terrain);
    let mut events = Vec::new();
    app.sim_tick(&mut events);
    app.sim_tick(&mut events);
    assert!(app.session.is_none());
    assert!(app.match_summary().is_none());
    assert_eq!(app.clock.tick, 0);
}
