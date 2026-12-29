//! Phase 14 naval integration tests: harbor placement, fishing, fish traps and
//! ferry transport across water.

use hf_sim::path::MoveLayer;
use hf_sim::{
    Command, EntityId, GatherPhase, Map, Order, PlayerId, Pos, Resource, SimEvent, Terrain, Tile,
    UnitState, World,
};

const P0: PlayerId = PlayerId(0);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}
fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}
fn spawn_node(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).expect("node definition");
    world.spawn_resource(def, tile).expect("node spawns")
}
fn fill_water(world: &mut World, x0: u16, x1: u16, y0: u16, y1: u16) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            assert!(world.map.set_terrain(Tile { x, y }, Terrain::DeepWater));
        }
    }
}
fn food(world: &World) -> i64 {
    world.players[0].resources[Resource::Food.index()]
}
fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state exists")
}
fn gather(units: Vec<EntityId>, target: EntityId) -> Command {
    Command::Gather {
        units,
        target,
        queue: false,
    }
}
fn move_to(units: Vec<EntityId>, to: Pos) -> Command {
    Command::Move {
        units,
        to,
        queue: false,
    }
}
#[test]
fn harbor_requires_water_footprint_with_adjacent_land() {
    let mut world = World::new(1);
    world.map = Map::new(24, 24, Terrain::Grass);
    let harbor = world.data.building_key("harbor").expect("harbor def");
    assert!(!world.can_place(harbor, Tile { x: 4, y: 4 }));
    fill_water(&mut world, 4, 6, 4, 6);
    assert!(world.can_place(harbor, Tile { x: 4, y: 4 }));
    world.map.set_terrain(Tile { x: 5, y: 5 }, Terrain::Grass);
    assert!(!world.can_place(harbor, Tile { x: 4, y: 4 }));
    world
        .map
        .set_terrain(Tile { x: 5, y: 5 }, Terrain::Shallows);
    assert!(world.can_place(harbor, Tile { x: 4, y: 4 }));

    let pond_harbor = spawn_building(&mut world, "harbor", P0, Tile { x: 4, y: 4 });
    let spawn = world.spawn_point_for(pond_harbor);
    assert!(
        spawn.is_none(),
        "shore_only harbor with no passable-water ring tile must return None, not land: {spawn:?}"
    );

    let mut ocean = World::new(2);
    ocean.map = Map::new(24, 24, Terrain::DeepWater);
    assert!(!ocean.can_place(harbor, Tile { x: 4, y: 4 }));
    ocean.map.set_terrain(Tile { x: 20, y: 20 }, Terrain::Grass);
    assert!(!ocean.can_place(harbor, Tile { x: 4, y: 4 }));
    ocean.map.set_terrain(Tile { x: 7, y: 7 }, Terrain::Grass);
    assert!(ocean.can_place(harbor, Tile { x: 4, y: 4 }));

    let id = spawn_building(&mut ocean, "harbor", P0, Tile { x: 4, y: 4 });
    let spawn = ocean.spawn_point_for(id).expect("harbor spawn point");
    let tile = spawn.tile();
    assert_eq!(spawn, Pos::tile_center(tile));
    assert!(
        ocean.map.terrain(tile).is_some_and(Terrain::is_water),
        "spawn point {tile:?} must be water"
    );
    assert!(
        tile.x == 3 || tile.x == 7 || tile.y == 3 || tile.y == 7,
        "spawn point {tile:?} must lie on the footprint ring"
    );
}
#[test]
fn fishing_skiff_gathers_220_deep_fish_and_deposits_at_harbor() {
    let mut world = World::new(3);
    world.map = Map::new(40, 40, Terrain::Grass);
    fill_water(&mut world, 4, 20, 4, 14);
    let harbor = spawn_building(&mut world, "harbor", P0, Tile { x: 10, y: 12 });
    let harbor_def = world.data.building_key("harbor").expect("harbor def");
    assert!(
        world
            .data
            .building(harbor_def)
            .expect("harbor definition")
            .dropoff
            .contains(&Resource::Food),
        "harbor must be a food drop-off"
    );
    assert_eq!(
        world.entities.get(harbor).expect("harbor").pos,
        Pos::new(11_500, 13_500)
    );
    let node = spawn_node(&mut world, "deep_fish", Tile { x: 10, y: 10 });
    let skiff = spawn_unit(&mut world, "fishing_skiff", P0, Tile { x: 10, y: 11 });
    assert_eq!(
        world
            .entities
            .get(skiff)
            .expect("skiff")
            .pos
            .chebyshev_tiles(world.entities.get(node).expect("node").pos),
        1
    );

    let before = food(&world);
    let mut events = Vec::new();
    world.step(&[(P0, gather(vec![skiff], node))], &mut events);
    assert_eq!(unit(&world, skiff).order, Order::Gather { target: node });
    let mut died = false;
    let mut deposited = false;
    for _ in 0..20_000 {
        if !world.entities.contains(node) && food(&world) == before + 220_000 {
            deposited = true;
            break;
        }
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Died { id: node }) {
            died = true;
        }
    }
    assert!(died, "depleting deep_fish emits Died");
    assert!(deposited, "skiff must gather and deposit all 220 food");
    assert!(!world.entities.contains(node), "deep_fish node is gone");
    assert_eq!(food(&world), before + 220_000);
    let state = unit(&world, skiff);
    assert_eq!(state.order, Order::Idle);
    assert!(state.gather.is_none());
    assert!(!state.moving);
}
#[test]
fn fishing_skiff_builds_a_700_food_fish_trap() {
    let mut world = World::new(4);
    world.map = Map::new(24, 24, Terrain::Grass);
    fill_water(&mut world, 5, 14, 5, 14);
    world.players[0].era = 2;
    world.players[0].resources = [0, 1_000_000, 0, 0];
    let trap_def = world.data.building_key("fish_trap").expect("fish trap def");
    let trap_building = world
        .data
        .building(trap_def)
        .expect("fish trap definition")
        .clone();
    assert_eq!(trap_building.build_ticks, 800);
    assert!(trap_building.dropoff.is_empty());

    let skiff = spawn_unit(&mut world, "fishing_skiff", P0, Tile { x: 9, y: 9 });
    let tile = Tile { x: 10, y: 9 };
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Build {
                units: vec![skiff],
                def: trap_def,
                tile,
                queue: false,
            },
        )],
        &mut events,
    );
    let site = world
        .entities
        .iter()
        .find(|entity| entity.def == trap_def && entity.building.is_some())
        .map(|entity| entity.id)
        .expect("fish_trap site spawned");
    assert!(
        !world
            .entities
            .get(site)
            .expect("site")
            .building
            .as_ref()
            .expect("building state")
            .is_complete()
    );
    let mut built = false;
    for _ in 0..900 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built = true;
            break;
        }
    }
    assert!(built, "fish_trap completes within 800 build ticks");
    let entity = world.entities.get(site).expect("trap");
    assert!(entity.building.as_ref().expect("trap state").is_complete());
    let resource = entity
        .resource
        .as_ref()
        .expect("finished trap carries a resource node");
    assert_eq!((resource.remaining, resource.max), (700_000, 700_000));
    assert_eq!(
        world.data.node(resource.node).expect("trap node def").key,
        "fish_trap"
    );
    assert!(
        world
            .data
            .building(entity.def)
            .expect("trap def")
            .dropoff
            .is_empty()
    );
    let state = unit(&world, skiff);
    assert_eq!(state.order, Order::Idle);
    assert!(state.gather.is_none());
    let built_tile = world.entities.get(skiff).expect("skiff").pos.tile();
    assert_ne!(built_tile, tile, "skiff stops adjacent to the trap");
    let goal = Pos::tile_center(Tile { x: 12, y: 12 });
    world.step(&[(P0, move_to(vec![skiff], goal))], &mut events);
    let mut arrived = false;
    for _ in 0..2_000 {
        world.step(&[], &mut events);
        arrived = !unit(&world, skiff).moving;
        if arrived {
            break;
        }
    }
    assert!(arrived, "skiff finishes its move after the trap completes");
    let final_tile = world.entities.get(skiff).expect("skiff").pos.tile();
    assert_ne!(final_tile, tile, "skiff leaves the former trap tile");
}
#[test]
fn ferry_carries_six_levy_across_lake_and_unloads_on_far_shore() {
    let mut world = World::new(5);
    world.map = Map::new(40, 18, Terrain::Grass);
    fill_water(&mut world, 3, 36, 5, 10);
    let ferry = spawn_unit(&mut world, "ferry", P0, Tile { x: 10, y: 5 });
    let levy: Vec<EntityId> = [(9, 4), (9, 4), (10, 4), (10, 4), (11, 4), (11, 4)]
        .into_iter()
        .map(|(x, y)| spawn_unit(&mut world, "levy", P0, Tile { x, y }))
        .collect();
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Garrison {
                units: levy.clone(),
                target: ferry,
            },
        )],
        &mut events,
    );
    for &id in &levy {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, Some(ferry), "levy boarded the ferry");
        assert_eq!(state.order, Order::Idle);
        assert!(!state.moving);
    }

    let far_tile = Tile { x: 10, y: 10 };
    world.step(
        &[(P0, move_to(vec![ferry], Pos::tile_center(far_tile)))],
        &mut events,
    );
    let mut arrived = false;
    for _ in 0..2_000 {
        world.step(&[], &mut events);
        let entity = world.entities.get(ferry).expect("ferry");
        if !unit(&world, ferry).moving && entity.pos.tile() == far_tile {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "ferry reaches the far shore");
    events.clear();
    world.step(
        &[(P0, Command::Ungarrison { building: ferry })],
        &mut events,
    );
    let land = world.pass_grid(MoveLayer::Land);
    for &id in &levy {
        let entity = world.entities.get(id).expect("levy still alive");
        let state = entity.unit.as_ref().expect("levy unit state");
        assert_eq!(state.garrisoned, None, "levy unloaded");
        assert!(!state.moving);
        let tile = entity.pos.tile();
        assert!(land.get(tile), "levy {id:?} unloaded on land {tile:?}");
        assert!(
            (11..=13).contains(&tile.y),
            "levy {id:?} unloaded near the far shore: {tile:?}"
        );
        assert!(
            i32::from(tile.x).abs_diff(10) <= 4,
            "levy {id:?} unloaded near the crossing: {tile:?}"
        );
    }
}
#[test]
fn ship_move_onto_land_stops_at_nearest_water_tile() {
    let mut world = World::new(6);
    world.map = Map::new(28, 28, Terrain::Grass);
    fill_water(&mut world, 5, 14, 5, 14);
    let galley = spawn_unit(&mut world, "war_galley", P0, Tile { x: 9, y: 9 });
    let target = Tile { x: 20, y: 9 };
    let mut events = Vec::new();
    world.step(
        &[(P0, move_to(vec![galley], Pos::tile_center(target)))],
        &mut events,
    );
    let mut stopped = false;
    for _ in 0..2_000 {
        world.step(&[], &mut events);
        if !unit(&world, galley).moving {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "war galley stops at the closest water tile");
    let final_tile = world.entities.get(galley).expect("galley").pos.tile();
    assert_ne!(final_tile, target);
    assert!(
        world.pass_grid(MoveLayer::Water).get(final_tile),
        "final tile {final_tile:?} must be water-passable"
    );
    let dx = i32::from(final_tile.x) - i32::from(target.x);
    let dy = i32::from(final_tile.y) - i32::from(target.y);
    assert!(
        dx.abs().max(dy.abs()) <= 8,
        "final tile {final_tile:?} is close to target {target:?}"
    );
}
#[test]
fn land_settler_gathers_shore_fish_from_adjacent_land() {
    let mut world = World::new(7);
    world.map = Map::new(24, 24, Terrain::Grass);
    world
        .map
        .set_terrain(Tile { x: 10, y: 10 }, Terrain::DeepWater);
    let node = spawn_node(&mut world, "shore_fish", Tile { x: 10, y: 10 });
    let settler = spawn_unit(&mut world, "settler", P0, Tile { x: 10, y: 11 });
    spawn_building(&mut world, "granary", P0, Tile { x: 11, y: 11 });

    let before = food(&world);
    let mut events = Vec::new();
    world.step(&[(P0, gather(vec![settler], node))], &mut events);
    let mut deposited = false;
    for _ in 0..1_500 {
        if food(&world) > before {
            deposited = true;
            break;
        }
        world.step(&[], &mut events);
    }
    assert!(deposited, "land settler deposits a shore_fish load");
    assert_eq!(food(&world), before + 10_000);
    assert_eq!(
        world
            .entities
            .get(node)
            .expect("shore_fish node")
            .resource
            .as_ref()
            .expect("resource state")
            .remaining,
        210_000
    );
    let state = unit(&world, settler);
    assert_eq!(
        state.gather.as_ref().expect("gather state").phase,
        GatherPhase::BackToNode
    );
}
