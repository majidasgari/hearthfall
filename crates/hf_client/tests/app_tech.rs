//! Headless checks for the `--demo tech` setup, script and summary.

use hf_client::app::{App, Demo};
use hf_core::PlayerId;

fn building_count(app: &App, key: &str) -> usize {
    let session = app.session.as_ref().expect("session");
    session
        .world()
        .entities
        .iter()
        .filter(|entity| {
            session
                .world()
                .data
                .building(entity.def)
                .is_some_and(|def| def.key == key)
        })
        .count()
}

#[test]
fn tech_demo_spawns_buildings_settlers_and_resources() {
    let app = App::new(Demo::Tech);
    let session = app.session.as_ref().expect("tech demo owns a session");
    let world = session.world();
    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!((app.map.width(), app.map.height()), (48, 48));
    for key in ["hall", "granary", "sawpit", "barracks"] {
        assert_eq!(building_count(&app, key), 1, "one {key}");
    }
    let complete = world
        .entities
        .iter()
        .filter(|entity| {
            entity
                .building
                .as_ref()
                .is_some_and(|building| building.is_complete())
        })
        .count();
    assert_eq!(complete, 4);
    let units = world
        .entities
        .iter()
        .filter(|entity| entity.unit.is_some() && entity.resource.is_none())
        .count();
    assert_eq!(units, 6);
    assert_eq!(world.player(PlayerId(0)).unwrap().resources, [3_000_000; 4]);
    assert_eq!(world.player(PlayerId(0)).unwrap().era, 1);
    assert!(app.selected_building.is_some(), "the hall is preselected");
}

#[test]
fn tech_script_researches_era_two_at_turn_zero() {
    let mut app = App::new(Demo::Tech);
    let mut events = Vec::new();
    app.sim_tick(&mut events);
    assert_eq!(
        app.session.as_ref().expect("session").pending_bundle_len(2),
        1
    );
    while app.session.as_ref().expect("session").turn() < 3 {
        app.sim_tick(&mut events);
    }
    let world = app.session.as_ref().expect("session").world();
    let hall = app.selected_building.expect("hall selected");
    let state = world
        .entities
        .get(hall)
        .and_then(|entity| entity.building.as_ref())
        .expect("hall building");
    let tech = world.data.tech_key("era_2").expect("era_2");
    assert_eq!(state.research.map(|(def, _)| def), Some(tech));
    assert_eq!(world.player(PlayerId(0)).unwrap().resources[0], 2_550_000);
}

#[test]
fn tech_demo_summary_after_seven_hundred_ticks() {
    let mut app = App::new(Demo::Tech);
    let mut events = Vec::new();
    for _ in 0..700 {
        app.sim_tick(&mut events);
    }
    assert_eq!(
        app.summary().expect("summary"),
        "demo tech: era 1 techs 0 food 2550 research era_2"
    );
}

#[test]
fn tech_demo_era_two_finishes_and_events_fire() {
    let mut app = App::new(Demo::Tech);
    let mut events = Vec::new();
    let mut done = false;
    for _ in 0..2_600 {
        app.sim_tick(&mut events);
        if events.iter().any(|event| {
            matches!(
                event,
                hf_sim::SimEvent::ResearchDone { player, def }
                    if *player == PlayerId(0)
                        && *def == app
                            .session
                            .as_ref()
                            .expect("session")
                            .world()
                            .data
                            .tech_key("era_2")
                            .expect("era_2")
            )
        }) {
            done = true;
        }
    }
    assert!(done, "ResearchDone fires for era_2");
    let world = app.session.as_ref().expect("session").world();
    assert_eq!(world.player(PlayerId(0)).unwrap().era, 2);
    assert_eq!(
        app.summary().expect("summary"),
        "demo tech: era 2 techs 0 food 2550 research none"
    );
}
