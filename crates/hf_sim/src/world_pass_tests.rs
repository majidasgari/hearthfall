use super::*;
use crate::entity::Order;
use crate::path::MoveLayer;
use crate::systems;

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn node_key(world: &World, key: &str) -> DefId {
    world.data.node_key(key).expect("default data has node")
}

#[test]
fn pass_grid_blocks_resources_and_buildings_and_keeps_fields_walkable() {
    let mut world = World::new(13);
    world.map = Map::new(20, 20, Terrain::Grass);
    // Shallows under the tree-water and water-hall checks so the Water and
    // Amphibious layers can show blocking that is not terrain blocking.
    for t in [tile(3, 0), tile(4, 0)] {
        assert!(world.map.set_terrain(t, Terrain::Shallows));
    }
    for y in 2..=5 {
        for x in 10..=13 {
            assert!(world.map.set_terrain(tile(x, y), Terrain::Shallows));
        }
    }
    assert!(world.map.set_terrain(tile(0, 19), Terrain::Cliff));

    let tree = node_key(&world, "tree");
    let bush = node_key(&world, "berry_bush");
    let tree_water = world.spawn_resource(tree, tile(3, 0)).expect("tree");
    let tree_land = world.spawn_resource(tree, tile(5, 5)).expect("tree");
    let bush_id = world.spawn_resource(bush, tile(6, 5)).expect("bush");
    let hall = world.data.building_key("hall").expect("hall");
    let hall_a = world
        .spawn_building(hall, PlayerId(0), tile(2, 8))
        .expect("hall A");
    let hall_b = world
        .spawn_building(hall, PlayerId(0), tile(10, 2))
        .expect("hall B over water");
    let hall_c = world
        .spawn_building(hall, PlayerId(0), tile(16, 2))
        .expect("hall C at the right edge");
    let hall_d = world
        .spawn_building(hall, PlayerId(0), tile(16, 16))
        .expect("hall D in the corner");
    let field = world.data.building_key("field").expect("field");
    let field_id = world
        .spawn_building(field, PlayerId(0), tile(15, 10))
        .expect("field");
    for id in [
        tree_water, tree_land, bush_id, hall_a, hall_b, hall_c, hall_d,
    ] {
        assert!(world.entities.get(id).is_some());
    }
    assert!(world.entities.get(field_id).is_some());

    let land = world.pass_grid(MoveLayer::Land);
    let water = world.pass_grid(MoveLayer::Water);
    let amphibious = world.pass_grid(MoveLayer::Amphibious);
    assert_eq!(land.layer, MoveLayer::Land);
    assert_eq!(water.layer, MoveLayer::Water);
    assert_eq!(amphibious.layer, MoveLayer::Amphibious);

    // A tree blocks on every layer; shallows are otherwise passable on Water
    // and Amphibious, so those false cells are the tree's doing.
    for grid in [&land, &water, &amphibious] {
        assert!(!grid.get(tile(3, 0)), "tree blocks all layers");
        assert!(!grid.get(tile(5, 5)), "tree blocks all layers");
    }
    assert!(!land.get(tile(4, 0)), "shallows are not land");
    assert!(water.get(tile(4, 0)), "control shallows are water");
    assert!(amphibious.get(tile(4, 0)));

    // A berry bush does not block land movement.
    assert!(land.get(tile(6, 5)));
    assert!(amphibious.get(tile(6, 5)));

    // Terrain cliffs stay blocked on every layer.
    for grid in [&land, &water, &amphibious] {
        assert!(!grid.get(tile(0, 19)), "cliff stays blocked");
    }

    // Hall A blocks all 16 tiles on Land and Amphibious, nothing around it.
    for y in 8..=11 {
        for x in 2..=5 {
            assert!(!land.get(tile(x, y)), "hall A land ({x},{y})");
            assert!(!amphibious.get(tile(x, y)), "hall A amphibious ({x},{y})");
        }
    }
    for t in [tile(1, 8), tile(2, 7), tile(6, 8), tile(2, 12), tile(6, 12)] {
        assert!(land.get(t), "outside hall A stays walkable at {t:?}");
        assert!(amphibious.get(t));
    }

    // Hall B sits on shallows: it blocks Amphibious but never Water.
    for y in 2..=5 {
        for x in 10..=13 {
            assert!(!amphibious.get(tile(x, y)), "hall B blocks amphibious");
            assert!(water.get(tile(x, y)), "hall B never blocks water");
            assert!(!land.get(tile(x, y)));
        }
    }

    // A field is walkable food: its whole 3x3 footprint stays walkable.
    for y in 10..=12 {
        for x in 15..=17 {
            assert!(land.get(tile(x, y)), "field land ({x},{y})");
            assert!(amphibious.get(tile(x, y)), "field amphibious ({x},{y})");
        }
    }
    assert!(land.get(tile(16, 11)), "field centre tile is walkable");

    // Buildings touching map edges block every footprint tile, including the
    // last row and column.
    for y in 2..=5 {
        for x in 16..=19 {
            assert!(!land.get(tile(x, y)), "right-edge hall ({x},{y})");
            assert!(!amphibious.get(tile(x, y)));
        }
    }
    for y in 16..=19 {
        for x in 16..=19 {
            assert!(!land.get(tile(x, y)), "corner hall ({x},{y})");
        }
    }
    assert!(!land.get(tile(19, 19)), "corner tile is blocked");
}

#[test]
fn spawned_animal_unit_advances_via_movement() {
    let mut world = World::new(14);
    let goat = node_key(&world, "goat");
    let id = world.spawn_resource(goat, tile(5, 5)).expect("goat spawns");
    let start = world.entities.get(id).expect("goat live").pos;
    assert_eq!(start, Pos::new(5_500, 5_500));
    {
        let unit = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
            .expect("goat has unit state");
        assert_eq!(unit.order, Order::Idle);
        unit.dest = Pos::new(5_900, 5_500);
        unit.moving = true;
    }
    systems::movement::plan(&mut world);
    systems::movement::run(&mut world);
    let after = world.entities.get(id).expect("goat still live").pos;
    assert_eq!(
        after,
        Pos::new(5_545, 5_500),
        "goat speed 900 / 20 = 45 position units per tick"
    );
}
