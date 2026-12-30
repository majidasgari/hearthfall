//! Phase 13 garrison and Town Bell integration tests (task 12.3).

use hf_data::Stat;
use hf_sim::{
    Command, EntityId, Order, PlayerId, Pos, Route, SimEvent, Tile, UnitState, World, apply_command,
};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).unwrap();
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .unwrap()
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).unwrap();
    world.spawn_building(def, owner, tile).unwrap()
}

fn spawn_tree(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.node_key("tree").unwrap();
    world.spawn_resource(def, tile).unwrap()
}

fn apply(world: &mut World, issuer: PlayerId, command: &Command) -> bool {
    apply_command(world, issuer, command, &mut Vec::new())
}

fn tick(world: &mut World, ticks: u32) {
    let mut events = Vec::new();
    for _ in 0..ticks {
        world.step(&[], &mut events);
    }
}

fn garrison(units: Vec<EntityId>, target: EntityId) -> Command {
    Command::Garrison { units, target }
}
fn ungarrison(building: EntityId) -> Command {
    Command::Ungarrison { building }
}
fn town_bell(hall: EntityId, ring: bool) -> Command {
    Command::TownBell { hall, ring }
}
fn gather(units: Vec<EntityId>, target: EntityId) -> Command {
    Command::Gather {
        units,
        target,
        queue: false,
    }
}

fn move_cmd(units: Vec<EntityId>, to: Pos) -> Command {
    Command::Move {
        units,
        to,
        queue: false,
    }
}

fn unit(world: &World, id: EntityId) -> UnitState {
    world.entities.get(id).unwrap().unit.clone().unwrap()
}

fn pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).unwrap().pos
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).unwrap().hp
}

fn hps(world: &World, units: &[EntityId]) -> Vec<i32> {
    units.iter().map(|&id| hp(world, id)).collect()
}

fn set_hp(world: &mut World, id: EntityId, value: i32) {
    world.entities.get_mut(id).unwrap().hp = value;
}

fn garrison_list(world: &World, building: EntityId) -> Vec<EntityId> {
    let entity = world.entities.get(building).unwrap();
    entity.building.as_ref().unwrap().garrison.clone()
}

fn max_hp(world: &World, id: EntityId) -> i32 {
    let entity = world.entities.get(id).unwrap();
    world.unit_stat(entity.owner, world.data.unit(entity.def).unwrap(), Stat::Hp)
}

#[test]
fn hall_garrisons_three_settlers_and_heals_one_hp_per_ten_ticks() {
    let mut world = World::new(1);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 5, y: 5 });
    let units: Vec<EntityId> = (0..3u16)
        .map(|i| spawn_unit(&mut world, "settler", P0, Tile { x: 5 + i, y: 9 }))
        .collect();
    for &id in &units {
        set_hp(&mut world, id, 10);
    }
    assert!(apply(&mut world, P0, &garrison(units.clone(), hall)));
    let hall_pos = pos(&world, hall);
    assert_eq!(garrison_list(&world, hall), units);
    for &id in &units {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, Some(hall));
        assert_eq!(state.order, Order::Idle);
        assert_eq!(state.saved_order, Some(Order::Idle));
        assert_eq!(state.target, None);
        assert_eq!(state.route, Route::None);
        assert!(state.path.is_empty());
        assert!(!state.moving);
        assert_eq!(state.gather, None);
        assert_eq!(pos(&world, id), hall_pos);
    }

    tick(&mut world, 9);
    assert_eq!(hps(&world, &units), vec![10, 10, 10], "no heal before ten");
    tick(&mut world, 1);
    assert_eq!(hps(&world, &units), vec![11, 11, 11], "one hp after ten");
    tick(&mut world, 9);
    assert_eq!(hps(&world, &units), vec![11, 11, 11]);
    tick(&mut world, 1);
    assert_eq!(
        hps(&world, &units),
        vec![12, 12, 12],
        "second heal at twenty"
    );

    let top = max_hp(&world, units[0]);
    for &id in &units {
        set_hp(&mut world, id, top - 1);
    }
    tick(&mut world, 20);
    assert_eq!(hps(&world, &units), vec![top; 3], "healing caps at max hp");
}

