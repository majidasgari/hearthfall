//! Headless checks for the `--demo economy` setup, script and summary.

use hf_client::app::{App, Demo};
use hf_client::ui::hud::gatherer_counts;
use hf_core::PlayerId;
use hf_sim::{Order, Terrain, Tile};

fn economy_app() -> App {
    App::new(Demo::Economy)
}

#[test]
fn economy_demo_spawns_the_scripted_world() {
    let app = economy_app();
    let session = app.session.as_ref().expect("economy demo owns a session");
    let world = session.world();
    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!((app.map.width(), app.map.height()), (48, 48));
    assert_eq!(app.map.terrain(Tile { x: 24, y: 24 }), Some(Terrain::Grass));
    assert_eq!(app.map.terrain(Tile { x: 12, y: 12 }), Some(Terrain::Dirt));

    let buildings: Vec<_> = world
        .entities
        .iter()
        .filter_map(|entity| {
            let def = world.data.building(entity.def)?;
            entity.building.as_ref().map(|_| def.key.clone())
        })
        .collect();
    for key in ["hall", "granary", "sawpit"] {
        assert_eq!(
            buildings.iter().filter(|name| *name == key).count(),
            1,
            "missing {key}"
        );
    }
    assert_eq!(buildings.iter().filter(|name| *name == "field").count(), 2);
    assert_eq!(buildings.len(), 5);

    let fields: Vec<_> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.building.is_some()
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| def.key == "field")
        })
        .collect();
    for field in &fields {
        let resource = field.resource.as_ref().expect("field carries food");
        assert_eq!((resource.remaining, resource.max), (200_000, 200_000));
        assert_eq!(resource.owner, Some(PlayerId(0)));
    }

    let count_nodes = |key: &str| {
        world
            .entities
            .iter()
            .filter(|entity| {
                entity
                    .resource
                    .as_ref()
                    .and_then(|resource| world.data.node(resource.node))
                    .is_some_and(|node| node.key == key)
            })
            .count()
    };
    assert_eq!(count_nodes("berry_bush"), 3);
    assert_eq!(count_nodes("tree"), 2);
    assert_eq!(count_nodes("gold"), 1);
    assert_eq!(count_nodes("stone"), 1);

    let settlers = world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == PlayerId(0)
                && entity.unit.is_some()
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == "settler")
        })
        .count();
    assert_eq!(settlers, 12);
    assert_eq!(
        world.player(PlayerId(0)).expect("player 0").resources,
        [200_000, 200_000, 100_000, 200_000]
    );
    assert_eq!(world.tick, 0);
}

#[test]
fn economy_script_queues_five_gather_groups_and_sets_one_field_worker() {
    let mut app = economy_app();
    let mut events = Vec::new();
    app.sim_tick(&mut events);
    assert_eq!(
        app.session.as_ref().expect("session").pending_bundle_len(2),
        5,
        "five Gather commands are queued for turn 2"
    );

    // The bundle executes on the first tick of turn 2 (world tick 9).
    for _ in 0..8 {
        app.sim_tick(&mut events);
    }
    let session = app.session.as_ref().expect("session");
    let world = session.world();
    assert_eq!(world.tick, 9);
    assert_eq!(gatherer_counts(world, PlayerId(0)), [5, 2, 2, 1]);

    let idle = world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == PlayerId(0)
                && world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.order == Order::Idle)
        })
        .count();
    assert_eq!(
        idle, 2,
        "only one of the three field workers gets the order"
    );

    let summary = app.summary().expect("economy summary line");
    assert!(summary.starts_with("demo economy: food "), "{summary}");
    assert!(summary.ends_with("gatherers 5/2/2/1"), "{summary}");
}
