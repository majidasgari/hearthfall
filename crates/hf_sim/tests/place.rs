//! Placement, footprint, spawn-point and population contract tests (phase 08).

use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Terrain, World};

fn spawn_settler(world: &mut World, owner: PlayerId, tile: Tile) -> hf_core::EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("settler spawns")
}

#[test]
fn can_place_accepts_open_grass_and_rejects_bad_defs() {
    let mut world = World::new(1);
    world.map = hf_sim::Map::new(20, 20, Terrain::Grass);
    let barracks = world.data.building_key("barracks").expect("barracks");
    assert!(world.can_place(barracks, Tile { x: 5, y: 5 }));
    assert!(world.can_place(barracks, Tile { x: 17, y: 17 }));

    let settler = world.data.unit_key("settler").expect("settler");
    assert!(!world.can_place(settler, Tile { x: 5, y: 5 }));
    assert!(!world.can_place(hf_core::DefId(9999), Tile { x: 5, y: 5 }));
}

#[test]
fn can_place_rejects_out_of_bounds_footprints() {
    let mut world = World::new(2);
    world.map = hf_sim::Map::new(20, 20, Terrain::Grass);
    let barracks = world.data.building_key("barracks").expect("barracks");
    // 3x3 footprint: x/y 17 is the last valid top-left, 18 spills over the edge.
    assert!(!world.can_place(barracks, Tile { x: 18, y: 5 }));
    assert!(!world.can_place(barracks, Tile { x: 5, y: 18 }));
    assert!(!world.can_place(barracks, Tile { x: 19, y: 19 }));
    assert!(world.can_place(barracks, Tile { x: 17, y: 17 }));
}

#[test]
fn can_place_rejects_water_under_any_footprint_tile() {
    let mut world = World::new(3);
    world.map = hf_sim::Map::new(20, 20, Terrain::Grass);
    let barracks = world.data.building_key("barracks").expect("barracks");
    assert!(world.can_place(barracks, Tile { x: 5, y: 5 }));
    world
        .map
        .set_terrain(Tile { x: 7, y: 7 }, Terrain::DeepWater);
    assert!(!world.can_place(barracks, Tile { x: 5, y: 5 }));
    world.map.set_terrain(Tile { x: 7, y: 7 }, Terrain::Grass);
    world
        .map
        .set_terrain(Tile { x: 7, y: 7 }, Terrain::Shallows);
    assert!(!world.can_place(barracks, Tile { x: 5, y: 5 }));
}

#[test]
fn can_place_rejects_overlapping_buildings_including_fields() {
    let mut world = World::new(4);
    world.map = hf_sim::Map::new(30, 30, Terrain::Grass);
    let hall = world.data.building_key("hall").expect("hall");
    let barracks = world.data.building_key("barracks").expect("barracks");
    let field = world.data.building_key("field").expect("field");
    let cottage = world.data.building_key("cottage").expect("cottage");

    world
        .spawn_building(hall, PlayerId(0), Tile { x: 10, y: 10 })
        .expect("hall spawns");
    assert!(!world.can_place(barracks, Tile { x: 13, y: 12 }));
    assert!(!world.can_place(barracks, Tile { x: 8, y: 8 }));
    assert!(world.can_place(barracks, Tile { x: 15, y: 10 }));

    // Fields are walkable and do not block the pass grid, but still forbid overlap.
    let field_id = world
        .spawn_building(field, PlayerId(1), Tile { x: 22, y: 20 })
        .expect("field spawns");
    assert!(!world.can_place(cottage, Tile { x: 23, y: 21 }));
    assert!(world.can_place(cottage, Tile { x: 20, y: 20 }));
    assert_eq!(world.building_at(Tile { x: 24, y: 22 }), Some(field_id));
}

#[test]
fn can_place_rejects_blocking_resource_tiles() {
    let mut world = World::new(5);
    world.map = hf_sim::Map::new(20, 20, Terrain::Grass);
    let tree = world.data.node_key("tree").expect("tree");
    let barracks = world.data.building_key("barracks").expect("barracks");
    world
        .spawn_resource(tree, Tile { x: 6, y: 6 })
        .expect("tree spawns");
    assert!(!world.can_place(barracks, Tile { x: 5, y: 5 }));
    assert!(world.can_place(barracks, Tile { x: 8, y: 8 }));
}

