//! Hunting integration tests for the phase 07b fixes.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, GatherPhase, Map, Order, Route, SimEvent, Terrain, UnitState, World};

fn spawn_settler(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler definition");
    world
        .spawn_unit(def, PlayerId(0), Pos::tile_center(tile))
        .expect("settler spawns")
}

fn spawn_animal(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).expect("node definition");
    world.spawn_resource(def, tile).expect("animal spawns")
}

fn pos_of(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is alive").pos
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is alive").hp
}

fn unit_of(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("entity is alive")
        .unit
        .as_ref()
        .expect("entity has unit state")
}

fn moving(world: &World, id: EntityId) -> bool {
    unit_of(world, id).moving
}

fn is_animal(world: &World, id: EntityId) -> bool {
    world
        .entities
        .get(id)
        .expect("entity is alive")
        .resource
        .as_ref()
        .expect("entity has resource state")
        .animal
}

fn gather_carrying(world: &World, id: EntityId) -> i64 {
    unit_of(world, id)
        .gather
        .as_ref()
        .expect("entity has gather state")
        .carrying
}

fn gather_order(units: Vec<EntityId>, target: EntityId) -> Command {
    Command::Gather {
        units,
        target,
        queue: false,
    }
}

fn teleport(world: &mut World, id: EntityId, tile: Tile) {
    world.entities.get_mut(id).expect("entity is alive").pos = Pos::tile_center(tile);
}

/// Asserts the settler is not on a cliff and that its routing still matches its dest.
fn assert_settler_routing(world: &World, settler: EntityId) {
    let entity = world.entities.get(settler).expect("settler is alive");
    let tile = entity.pos.tile();
    assert_ne!(
        world.map.terrain(tile),
        Some(Terrain::Cliff),
        "settler entered a cliff tile {tile:?}"
    );
    let unit = unit_of(world, settler);
    match unit.route {
        Route::Path => {
            let reaches_dest = match unit.path.last() {
                Some(waypoint) => waypoint.tile() == unit.dest.tile(),
                None => entity.pos.tile() == unit.dest.tile(),
            };
            assert!(
                reaches_dest,
                "Route::Path must end on dest {:?}: route={:?} path={:?} pos={:?}",
                unit.dest, unit.route, unit.path, entity.pos
            );
        }
        Route::Pending(goal) => assert_eq!(
            goal,
            unit.dest.tile(),
            "Route::Pending must name the dest tile"
        ),
        Route::None | Route::Flow(_) => {}
    }
}

#[test]
fn a_fleeing_elk_killed_by_gather_becomes_a_stationary_carcass() {
    let mut world = World::new(61);
    let settler = spawn_settler(&mut world, Tile { x: 11, y: 10 });
    let elk = spawn_animal(&mut world, "elk", Tile { x: 10, y: 10 });
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert!(moving(&world, elk), "herd makes the elk flee");

    events.clear();
    world.step(
        &[(PlayerId(0), gather_order(vec![settler], elk))],
        &mut events,
    );

    let entity = world.entities.get(elk).expect("elk entity still exists");
    assert_eq!(entity.hp, 0);
    assert!(!entity.resource.as_ref().expect("elk resource").animal);
    let unit = entity.unit.as_ref().expect("elk has unit state");
    assert!(!unit.moving, "the carcass stops moving");
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert!(events.contains(&SimEvent::Died { id: elk }));
    let carcass_pos = entity.pos;

    for _ in 0..20 {
        world.step(&[], &mut events);
    }
    let entity = world.entities.get(elk).expect("carcass survives 20 ticks");
    assert_eq!(entity.pos, carcass_pos, "the carcass does not move");
    assert!(!unit_of(&world, elk).moving);
}

#[test]
fn an_elk_behind_a_cliff_wall_is_chased_without_a_shortcut() {
    let mut world = World::new(61);
    let mut map = Map::new(24, 24, Terrain::Grass);
    for y in 5..=15 {
        assert!(map.set_terrain(Tile { x: 17, y }, Terrain::Cliff));
        assert!(map.set_terrain(Tile { x: 19, y }, Terrain::Cliff));
    }
    for y in 16..=23 {
        for x in 16..=23 {
            assert!(map.set_terrain(Tile { x, y }, Terrain::Cliff));
        }
    }
    for y in 0..=23 {
        for x in 20..=23 {
            assert!(map.set_terrain(Tile { x, y }, Terrain::Cliff));
        }
    }
    world.map = map;
    let settler = spawn_settler(&mut world, Tile { x: 10, y: 14 });
    let elk = spawn_animal(&mut world, "elk", Tile { x: 18, y: 14 });
    let mut events = Vec::new();

    world.step(
        &[(PlayerId(0), gather_order(vec![settler], elk))],
        &mut events,
    );
    assert_settler_routing(&world, settler);
    while world.tick < 800 && is_animal(&world, elk) {
        world.step(&[], &mut events);
        assert_settler_routing(&world, settler);
    }

    assert!(
        !is_animal(&world, elk),
        "the elk must be killed within 800 ticks (world.tick {})",
        world.tick
    );
    let carcass = world.entities.get(elk).expect("elk remains as a carcass");
    assert_eq!(carcass.hp, 0);
    assert!(!carcass.resource.as_ref().expect("elk resource").animal);
}