#[test]
fn watchtower_garrison_respects_capacity_and_reach() {
    let mut world = World::new(2);
    let tower = spawn_building(&mut world, "watchtower", P0, Tile { x: 20, y: 20 });
    let far = spawn_unit(&mut world, "settler", P0, Tile { x: 23, y: 20 });
    assert!(!apply(&mut world, P0, &garrison(vec![far], tower)));
    assert!(
        garrison_list(&world, tower).is_empty(),
        "three tiles is too far"
    );
    let edge = spawn_unit(&mut world, "settler", P0, Tile { x: 22, y: 20 });
    assert!(apply(&mut world, P0, &garrison(vec![edge], tower)));
    assert_eq!(garrison_list(&world, tower), vec![edge]);

    let tiles = [
        (19, 20),
        (20, 20),
        (21, 20),
        (20, 19),
        (21, 19),
        (19, 19),
        (20, 21),
    ];
    let crowd: Vec<EntityId> = tiles
        .into_iter()
        .map(|(x, y)| spawn_unit(&mut world, "settler", P0, Tile { x, y }))
        .collect();
    assert!(apply(&mut world, P0, &garrison(crowd.clone(), tower)));
    let list = garrison_list(&world, tower);
    assert_eq!(list.len(), 5, "watchtower holds five");
    assert_eq!(list[0], edge);
    assert_eq!(list[1..], crowd[..4]);
    for &id in &crowd[4..] {
        assert_eq!(unit(&world, id).garrisoned, None);
    }
    for &id in &list {
        assert_eq!(unit(&world, id).garrisoned, Some(tower));
    }
}

#[test]
fn garrison_rejects_rams_foreign_or_unit_targets_and_unusable_buildings() {
    let mut world = World::new(3);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 5, y: 5 });
    let ram = spawn_unit(&mut world, "ram", P0, Tile { x: 6, y: 9 });
    let settler = spawn_unit(&mut world, "settler", P0, Tile { x: 7, y: 9 });
    assert!(!apply(&mut world, P0, &garrison(vec![ram], hall)));
    assert!(
        garrison_list(&world, hall).is_empty(),
        "a Ram cannot garrison"
    );
    assert!(apply(
        &mut world,
        P0,
        &garrison(vec![ram, settler, settler], hall)
    ));
    assert_eq!(garrison_list(&world, hall), vec![settler]);

    let enemy_hall = spawn_building(&mut world, "hall", P1, Tile { x: 20, y: 20 });
    let outsider = spawn_unit(&mut world, "settler", P0, Tile { x: 21, y: 24 });
    assert!(!apply(
        &mut world,
        P0,
        &garrison(vec![outsider], enemy_hall)
    ));
    assert_eq!(unit(&world, outsider).garrisoned, None, "foreign target");
    assert!(
        !apply(&mut world, P0, &garrison(vec![outsider], ram)),
        "unit target"
    );
    let enemy_unit = spawn_unit(&mut world, "settler", P1, Tile { x: 8, y: 9 });
    assert!(!apply(&mut world, P0, &garrison(vec![enemy_unit], hall)));
    let missing = EntityId {
        index: 900,
        generation: 1,
    };
    assert!(!apply(&mut world, P0, &garrison(vec![outsider], missing)));

    let site = spawn_building(&mut world, "hall", P0, Tile { x: 40, y: 40 });
    let state = world
        .entities
        .get_mut(site)
        .unwrap()
        .building
        .as_mut()
        .unwrap();
    state.build_ticks_left = 5;
    let builder = spawn_unit(&mut world, "settler", P0, Tile { x: 42, y: 44 });
    assert!(
        !apply(&mut world, P0, &garrison(vec![builder], site)),
        "incomplete"
    );
    let cottage = spawn_building(&mut world, "cottage", P0, Tile { x: 30, y: 30 });
    let neighbour = spawn_unit(&mut world, "settler", P0, Tile { x: 31, y: 32 });
    assert!(
        !apply(&mut world, P0, &garrison(vec![neighbour], cottage)),
        "garrison 0"
    );
}

