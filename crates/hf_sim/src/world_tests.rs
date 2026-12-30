use super::*;
use crate::entity::Order;
use hf_data::Def;

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn node_key(world: &World, key: &str) -> DefId {
    world.data.node_key(key).expect("default data has node")
}

#[test]
fn new_world_carries_default_data_and_eight_players() {
    let world = World::new(5);
    assert_eq!(world.tick, 0);
    assert_eq!(world.players.len(), PLAYER_MAX);
    assert_eq!(world.data.unit_count(), 55);
    assert_eq!(world.data.building_count(), 25);
    assert_eq!(world.data.node_count(), 12);
    assert_eq!(world.event_tick(), 0);
}

#[test]
fn spawn_unit_uses_definition_stats_and_rejects_buildings() {
    let mut world = World::new(5);
    let settler = world
        .data
        .unit_key("settler")
        .expect("default data has settlers");
    let id = world
        .spawn_unit(settler, PlayerId(0), Pos::new(1000, 2000))
        .expect("settler spawns");
    let entity = world.entities.get(id).expect("spawned entity is live");
    assert_eq!(entity.hp, 30);
    assert_eq!(entity.owner, PlayerId(0));
    assert_eq!(entity.pos, Pos::new(1000, 2000));
    assert_eq!(entity.building, None);
    assert_eq!(entity.resource, None);
    let unit = entity.unit.as_ref().expect("spawned entity has unit state");
    assert_eq!(unit.facing, 0);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.gather, None);

    let hall = world
        .data
        .building_key("hall")
        .expect("default data has halls");
    assert!(
        world
            .spawn_unit(hall, PlayerId(0), Pos::new(0, 0))
            .is_none()
    );
    assert_eq!(world.entities.len(), 1);
}

#[test]
fn step_runs_commands_then_systems_then_bumps_tick() {
    let mut world = World::new(9);
    let settler = world.data.unit_key("settler").expect("settler def");
    let id = world
        .spawn_unit(settler, PlayerId(0), Pos::new(0, 0))
        .expect("settler spawns");
    let mut events = Vec::new();
    let cmd = Command::Move {
        units: vec![id],
        to: Pos::new(900, 0),
        queue: false,
    };
    world.step(&[(PlayerId(0), cmd)], &mut events);
    let entity = world.entities.get(id).expect("settler is alive");
    assert_eq!(entity.pos.x, 45, "speed 900 / 20 = 45 per tick");
    assert_eq!(entity.pos.y, 0);
    assert_eq!(
        entity.unit.as_ref().map(|unit| unit.order),
        Some(Order::Move {
            to: Pos::new(900, 0)
        })
    );
    assert!(events.is_empty());
    assert_eq!(world.tick, 1);
    assert_eq!(world.event_tick(), 1);
}

#[test]
fn spawn_resource_rejects_bad_inputs_and_fills_every_field() {
    let mut world = World::new(7);
    let bush = node_key(&world, "berry_bush");
    let goat = node_key(&world, "goat");
    let tusker = node_key(&world, "tusker");
    let hall = world.data.building_key("hall").expect("hall building");
    let settler = world.data.unit_key("settler").expect("settler unit");

    for bad in [
        (hall, tile(1, 1)),
        (settler, tile(1, 1)),
        (DefId(9999), tile(1, 1)),
        (bush, tile(64, 0)),
        (bush, tile(0, 64)),
        (bush, tile(u16::MAX, u16::MAX)),
    ] {
        assert!(world.spawn_resource(bad.0, bad.1).is_none(), "{bad:?}");
    }
    assert!(world.entities.is_empty());

    let bush_id = world.spawn_resource(bush, tile(1, 2)).expect("bush spawns");
    let entity = world.entities.get(bush_id).expect("bush is live");
    assert_eq!(entity.def, bush);
    assert_eq!(entity.owner, PlayerId::NATURE);
    assert_eq!(entity.pos, Pos::new(1500, 2500));
    assert_eq!(entity.hp, 1);
    assert_eq!(entity.unit, None);
    assert_eq!(entity.building, None);
    let bush_amount = world.data.node(bush).expect("bush def").amount_milli;
    assert_eq!(bush_amount, 130_000);
    assert_eq!(
        entity.resource,
        Some(ResourceState {
            node: bush,
            remaining: 130_000,
            max: 130_000,
            variant: 3,
            owner: None,
            animal: false,
            decay_acc: 0,
        })
    );

    // Variant wraps by tile parity and each spawn gets the full amount.
    let second = world.spawn_resource(bush, tile(4, 4)).expect("second bush");
    let second = world.entities.get(second).expect("second bush live");
    assert_eq!(second.resource.as_ref().map(|r| r.variant), Some(0));
    assert_eq!(second.resource.as_ref().map(|r| r.remaining), Some(130_000));

    let goat_id = world.spawn_resource(goat, tile(2, 3)).expect("goat spawns");
    let goat_entity = world.entities.get(goat_id).expect("goat is live");
    assert_eq!(goat_entity.hp, 1);
    assert_eq!(goat_entity.unit, Some(UnitState::idle()));
    let goat_resource = goat_entity.resource.as_ref().expect("goat resource");
    assert_eq!(goat_resource.node, goat);
    assert!(goat_resource.animal);
    assert_eq!(goat_resource.owner, None);
    assert_eq!(goat_resource.variant, 1);
    assert_eq!(goat_resource.remaining, goat_resource.max);

    let tusker_id = world
        .spawn_resource(tusker, tile(3, 3))
        .expect("tusker spawns");
    let tusker_entity = world.entities.get(tusker_id).expect("tusker is live");
    assert_eq!(tusker_entity.hp, 20, "the tusker starts with 20 HP");
    assert_eq!(tusker_entity.unit, Some(UnitState::idle()));
    let tusker_resource = tusker_entity.resource.as_ref().expect("tusker resource");
    assert!(tusker_resource.animal);
    assert_eq!(tusker_resource.variant, 2);
    assert_eq!(tusker_resource.node, tusker);
    assert_eq!(world.entities.len(), 4);
}