#[test]
fn tusker_contact_counts_forty_ticks_from_first_touch_and_resets() {
    let mut world = World::new(57);
    let tusker = spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, Tile { x: 30, y: 30 });
    let mut events = Vec::new();

    for _ in 0..17 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 17);
    assert_eq!(hp_of(&world, settler), 30);

    teleport(&mut world, settler, Tile { x: 11, y: 10 });
    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 56);
    assert_eq!(hp_of(&world, settler), 30, "no hit before 40 contact ticks");

    world.step(&[], &mut events);
    assert_eq!(world.tick, 57);
    assert_eq!(hp_of(&world, settler), 26, "first hit on contact tick 40");
    assert!(
        pos_of(&world, tusker).chebyshev_tiles(pos_of(&world, settler)) <= 1,
        "the tusker stays in contact while it chases"
    );

    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 96);
    assert_eq!(
        hp_of(&world, settler),
        26,
        "no second hit before 80 contact ticks"
    );
    world.step(&[], &mut events);
    assert_eq!(world.tick, 97);
    assert_eq!(hp_of(&world, settler), 22, "second hit on contact tick 80");

    teleport(&mut world, settler, Tile { x: 30, y: 30 });
    for _ in 0..3 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 100);
    assert_eq!(hp_of(&world, settler), 22, "leaving range resets the count");

    teleport(&mut world, settler, Tile { x: 11, y: 10 });
    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 139);
    assert_eq!(hp_of(&world, settler), 22, "contact restarts from zero");
    world.step(&[], &mut events);
    assert_eq!(world.tick, 140);
    assert_eq!(hp_of(&world, settler), 18, "first hit after the reset");
}

#[test]
fn gather_retaliation_death_counts_a_unit_loss_in_stats() {
    let mut world = World::new(60);
    let tusker = spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, Tile { x: 11, y: 10 });
    world
        .entities
        .get_mut(settler)
        .expect("settler is alive")
        .hp = 4;
    let mut events = Vec::new();

    world.step(
        &[(PlayerId(0), gather_order(vec![settler], tusker))],
        &mut events,
    );
    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert!(!world.entities.contains(settler));
    assert!(events.contains(&SimEvent::Died { id: settler }));
    assert_eq!(world.stats[0].losses, 1);
}

#[test]
fn settler_vs_tusker_fight_kills_the_tusker_and_the_survivor_gathers_the_carcass() {
    let mut world = World::new(59);
    let tusker = spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let a = spawn_settler(&mut world, Tile { x: 11, y: 10 });
    let b = spawn_settler(&mut world, Tile { x: 11, y: 11 });
    world.entities.get_mut(a).expect("A is alive").hp = 4;
    let mut events = Vec::new();

    world.step(
        &[(PlayerId(0), gather_order(vec![a, b], tusker))],
        &mut events,
    );
    for _ in 0..38 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 39);
    assert_eq!(hp_of(&world, a), 4);
    assert_eq!(hp_of(&world, b), 30);
    assert_eq!(hp_of(&world, tusker), 20);
    assert!(events.is_empty(), "no damage before contact tick 40");

    world.step(&[], &mut events);
    assert_eq!(world.tick, 40);
    assert!(!world.entities.contains(a), "A dies on the first exchange");
    assert!(events.contains(&SimEvent::Died { id: a }));
    assert_eq!(hp_of(&world, tusker), 14, "A and B each hit for 3");
    assert_eq!(hp_of(&world, b), 26, "B takes 4 from the first exchange");

    for &(tick, tusker_hp, b_hp) in &[(80u32, 11, 22), (120, 8, 18), (160, 5, 14), (200, 2, 10)] {
        while world.tick < tick {
            world.step(&[], &mut events);
        }
        assert_eq!(world.tick, tick);
        assert_eq!(hp_of(&world, tusker), tusker_hp, "tusker hp at tick {tick}");
        assert_eq!(hp_of(&world, b), b_hp, "B hp at tick {tick}");
    }

    while world.tick < 240 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 240);
    assert!(!world.entities.contains(a));
    assert_eq!(
        hp_of(&world, tusker),
        0,
        "the 7th settler hit kills the 20-hp tusker"
    );
    assert!(!is_animal(&world, tusker), "the tusker became a carcass");
    assert!(events.contains(&SimEvent::Died { id: tusker }));
    assert_eq!(hp_of(&world, b), 6, "B takes the 7th retaliation");

    let carrying_at_death = gather_carrying(&world, b);
    for _ in 0..5 {
        world.step(&[], &mut events);
    }
    let unit = unit_of(&world, b);
    assert_eq!(unit.order, Order::Gather { target: tusker });
    let gather = unit.gather.as_ref().expect("B keeps its gather cycle");
    assert_eq!(gather.target, tusker);
    assert_eq!(gather.phase, GatherPhase::Working);
    assert!(
        gather.carrying > carrying_at_death,
        "B gathers food from the carcass: {} -> {}",
        carrying_at_death,
        gather.carrying
    );
}