#[test]
fn building_at_returns_the_footprint_owner_or_none() {
    let mut world = World::new(6);
    world.map = hf_sim::Map::new(30, 30, Terrain::Grass);
    let hall = world.data.building_key("hall").expect("hall");
    let id = world
        .spawn_building(hall, PlayerId(0), Tile { x: 4, y: 6 })
        .expect("hall spawns");
    for y in 6..10 {
        for x in 4..8 {
            assert_eq!(world.building_at(Tile { x, y }), Some(id), "tile {x},{y}");
        }
    }
    assert_eq!(world.building_at(Tile { x: 3, y: 6 }), None);
    assert_eq!(world.building_at(Tile { x: 8, y: 9 }), None);
    assert_eq!(world.building_at(Tile { x: 4, y: 10 }), None);
}

#[test]
fn spawn_point_is_the_tile_below_the_footprint_centred_and_clamped() {
    let mut world = World::new(7);
    world.map = hf_sim::Map::new(48, 48, Terrain::Grass);
    let hall = world.data.building_key("hall").expect("hall");
    let barracks = world.data.building_key("barracks").expect("barracks");

    let hall_id = world
        .spawn_building(hall, PlayerId(0), Tile { x: 10, y: 10 })
        .expect("hall spawns");
    // 4x4: x + w/2 = 12, y + h = 14.
    assert_eq!(
        world.spawn_point_for(hall_id),
        Some(Pos::tile_center(Tile { x: 12, y: 14 }))
    );

    let barracks_id = world
        .spawn_building(barracks, PlayerId(0), Tile { x: 16, y: 14 })
        .expect("barracks spawns");
    // 3x3: x + w/2 = 17, y + h = 17.
    assert_eq!(
        world.spawn_point_for(barracks_id),
        Some(Pos::tile_center(Tile { x: 17, y: 17 }))
    );

    // The tile below the footprint is clamped into the map.
    let edge = world
        .spawn_building(hall, PlayerId(0), Tile { x: 44, y: 44 })
        .expect("edge hall spawns");
    assert_eq!(
        world.spawn_point_for(edge),
        Some(Pos::tile_center(Tile { x: 46, y: 47 }))
    );

    let settler = spawn_settler(&mut world, PlayerId(0), Tile { x: 1, y: 1 });
    assert_eq!(world.spawn_point_for(settler), None);
    assert_eq!(world.spawn_point_for(hf_core::EntityId::default()), None);
}

#[test]
fn pop_used_counts_own_units_not_animals_and_pop_cap_counts_complete_buildings() {
    let mut world = World::new(8);
    world.map = hf_sim::Map::new(40, 40, Terrain::Grass);
    let hall = world.data.building_key("hall").expect("hall");
    let cottage = world.data.building_key("cottage").expect("cottage");
    let goat = world.data.node_key("goat").expect("goat");

    assert_eq!(world.pop_used(PlayerId(0)), 0);
    assert_eq!(world.pop_cap(PlayerId(0)), 0);

    world
        .spawn_building(hall, PlayerId(0), Tile { x: 4, y: 4 })
        .expect("hall spawns");
    let cottage_id = world
        .spawn_building(cottage, PlayerId(0), Tile { x: 12, y: 4 })
        .expect("cottage spawns");
    // Make the cottage under construction: it must not contribute pop yet.
    world
        .entities
        .get_mut(cottage_id)
        .expect("cottage alive")
        .building
        .as_mut()
        .expect("cottage state")
        .build_ticks_left = 10;
    assert_eq!(world.pop_cap(PlayerId(0)), 5);

    for x in 4..7 {
        spawn_settler(&mut world, PlayerId(0), Tile { x, y: 16 });
    }
    spawn_settler(&mut world, PlayerId(1), Tile { x: 4, y: 17 });
    world
        .spawn_resource(goat, Tile { x: 10, y: 10 })
        .expect("goat spawns");
    assert_eq!(world.pop_used(PlayerId(0)), 3);
    assert_eq!(world.pop_used(PlayerId(1)), 1);
    assert_eq!(world.pop_cap(PlayerId(1)), 0);

    // A complete cottage adds its 5 pop, and the lobby pop limit caps the result.
    world
        .entities
        .get_mut(cottage_id)
        .expect("cottage alive")
        .building
        .as_mut()
        .expect("cottage state")
        .build_ticks_left = 0;
    assert_eq!(world.pop_cap(PlayerId(0)), 10);
    world.players[0].pop_limit = 7;
    assert_eq!(world.pop_cap(PlayerId(0)), 7);
    world.players[0].pop_limit = 2;
    assert_eq!(world.pop_cap(PlayerId(0)), 2);
}