#[test]
fn spawn_building_rejects_bad_inputs_and_positions_the_footprint() {
    let mut world = World::new(8);
    let hall = world.data.building_key("hall").expect("hall");
    let granary = world.data.building_key("granary").expect("granary");
    let field = world.data.building_key("field").expect("field");
    let settler = world.data.unit_key("settler").expect("settler");

    for bad in [
        (settler, tile(0, 0)),
        (DefId(9999), tile(0, 0)),
        (hall, tile(61, 0)),
        (hall, tile(0, 61)),
        (field, tile(62, 62)),
        (field, tile(u16::MAX, u16::MAX)),
    ] {
        assert!(
            world.spawn_building(bad.0, PlayerId(0), bad.1).is_none(),
            "{bad:?}"
        );
    }
    assert!(world.entities.is_empty());

    // Empty footprints are rejected even if the definition slips through.
    for (mut def, want_w, want_h) in [
        (world.data.building(hall).expect("hall def").clone(), 0, 4),
        (world.data.building(hall).expect("hall def").clone(), 4, 0),
    ] {
        def.w = want_w;
        def.h = want_h;
        let id = DefId(u16::try_from(world.data.defs.len()).expect("def index fits"));
        world.data.defs.push(Def::Building(def));
        assert!(
            world.spawn_building(id, PlayerId(0), tile(0, 0)).is_none(),
            "zero-sized footprint is rejected"
        );
    }
    assert!(world.entities.is_empty());

    let id = world
        .spawn_building(hall, PlayerId(1), tile(10, 20))
        .expect("hall spawns");
    let hall_def = world.data.building(hall).expect("hall def").clone();
    let entity = world.entities.get(id).expect("hall is live");
    assert_eq!(entity.def, hall);
    assert_eq!(entity.owner, PlayerId(1));
    assert_eq!(entity.pos, Pos::new(12_000, 22_000));
    assert_eq!(entity.hp, hall_def.hp);
    assert_eq!(entity.unit, None);
    assert_eq!(entity.resource, None);
    assert_eq!(entity.building, Some(BuildingState::complete()));
    assert!(
        entity
            .building
            .as_ref()
            .is_some_and(BuildingState::is_complete)
    );
    assert_eq!(building_origin(&hall_def, entity.pos), Some(tile(10, 20)));

    let granary_id = world
        .spawn_building(granary, PlayerId(0), tile(0, 0))
        .expect("granary spawns");
    let granary_entity = world.entities.get(granary_id).expect("granary live");
    assert_eq!(granary_entity.pos, Pos::new(1_000, 1_000));
    assert_eq!(granary_entity.resource, None);
    let granary_def = world.data.building(granary).expect("granary def").clone();
    assert_eq!(
        building_footprint(&granary_def, tile(0, 0)),
        (tile(0, 0), tile(1, 1))
    );

    // Footprints are inclusive and saturate for degenerate definitions.
    assert_eq!(
        building_footprint(&hall_def, tile(10, 20)),
        (tile(10, 20), tile(13, 23))
    );
    let (top_left, bottom_right) = building_footprint(&hall_def, tile(10, 20));
    assert_eq!((top_left, bottom_right), (tile(10, 20), tile(13, 23)));
    let mut degenerate = hall_def.clone();
    degenerate.w = 0;
    degenerate.h = 0;
    assert_eq!(
        building_footprint(&degenerate, tile(10, 20)),
        (tile(10, 20), tile(10, 20))
    );

    // Exact edge fits: 4x4 at (60,60) and 3x3 at (61,61) in a 64x64 map.
    assert!(
        world
            .spawn_building(hall, PlayerId(0), tile(60, 60))
            .is_some()
    );
    let edge_field = world
        .spawn_building(field, PlayerId(0), tile(61, 61))
        .expect("field fits the bottom-right corner");
    let field_def = world.data.building(field).expect("field def").clone();
    let edge_field = world.entities.get(edge_field).expect("edge field live");
    assert_eq!(
        building_origin(&field_def, edge_field.pos),
        Some(tile(61, 61))
    );
    assert_eq!(
        building_footprint(&field_def, tile(61, 61)),
        (tile(61, 61), tile(63, 63))
    );
}

