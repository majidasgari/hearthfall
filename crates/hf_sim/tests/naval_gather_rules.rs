//! Integration tests for centralized gather eligibility across direct commands,
//! construction auto-gather and rally points.

use hf_sim::{
    Command, EntityId, Map, Order, PlayerId, Pos, Resource, SimEvent, Target, Terrain, Tile,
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

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state exists")
}

fn find_unit(world: &World, def: hf_sim::DefId) -> EntityId {
    world
        .entities
        .iter()
        .find(|entity| entity.def == def && entity.unit.is_some() && entity.resource.is_none())
        .map(|entity| entity.id)
        .expect("unit was spawned")
}

#[test]
fn harbor_completion_near_deep_fish_leaves_finishing_settler_idle() {
    let mut world = World::new(101);
    world.map = Map::new(24, 24, Terrain::Grass);
    fill_water(&mut world, 4, 7, 4, 6);
    world.players[0].resources[Resource::Timber.index()] = 1_000_000;
    let harbor_def = world.data.building_key("harbor").expect("harbor def");
    let harbor_tile = Tile { x: 4, y: 4 };
    assert!(world.can_place(harbor_def, harbor_tile));
    spawn_node(&mut world, "deep_fish", Tile { x: 7, y: 4 });
    let settler = spawn_unit(&mut world, "settler", P0, Tile { x: 4, y: 3 });
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Build {
                units: vec![settler],
                def: harbor_def,
                tile: harbor_tile,
                queue: false,
            },
        )],
        &mut events,
    );
    let site = world
        .entities
        .iter()
        .find(|entity| entity.def == harbor_def && entity.building.is_some())
        .map(|entity| entity.id)
        .expect("harbor site spawned");
    let mut built = false;
    for _ in 0..1_000 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built = true;
            break;
        }
    }
    assert!(built, "harbor completes within the bounded tick loop");
    let state = unit(&world, settler);
    assert_eq!(state.order, Order::Idle);
    assert!(
        state.gather.is_none(),
        "settler must not start a water-node gather cycle"
    );
}

#[test]
fn hall_rally_to_deep_fish_does_not_gather_order_trained_settler() {
    let mut world = World::new(102);
    world.map = Map::new(32, 32, Terrain::Grass);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 4, y: 4 });
    world.players[0].resources[Resource::Food.index()] = 1_000_000;
    let deep_fish = spawn_node(&mut world, "deep_fish", Tile { x: 20, y: 20 });
    let settler_def = world.data.unit_key("settler").expect("settler def");
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::SetRally {
                building: hall,
                target: Target::Entity(deep_fish),
            },
        )],
        &mut events,
    );
    world.step(
        &[(
            P0,
            Command::Train {
                building: hall,
                def: settler_def,
                count: 1,
            },
        )],
        &mut events,
    );
    let mut trained = false;
    for _ in 0..600 {
        events.clear();
        world.step(&[], &mut events);
        if events.iter().any(|event| {
            matches!(event, SimEvent::Trained { player, def } if *player == P0 && *def == settler_def)
        }) {
            trained = true;
            break;
        }
    }
    assert!(trained, "settler trains within the bounded tick loop");
    let settler = find_unit(&world, settler_def);
    let state = unit(&world, settler);
    assert!(
        !matches!(state.order, Order::Gather { .. }),
        "settler must not get a Gather order for deep_fish"
    );
    assert!(
        state.gather.is_none(),
        "settler must not get water-node gather state"
    );
}

#[test]
fn harbor_rally_to_deep_fish_does_not_gather_order_non_fishing_ferry() {
    let mut world = World::new(103);
    world.map = Map::new(32, 32, Terrain::Grass);
    fill_water(&mut world, 3, 8, 3, 8);
    let harbor = spawn_building(&mut world, "harbor", P0, Tile { x: 4, y: 4 });
    spawn_building(&mut world, "hall", P0, Tile { x: 20, y: 20 });
    world.players[0].era = 2;
    world.players[0].resources[Resource::Timber.index()] = 1_000_000;
    let deep_fish = spawn_node(&mut world, "deep_fish", Tile { x: 7, y: 5 });
    let ferry_def = world.data.unit_key("ferry").expect("ferry def");
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::SetRally {
                building: harbor,
                target: Target::Entity(deep_fish),
            },
        )],
        &mut events,
    );
    world.step(
        &[(
            P0,
            Command::Train {
                building: harbor,
                def: ferry_def,
                count: 1,
            },
        )],
        &mut events,
    );
    let mut trained = false;
    for _ in 0..1_200 {
        events.clear();
        world.step(&[], &mut events);
        if events.iter().any(|event| {
            matches!(event, SimEvent::Trained { player, def } if *player == P0 && *def == ferry_def)
        }) {
            trained = true;
            break;
        }
    }
    assert!(trained, "ferry trains within the bounded tick loop");
    let ferry = find_unit(&world, ferry_def);
    let state = unit(&world, ferry);
    assert!(
        !matches!(state.order, Order::Gather { .. }),
        "non-fishing ferry must not get a Gather order for deep_fish"
    );
    assert!(
        state.gather.is_none(),
        "non-fishing ferry must not get water-node gather state"
    );
    let target_pos = world.entities.get(deep_fish).expect("deep_fish node").pos;
    assert_eq!(state.order, Order::Move { to: target_pos });
}