#[test]
fn town_bell_rings_civilians_in_and_returns_them_to_work() {
    let mut world = World::new(4);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 10, y: 10 });
    let tree = spawn_tree(&mut world, Tile { x: 14, y: 10 });
    let gatherer_a = spawn_unit(&mut world, "settler", P0, Tile { x: 14, y: 11 });
    let gatherer_b = spawn_unit(&mut world, "settler", P0, Tile { x: 15, y: 11 });
    let idle = spawn_unit(&mut world, "settler", P0, Tile { x: 14, y: 12 });
    let levy = spawn_unit(&mut world, "levy", P0, Tile { x: 15, y: 12 });
    let far = spawn_unit(&mut world, "settler", P0, Tile { x: 26, y: 10 });
    let mover = spawn_unit(&mut world, "settler", P0, Tile { x: 14, y: 13 });
    let gatherers = [gatherer_a, gatherer_b];
    assert!(apply(&mut world, P0, &gather(gatherers.to_vec(), tree)));
    let move_to = Pos::new(3000, 3000);
    assert!(apply(&mut world, P0, &move_cmd(vec![mover], move_to)));
    let before = unit(&world, gatherer_a).gather.clone();
    assert!(before.as_ref().is_some_and(|state| state.target == tree));

    assert!(apply(&mut world, P0, &town_bell(hall, true)));
    assert_eq!(
        garrison_list(&world, hall),
        vec![gatherer_a, gatherer_b, idle]
    );
    for id in gatherers {
        let state = unit(&world, id);
        assert_eq!(state.garrisoned, Some(hall));
        assert_eq!(state.order, Order::Idle);
        assert_eq!(state.saved_order, Some(Order::Gather { target: tree }));
        assert_eq!(state.gather, before, "gather state preserved inside");
    }
    let idle_state = unit(&world, idle);
    assert_eq!(idle_state.garrisoned, Some(hall));
    assert_eq!(idle_state.saved_order, Some(Order::Idle));
    assert_eq!(idle_state.gather, None);
    for id in [levy, far, mover] {
        assert_eq!(unit(&world, id).garrisoned, None, "ineligible for bell");
    }
    assert_eq!(unit(&world, mover).order, Order::Move { to: move_to });

    assert!(apply(&mut world, P0, &town_bell(hall, false)));
    assert!(garrison_list(&world, hall).is_empty());
    for id in gatherers {
        let entity = world.entities.get(id).unwrap();
        let state = entity.unit.as_ref().unwrap();
        assert_eq!(state.garrisoned, None);
        assert_eq!(state.order, Order::Gather { target: tree });
        assert_eq!(state.saved_order, None);
        assert_eq!(state.gather, before, "gather resumes on unring");
        assert!(!state.moving);
        assert_eq!(state.dest, entity.pos);
    }
    let idle_state = unit(&world, idle);
    assert_eq!(idle_state.order, Order::Idle);
    assert_eq!(idle_state.garrisoned, None);
    assert_eq!(idle_state.gather, None);
    assert!(!apply(&mut world, P0, &town_bell(hall, false)));
}