#[test]
fn field_building_carries_its_two_hundred_food_resource() {
    let mut world = World::new(11);
    let field = world.data.building_key("field").expect("field");
    let field_def = world.data.building(field).expect("field def").clone();
    assert_eq!(field_def.key, "field");
    let field_node = node_key(&world, "field");
    let id = world
        .spawn_building(field, PlayerId(2), tile(20, 10))
        .expect("field spawns");
    let entity = world.entities.get(id).expect("field is live");
    assert_eq!(entity.pos, Pos::new(21_500, 11_500));
    assert_eq!(entity.hp, field_def.hp);
    assert_eq!(entity.owner, PlayerId(2));
    assert_eq!(entity.unit, None);
    assert_eq!(entity.building, Some(BuildingState::complete()));
    assert_eq!(
        entity.resource,
        Some(ResourceState {
            node: field_node,
            remaining: 200_000,
            max: 200_000,
            variant: 0,
            owner: Some(PlayerId(2)),
            animal: false,
            decay_acc: 0,
        })
    );
    assert!(!world.data.node(field_node).expect("field node").blocks);
}

#[test]
fn speed_of_reads_units_animals_and_returns_zero_otherwise() {
    let mut world = World::new(10);
    let settler_def = world.data.unit_key("settler").expect("settler def");
    let settler = world
        .spawn_unit(settler_def, PlayerId(0), Pos::new(0, 0))
        .expect("settler spawns");
    assert_eq!(world.speed_of(settler), 900);

    let mut elk_id = None;
    for (key, speed) in [("goat", 900), ("elk", 1000), ("tusker", 800)] {
        let id = world
            .spawn_resource(node_key(&world, key), tile(5, 5))
            .expect("animal spawns");
        assert_eq!(world.speed_of(id), speed, "{key}");
        if key == "elk" {
            elk_id = Some(id);
        }
    }
    let elk_id = elk_id.expect("the elk spawned");
    world
        .entities
        .get_mut(elk_id)
        .expect("elk is alive")
        .resource
        .as_mut()
        .expect("elk resource")
        .animal = false;
    assert_eq!(world.speed_of(elk_id), 0, "a carcass has no speed");
    for key in ["tree", "berry_bush", "gold", "stone"] {
        let id = world
            .spawn_resource(node_key(&world, key), tile(6, 6))
            .expect("node spawns");
        assert_eq!(world.speed_of(id), 0, "{key}");
    }
    let hall = world.data.building_key("hall").expect("hall");
    let hall_id = world
        .spawn_building(hall, PlayerId(0), tile(1, 1))
        .expect("hall spawns");
    assert_eq!(world.speed_of(hall_id), 0);
    assert_eq!(
        world.speed_of(EntityId {
            index: 999,
            generation: 1,
        }),
        0
    );
    assert_eq!(world.speed_of(EntityId::default()), 0);

    let removed = world.entities.remove(settler).expect("settler removed");
    assert_eq!(removed.id, settler);
    assert_eq!(world.speed_of(settler), 0, "stale ids have no speed");
}
