//! Headless checks for the `--demo fog` setup, script and summary.

use hf_client::app::{App, Demo};
use hf_client::render::fog::entity_visible;
use hf_core::{PlayerId, Tile};
use hf_sim::Terrain;

const TOWER: Tile = Tile { x: 24, y: 24 };

fn fog_app() -> App {
    App::new(Demo::Fog)
}

fn count_units(app: &App, owner: PlayerId, key: &str) -> usize {
    let world = app.session.as_ref().expect("session").world();
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == key)
        })
        .count()
}

fn count_buildings(app: &App, owner: PlayerId, key: &str) -> usize {
    let world = app.session.as_ref().expect("session").world();
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner
                && world
                    .data
                    .building(entity.def)
                    .is_some_and(|def| def.key == key)
        })
        .count()
}

fn tile_counts(app: &App, me: PlayerId) -> (usize, usize) {
    let world = app.session.as_ref().expect("session").world();
    let mut visible = 0;
    let mut explored = 0;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            let tile = Tile { x, y };
            if world.is_visible(me, tile) {
                visible += 1;
            }
            if world.is_explored(me, tile) {
                explored += 1;
            }
        }
    }
    (visible, explored)
}

#[test]
fn fog_demo_spawns_the_scripted_forces() {
    let app = fog_app();
    let session = app.session.as_ref().expect("fog demo owns a session");
    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!((app.map.width(), app.map.height()), (48, 48));
    assert_eq!(app.map.terrain(Tile { x: 0, y: 0 }), Some(Terrain::Grass));
    assert_eq!(app.map.terrain(Tile { x: 47, y: 47 }), Some(Terrain::Grass));

    assert_eq!(count_buildings(&app, PlayerId(0), "hall"), 1);
    assert_eq!(count_buildings(&app, PlayerId(1), "hall"), 1);
    assert_eq!(count_buildings(&app, PlayerId(1), "watchtower"), 1);
    assert_eq!(count_units(&app, PlayerId(0), "settler"), 3);
    assert_eq!(count_units(&app, PlayerId(0), "outrider"), 2);
    assert_eq!(count_units(&app, PlayerId(1), "levy"), 2);
    assert_eq!(count_units(&app, PlayerId(0), "levy"), 0);

    let world = session.world();
    let home = world
        .building_at(Tile { x: 8, y: 8 })
        .expect("player 0 hall covers (8,8)");
    assert_eq!(
        world.entities.get(home).expect("hall exists").owner,
        PlayerId(0)
    );
    let enemy = world
        .building_at(Tile { x: 34, y: 34 })
        .expect("player 1 hall covers (34,34)");
    assert_eq!(
        world.entities.get(enemy).expect("hall exists").owner,
        PlayerId(1)
    );
    let tower = world
        .building_at(TOWER)
        .expect("watchtower stands at (24,24)");
    assert_eq!(
        world.entities.get(tower).expect("tower exists").owner,
        PlayerId(1)
    );

    assert!(app.last_seen.is_empty(), "nothing is seen before a tick");
    assert_eq!(
        app.summary().expect("fog summary"),
        "demo fog: visible 0 explored 0 total 2304"
    );
}

#[test]
fn fog_demo_outriders_reveal_the_watchtower_and_its_last_seen_memory() {
    let mut app = fog_app();
    let mut events = Vec::new();
    let me = app.session.as_ref().expect("session").local_player();
    let tower = app
        .session
        .as_ref()
        .expect("session")
        .world()
        .building_at(TOWER)
        .expect("watchtower");

    // The very first vision pass (tick 0) must not see the tower yet.
    app.sim_tick(&mut events);
    {
        let world = app.session.as_ref().expect("session").world();
        assert!(!world.is_visible(me, TOWER), "tower starts hidden");
        assert!(!entity_visible(world, me, tower), "tower is not drawn yet");
    }
    assert!(app.last_seen.get(tower).is_none());

    for _ in 1..600 {
        app.sim_tick(&mut events);
    }
    let world = app.session.as_ref().expect("session").world();
    assert_eq!(world.tick, 600);
    assert!(world.is_visible(me, TOWER), "outriders reveal the tower");
    assert!(world.is_explored(me, TOWER));
    assert!(entity_visible(world, me, tower), "the tower is now drawn");
    assert_eq!(
        app.summary().expect("fog summary"),
        "demo fog: visible 566 explored 746 total 2304"
    );
    let (visible, explored) = tile_counts(&app, me);
    assert_eq!((visible, explored), (566, 746));

    let tower_pos = world.entities.get(tower).expect("tower lives").pos;
    assert_eq!(
        app.last_seen.get(tower),
        Some((
            world.entities.get(tower).expect("tower lives").def,
            tower_pos
        )),
        "the tower is remembered as last seen"
    );
    // The enemy hall is still outside player 0's sight and must not be
    // remembered or drawn just because its owner is an enemy.
    let enemy_hall = world
        .building_at(Tile { x: 34, y: 34 })
        .expect("player 1 hall");
    assert!(app.last_seen.get(enemy_hall).is_none());
    assert!(!entity_visible(world, me, enemy_hall));
}
