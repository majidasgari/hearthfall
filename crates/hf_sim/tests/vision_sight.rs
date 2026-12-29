//! Integration tests for the extra vision contracts (phase 11, task 10.1).
//!
//! Everything here goes through `World::step`: every active player's grid is
//! rebuilt on ticks divisible by four, old `2` cells decay to `1`, and each
//! owned entity reveals a Chebyshev square determined by its kind and sight.

use hf_core::{PlayerId, Pos, Tile};
use hf_data::{Def, load_default};
use hf_sim::{BuildingState, EntityId, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

/// Advances one tick and returns the tick index the step started from.
fn step(world: &mut World) -> u32 {
    let tick = world.tick;
    world.step(&[], &mut Vec::new());
    tick
}

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, at: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(at))
        .expect("unit spawns")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, at: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, at)
        .expect("building spawns")
}

fn building_sight(world: &World, key: &str) -> i32 {
    let def = world.data.building_key(key).expect("building definition");
    i32::from(world.data.building(def).expect("building def").sight)
}

/// Asserts the visible set is exactly the union of the given Chebyshev squares.
fn assert_visible_set(world: &World, p: PlayerId, sources: &[(Tile, i32)], expected_count: usize) {
    let mut visible = 0usize;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            let t = tile(x, y);
            let expected = sources.iter().any(|&(center, radius)| {
                let dx = (i32::from(x) - i32::from(center.x)).abs();
                let dy = (i32::from(y) - i32::from(center.y)).abs();
                dx.max(dy) <= radius
            });
            assert_eq!(world.is_visible(p, t), expected, "{p:?} at ({x}, {y})");
            visible += usize::from(expected);
        }
    }
    assert_eq!(visible, expected_count, "{p:?} visible tile count");
}

/// Asserts an active player has a grid but neither visible nor explored tiles.
fn assert_blank_vision(world: &World, p: PlayerId) {
    let len = usize::from(world.map.width()) * usize::from(world.map.height());
    assert_eq!(world.players[p.index()].vision.len(), len, "{p:?} grid");
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            let t = tile(x, y);
            assert!(!world.is_visible(p, t), "{p:?} sees ({x}, {y})");
            assert!(!world.is_explored(p, t), "{p:?} explored ({x}, {y})");
        }
    }
}

#[test]
fn finished_hall_alone_reveals_exactly_its_square() {
    let mut world = World::new(11);
    let sight = building_sight(&world, "hall");
    assert_eq!(sight, 8);
    let id = spawn_building(&mut world, "hall", P0, tile(20, 20));
    // The 4x4 hall's entity position is its footprint centre, so its entity
    // tile is (22,22), not the placement origin (20,20).
    assert_eq!(
        world.entities.get(id).expect("hall is live").pos.tile(),
        tile(22, 22)
    );

    assert_eq!(step(&mut world), 0);
    // Sight 8 around (22,22): x and y in 14..=30, 17x17 = 289 tiles.
    assert_visible_set(&world, P0, &[(tile(22, 22), sight)], 289);
    assert_blank_vision(&world, P1);
}

#[test]
fn vision_is_the_union_of_all_owned_sources() {
    let mut world = World::new(22);
    let hall_sight = building_sight(&world, "hall");
    // Hall at origin (10,10) has entity tile (12,12): x,y in 4..=20.
    spawn_building(&mut world, "hall", P0, tile(10, 10));
    // Settler at (50,50): x,y in 45..=55.
    spawn_unit(&mut world, "settler", P0, tile(50, 50));

    assert_eq!(step(&mut world), 0);
    assert_visible_set(
        &world,
        P0,
        &[(tile(12, 12), hall_sight), (tile(50, 50), 5)],
        17 * 17 + 11 * 11,
    );
    assert_blank_vision(&world, P1);
}

#[test]
fn player_owned_field_reveals_nothing() {
    let mut world = World::new(33);
    let field_sight = building_sight(&world, "field");
    assert_eq!(field_sight, 3, "fields carry a sight value in data");
    let id = spawn_building(&mut world, "field", P0, tile(30, 30));
    let entity = world.entities.get(id).expect("field is live");
    assert_eq!(entity.owner, P0);
    assert!(
        entity
            .building
            .as_ref()
            .is_some_and(BuildingState::is_complete)
    );
    assert!(entity.resource.is_some(), "a field is also a resource node");

    assert_eq!(step(&mut world), 0);
    assert_blank_vision(&world, P0);
    assert_blank_vision(&world, P1);

    // A second vision pass (tick 4) still reveals nothing.
    for expected in 1..=4 {
        assert_eq!(step(&mut world), expected);
    }
    assert_eq!(world.tick, 5);
    assert_blank_vision(&world, P0);
}