#[test]
fn ungarrison_ejects_all_and_restores_previous_orders() {
    let mut world = World::new(5);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 20, y: 20 });
    let spawn_point = world.spawn_point_for(hall).unwrap();
    let tree = spawn_tree(&mut world, Tile { x: 24, y: 20 });
    let gatherer = spawn_unit(&mut world, "settler", P0, Tile { x: 21, y: 24 });
    let mover = spawn_unit(&mut world, "settler", P0, Tile { x: 22, y: 24 });
    let idler = spawn_unit(&mut world, "settler", P0, Tile { x: 23, y: 24 });
    assert!(apply(&mut world, P0, &gather(vec![gatherer], tree)));
    let move_to = Pos::new(5000, 6000);
    assert!(apply(&mut world, P0, &move_cmd(vec![mover], move_to)));
    let gather_state = unit(&world, gatherer).gather.clone();
    assert!(gather_state.is_some());
    assert!(apply(
        &mut world,
        P0,
        &garrison(vec![gatherer, mover, idler], hall)
    ));
    assert_eq!(garrison_list(&world, hall), vec![gatherer, mover, idler]);
    assert!(!apply(&mut world, P1, &ungarrison(hall)));
    assert_eq!(garrison_list(&world, hall).len(), 3);

    assert!(apply(&mut world, P0, &ungarrison(hall)));
    assert!(garrison_list(&world, hall).is_empty());
    for (slot, id) in [gatherer, mover, idler].into_iter().enumerate() {
        let expected = Pos::new(spawn_point.x + (slot as i32 - 1) * 300, spawn_point.y);
        assert_eq!(pos(&world, id), expected, "deterministic spawn spread");
    }
    let restored = unit(&world, gatherer);
    assert_eq!(restored.order, Order::Gather { target: tree });
    assert_eq!(restored.gather, gather_state);
    assert_eq!(restored.garrisoned, None);
    assert_eq!(restored.saved_order, None);
    assert!(!restored.moving);
    assert_eq!(restored.route, Route::None);
    assert!(restored.path.is_empty());
    assert_eq!(restored.target, None);
    assert_eq!(restored.wait_ticks, 0);
    assert_eq!(restored.repaths, 0);
    let moved = unit(&world, mover);
    assert_eq!(moved.order, Order::Move { to: move_to });
    assert_eq!(moved.gather, None);
    let idle = unit(&world, idler);
    assert_eq!(idle.order, Order::Idle);
    assert_eq!(idle.gather, None);
    assert_eq!(idle.saved_order, None);
    assert!(!apply(&mut world, P0, &ungarrison(hall)));
    assert!(!apply(&mut world, P0, &ungarrison(idler)));
}

#[test]
fn dead_hall_ejects_its_garrison_before_removal() {
    let mut world = World::new(6);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 10, y: 10 });
    let spawn_point = world.spawn_point_for(hall).unwrap();
    let units: Vec<EntityId> = [(11, 15), (12, 15), (13, 15)]
        .into_iter()
        .map(|(x, y)| spawn_unit(&mut world, "settler", P0, Tile { x, y }))
        .collect();
    let move_to = Pos::new(3000, 3000);
    // Individual orders keep one exact move order (M19 group moves spread slots).
    for &id in &units {
        assert!(apply(&mut world, P0, &move_cmd(vec![id], move_to)));
    }
    assert!(apply(&mut world, P0, &garrison(units.clone(), hall)));
    for &id in &units {
        assert_eq!(
            unit(&world, id).saved_order,
            Some(Order::Move { to: move_to })
        );
    }
    world.entities.get_mut(hall).unwrap().hp = 0;
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert!(world.entities.get(hall).is_none(), "the hall is removed");
    let died_units = events
        .iter()
        .filter(|event| matches!(event, SimEvent::Died { id } if units.contains(id)))
        .count();
    assert_eq!(died_units, 0, "the garrison survives");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SimEvent::Died { id } if *id == hall))
    );
    for (slot, &id) in units.iter().enumerate() {
        let entity = world.entities.get(id).unwrap();
        let state = entity.unit.as_ref().unwrap();
        assert_eq!(state.garrisoned, None);
        assert_eq!(state.saved_order, None);
        assert_eq!(state.order, Order::Move { to: move_to });
        assert!(!state.moving);
        assert_eq!(state.route, Route::None);
        assert!(state.path.is_empty());
        assert_eq!(state.target, None);
        assert_eq!(state.dest, entity.pos);
        let expected = Pos::new(spawn_point.x + (slot as i32 - 1) * 300, spawn_point.y);
        assert_eq!(entity.pos, expected);
    }
}
