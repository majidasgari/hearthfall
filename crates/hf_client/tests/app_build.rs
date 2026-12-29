//! Headless checks for the `--demo build` setup, script and summary.

use hf_client::app::{App, Demo};
use hf_core::PlayerId;
use hf_sim::World;

fn count_units(world: &World) -> usize {
    world
        .entities
        .iter()
        .filter(|entity| entity.unit.is_some() && entity.resource.is_none())
        .count()
}

#[test]
fn build_demo_spawns_the_hall_and_six_settlers_over_the_hall_pop_cap() {
    let app = App::new(Demo::Build);
    let session = app.session.as_ref().expect("build demo owns a session");
    let world = session.world();
    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!((app.map.width(), app.map.height()), (48, 48));

    let hall = world
        .entities
        .iter()
        .find(|entity| {
            world
                .data
                .building(entity.def)
                .is_some_and(|def| def.key == "hall")
        })
        .expect("the build demo has a hall");
    assert_eq!(hall.building.as_ref().map(|b| b.is_complete()), Some(true));
    // 4x4 hall at (12,12): its centre is tile (14,14).
    assert_eq!(hall.pos, hf_core::Pos::new(14_000, 14_000));
    assert_eq!(count_units(world), 6);
    assert_eq!(world.pop_used(PlayerId(0)), 6);
    assert_eq!(world.pop_cap(PlayerId(0)), 5);
    assert_eq!(world.tick, 0);
}

#[test]
fn build_script_submits_its_commands_and_ends_with_the_expected_summary() {
    let mut app = App::new(Demo::Build);
    let mut events = Vec::new();

    // Turn 0: Build barracks (executes two turns later).
    app.sim_tick(&mut events);
    assert_eq!(
        app.session.as_ref().expect("session").pending_bundle_len(2),
        1,
        "barracks Build is queued for turn 2"
    );

    // Turn 60: Train two settlers at the hall.
    while app.session.as_ref().expect("session").turn() < 60 {
        app.sim_tick(&mut events);
    }
    app.sim_tick(&mut events);
    assert_eq!(
        app.session
            .as_ref()
            .expect("session")
            .pending_bundle_len(62),
        1,
        "Train is queued for turn 62"
    );

    // Turn 200: Build a cottage.
    while app.session.as_ref().expect("session").turn() < 200 {
        app.sim_tick(&mut events);
    }
    app.sim_tick(&mut events);
    assert_eq!(
        app.session
            .as_ref()
            .expect("session")
            .pending_bundle_len(202),
        1,
        "cottage Build is queued for turn 202"
    );

    // Fill the 900-tick run and check the exact summary line.
    while app.session.as_ref().expect("session").world().tick < 900 {
        app.sim_tick(&mut events);
    }
    let world = app.session.as_ref().expect("session").world();
    let building_count = world
        .entities
        .iter()
        .filter(|entity| entity.building.is_some())
        .count();
    assert_eq!(building_count, 3, "hall, barracks and cottage site");
    assert!(
        world
            .entities
            .iter()
            .any(|entity| entity.building.is_some()
                && entity.pos == hf_core::Pos::new(17_500, 15_500)),
        "the barracks site is at tile (16,14)"
    );
    assert!(
        world
            .entities
            .iter()
            .any(|entity| entity.building.is_some()
                && entity.pos == hf_core::Pos::new(13_000, 19_000)),
        "the cottage site is at tile (12,18)"
    );
    // The scripted Train at turn 60 is rejected by the population cap: the hall
    // gives 5 pop and the demo starts with 6 settlers.
    assert_eq!(count_units(world), 6);
    assert_eq!(
        app.summary().as_deref(),
        Some("demo build: buildings 3 complete 2 units 6 pop 6/5 queue 0")
    );
}