#[test]
fn nature_owned_nodes_reveal_nothing_for_any_player() {
    let mut world = World::new(44);
    for (key, at) in [("tree", tile(20, 20)), ("goat", tile(25, 25))] {
        let def = world.data.node_key(key).expect("node definition");
        let id = world.spawn_resource(def, at).expect("node spawns");
        assert_eq!(
            world.entities.get(id).expect("node is live").owner,
            PlayerId::NATURE
        );
    }

    assert_eq!(step(&mut world), 0);
    for index in 0..world.players.len() {
        let p = world.players[index].id;
        assert_blank_vision(&world, p);
    }
}

#[test]
fn unfinished_building_still_reveals_its_def_sight() {
    let mut world = World::new(55);
    let hall_sight = building_sight(&world, "hall");
    let id = spawn_building(&mut world, "hall", P0, tile(20, 20));
    let hall = world.data.building_key("hall").expect("hall definition");
    let build_ticks = world
        .data
        .building(hall)
        .expect("hall definition")
        .build_ticks;
    assert!(build_ticks > 0);
    // `spawn_building` always makes a finished building; turn it into a site
    // without builders so it stays under construction through the vision pass.
    world
        .entities
        .get_mut(id)
        .expect("hall is live")
        .building
        .as_mut()
        .expect("building state")
        .build_ticks_left = build_ticks;

    assert_eq!(step(&mut world), 0);
    let state = world
        .entities
        .get(id)
        .expect("site is live")
        .building
        .as_ref()
        .expect("site state");
    assert_eq!(
        state.build_ticks_left, build_ticks,
        "no builders, so the site is still incomplete"
    );
    assert_visible_set(&world, P0, &[(tile(22, 22), hall_sight)], 289);
    assert_blank_vision(&world, P1);
}

#[test]
fn inactive_player_is_skipped_until_reactivated() {
    let mut world = World::new(66);
    spawn_unit(&mut world, "settler", P1, tile(40, 40));
    world.players[P1.index()].active = false;

    assert_eq!(step(&mut world), 0);
    assert!(
        world.players[P1.index()].vision.is_empty(),
        "inactive p1 was skipped"
    );
    assert_eq!(world.players[P0.index()].vision.len(), 64 * 64);

    world.players[P1.index()].active = true;
    for expected in 1..=3 {
        assert_eq!(step(&mut world), expected);
        assert!(
            world.players[P1.index()].vision.is_empty(),
            "no vision pass before tick 4"
        );
    }
    assert_eq!(step(&mut world), 4);
    assert_visible_set(&world, P1, &[(tile(40, 40), 5)], 11 * 11);
    assert_blank_vision(&world, P0);
}

#[test]
fn chebyshev_squares_clamp_at_map_borders() {
    let mut world = World::new(77);
    assert_eq!((world.map.width(), world.map.height()), (64, 64));
    spawn_unit(&mut world, "settler", P0, tile(1, 1));
    spawn_unit(&mut world, "settler", P1, tile(63, 63));

    assert_eq!(step(&mut world), 0);
    // (1,1) with sight 5: x,y in 0..=6 -> 7x7 = 49.
    assert_visible_set(&world, P0, &[(tile(1, 1), 5)], 49);
    // (63,63) with sight 5: x,y in 58..=63 -> 6x6 = 36.
    assert_visible_set(&world, P1, &[(tile(63, 63), 5)], 36);
}

#[test]
fn sight_zero_unit_reveals_nothing() {
    // No shipped unit has sight 0. Use a private GameData copy so the shared
    // definitions are never mutated.
    let mut data = load_default().expect("embedded definitions");
    let settler = data.unit_key("settler").expect("settler definition");
    match &mut data.defs[usize::from(settler.0)] {
        Def::Unit(def) => {
            assert!(def.sight > 0);
            def.sight = 0;
        }
        other => panic!("settler must be a unit definition, got {other:?}"),
    }
    let mut world = World::new_with(88, data);
    spawn_unit(&mut world, "settler", P0, tile(10, 10));

    assert_eq!(step(&mut world), 0);
    assert_blank_vision(&world, P0);
    assert_blank_vision(&world, P1);
}
