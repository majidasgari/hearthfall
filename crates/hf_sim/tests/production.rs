//! Integration tests for training queues and rally points (phase 08, task 7.3).

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};
use hf_sim::{
    Command, GatherPhase, Order, Route, SimEvent, Target, UnitState, World, apply_command,
};

fn complete_hall(world: &mut World) -> EntityId {
    let def = world.data.building_key("hall").expect("hall def");
    world
        .spawn_building(def, PlayerId(0), Tile { x: 10, y: 10 })
        .expect("hall spawns")
}

fn settler_def(world: &World) -> DefId {
    world.data.unit_key("settler").expect("settler def")
}

fn spawn_settler(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
    let def = settler_def(world);
    world.spawn_unit(def, owner, pos).expect("settler spawns")
}

fn owned_unit_ids(world: &World, owner: PlayerId) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner && entity.unit.is_some() && entity.resource.is_none()
        })
        .map(|entity| entity.id)
        .collect()
}

fn only_unit(world: &World, owner: PlayerId) -> EntityId {
    let units = owned_unit_ids(world, owner);
    assert_eq!(units.len(), 1, "expected exactly one owned unit");
    units[0]
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("unit entity is live")
        .unit
        .clone()
        .expect("unit state exists")
}

fn building_queue(world: &World, building: EntityId) -> (usize, Vec<u32>) {
    let state = world
        .entities
        .get(building)
        .expect("building is live")
        .building
        .clone()
        .expect("building state exists");
    (
        state.queue.len(),
        state.queue.iter().map(|item| item.ticks_left).collect(),
    )
}

fn food(world: &World, player: PlayerId) -> i64 {
    world.player(player).expect("player exists").resources[Resource::Food.index()]
}

fn issue(world: &mut World, issuer: PlayerId, command: &Command) -> bool {
    let mut events = Vec::new();
    apply_command(world, issuer, command, &mut events)
}

fn queue_train(world: &mut World, hall: EntityId, def: DefId, count: u16) -> bool {
    issue(
        world,
        PlayerId(0),
        &Command::Train {
            building: hall,
            def,
            count,
        },
    )
}

fn cancel(world: &mut World, building: EntityId, slot: u16) -> bool {
    issue(world, PlayerId(0), &Command::CancelQueue { building, slot })
}

fn set_rally(world: &mut World, building: EntityId, target: Target) -> bool {
    issue(world, PlayerId(0), &Command::SetRally { building, target })
}

#[test]
fn a_queue_of_two_settlers_trains_them_back_to_back() {
    let mut world = World::new(21);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    let spawn_pos = Pos::tile_center(Tile { x: 12, y: 14 });
    let mut events = Vec::new();

    assert!(queue_train(&mut world, hall, settler, 2));
    assert!(events.is_empty(), "queuing emits no events");
    assert_eq!(building_queue(&world, hall), (2, vec![440, 440]));
    assert_eq!(food(&world, PlayerId(0)), 100_000);

    for _ in 0..439 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 439);
    assert!(owned_unit_ids(&world, PlayerId(0)).is_empty());
    assert_eq!(building_queue(&world, hall), (2, vec![1, 440]));
    assert!(events.is_empty());

    world.step(&[], &mut events);
    assert_eq!(world.tick, 440);
    assert_eq!(owned_unit_ids(&world, PlayerId(0)).len(), 1);
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    let trained = only_unit(&world, PlayerId(0));
    let entity = world.entities.get(trained).expect("trained unit is live");
    assert_eq!(entity.owner, PlayerId(0));
    assert_eq!(entity.pos, spawn_pos);
    let unit = unit_of(&world, trained);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.dest, spawn_pos);
    assert!(!unit.moving);
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert!(unit.gather.is_none());
    assert_eq!(unit.wait_ticks, 0);
    assert_eq!(unit.repaths, 0);
    assert_eq!(
        events,
        vec![SimEvent::Trained {
            player: PlayerId(0),
            def: settler
        }]
    );

    // The second item starts from its full time on the tick after the first spawn.
    events.clear();
    for _ in 0..439 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 879);
    assert_eq!(owned_unit_ids(&world, PlayerId(0)).len(), 1);
    assert_eq!(building_queue(&world, hall), (1, vec![1]));
    assert!(events.is_empty());

    world.step(&[], &mut events);
    assert_eq!(world.tick, 880);
    assert_eq!(owned_unit_ids(&world, PlayerId(0)).len(), 2);
    assert_eq!(building_queue(&world, hall), (0, Vec::new()));
    assert_eq!(
        events,
        vec![SimEvent::Trained {
            player: PlayerId(0),
            def: settler
        }]
    );
}

#[test]
fn train_is_rejected_when_pop_used_reaches_pop_cap() {
    let mut world = World::new(22);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    for x in 0..5 {
        spawn_settler(&mut world, PlayerId(0), Pos::tile_center(Tile { x, y: 30 }));
    }
    assert_eq!(world.pop_used(PlayerId(0)), 5);
    assert_eq!(world.pop_cap(PlayerId(0)), 5);
    let before = food(&world, PlayerId(0));

    assert!(!queue_train(&mut world, hall, settler, 1));
    assert_eq!(building_queue(&world, hall), (0, Vec::new()));
    assert_eq!(food(&world, PlayerId(0)), before);
}

#[test]
fn queued_units_reserve_population() {
    let mut world = World::new(23);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    for x in 0..4 {
        spawn_settler(&mut world, PlayerId(0), Pos::tile_center(Tile { x, y: 30 }));
    }
    assert_eq!(world.pop_used(PlayerId(0)), 4);
    assert_eq!(world.pop_cap(PlayerId(0)), 5);

    // One of the two requested units fits under the cap; the other is dropped.
    assert!(queue_train(&mut world, hall, settler, 2));
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    assert_eq!(food(&world, PlayerId(0)), 150_000);

    // The queued settler reserves the last point of population.
    let before = food(&world, PlayerId(0));
    assert!(!queue_train(&mut world, hall, settler, 1));
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    assert_eq!(food(&world, PlayerId(0)), before);
}

#[test]
fn cancel_queue_refunds_and_a_second_cancel_fails() {
    let mut world = World::new(24);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);

    assert!(queue_train(&mut world, hall, settler, 1));
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    assert_eq!(food(&world, PlayerId(0)), 150_000);

    assert!(cancel(&mut world, hall, 0));
    assert_eq!(building_queue(&world, hall), (0, Vec::new()));
    assert_eq!(food(&world, PlayerId(0)), 200_000);

    assert!(!cancel(&mut world, hall, 0));
    assert_eq!(building_queue(&world, hall), (0, Vec::new()));
    assert_eq!(food(&world, PlayerId(0)), 200_000);

    // With two items, slot 1 refunds only the second one; the front keeps its time.
    assert!(queue_train(&mut world, hall, settler, 2));
    assert_eq!(building_queue(&world, hall), (2, vec![440, 440]));
    assert_eq!(food(&world, PlayerId(0)), 100_000);
    assert!(cancel(&mut world, hall, 1));
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    assert_eq!(food(&world, PlayerId(0)), 150_000);
    assert!(!cancel(&mut world, hall, 1));
    assert_eq!(building_queue(&world, hall), (1, vec![440]));
    assert_eq!(food(&world, PlayerId(0)), 150_000);
}

#[test]
fn rally_at_a_position_orders_the_new_unit_to_move() {
    let mut world = World::new(25);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    let rally = Pos::new(30_000, 18_000);

    assert!(set_rally(&mut world, hall, Target::Pos(rally)));
    assert!(queue_train(&mut world, hall, settler, 1));
    let mut events = Vec::new();
    for _ in 0..440 {
        world.step(&[], &mut events);
    }

    let unit = only_unit(&world, PlayerId(0));
    let state = unit_of(&world, unit);
    assert_eq!(state.order, Order::Move { to: rally });
    assert_eq!(state.dest, rally);
    assert!(state.moving);
    assert_eq!(state.route, Route::None);
    assert!(state.path.is_empty());
    assert!(state.gather.is_none());
    assert_eq!(state.wait_ticks, 0);
    assert_eq!(state.repaths, 0);
    assert_eq!(
        events,
        vec![SimEvent::Trained {
            player: PlayerId(0),
            def: settler
        }]
    );
}

#[test]
fn rally_at_a_resource_node_orders_the_new_unit_to_gather() {
    let mut world = World::new(26);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    let tree_def = world.data.node_key("tree").expect("tree def");
    let tree = world
        .spawn_resource(tree_def, Tile { x: 20, y: 20 })
        .expect("tree spawns");
    let tree_pos = world.entities.get(tree).expect("tree is live").pos;

    assert!(set_rally(&mut world, hall, Target::Entity(tree)));
    assert!(queue_train(&mut world, hall, settler, 1));
    let mut events = Vec::new();
    for _ in 0..440 {
        world.step(&[], &mut events);
    }

    let unit = only_unit(&world, PlayerId(0));
    let state = unit_of(&world, unit);
    assert_eq!(state.order, Order::Gather { target: tree });
    let gather = state.gather.as_ref().expect("rally set a gather cycle");
    assert_eq!(gather.target, tree);
    assert_eq!(gather.phase, GatherPhase::ToNode);
    assert_eq!(gather.res, Resource::Timber);
    assert_eq!(gather.carrying, 0);
    assert_eq!(state.dest, tree_pos);
    assert!(state.moving);
    assert_eq!(state.route, Route::None);
    assert!(state.path.is_empty());
    assert_eq!(state.wait_ticks, 0);
    assert_eq!(state.repaths, 0);
    assert_eq!(
        events,
        vec![SimEvent::Trained {
            player: PlayerId(0),
            def: settler
        }]
    );
}

#[test]
fn rally_at_an_entity_without_a_resource_orders_a_move() {
    let mut world = World::new(27);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    let hall_pos = world.entities.get(hall).expect("hall is live").pos;

    assert!(set_rally(&mut world, hall, Target::Entity(hall)));
    assert!(queue_train(&mut world, hall, settler, 1));
    let mut events = Vec::new();
    for _ in 0..440 {
        world.step(&[], &mut events);
    }

    let unit = only_unit(&world, PlayerId(0));
    let state = unit_of(&world, unit);
    assert_eq!(state.order, Order::Move { to: hall_pos });
    assert_eq!(state.dest, hall_pos);
    assert!(state.moving);
    assert_eq!(state.route, Route::None);
    assert!(state.path.is_empty());
    assert!(state.gather.is_none());
    assert_eq!(state.wait_ticks, 0);
    assert_eq!(state.repaths, 0);
}

#[test]
fn rally_at_a_missing_entity_leaves_the_new_unit_idle() {
    let mut world = World::new(28);
    let hall = complete_hall(&mut world);
    let settler = settler_def(&world);
    let spawn_pos = Pos::tile_center(Tile { x: 12, y: 14 });
    let missing = EntityId {
        index: 999,
        generation: 1,
    };

    assert!(set_rally(&mut world, hall, Target::Entity(missing)));
    assert!(queue_train(&mut world, hall, settler, 1));
    let mut events = Vec::new();
    for _ in 0..440 {
        world.step(&[], &mut events);
    }

    let unit = only_unit(&world, PlayerId(0));
    let entity = world.entities.get(unit).expect("unit is live");
    assert_eq!(entity.pos, spawn_pos);
    let state = unit_of(&world, unit);
    assert_eq!(state.order, Order::Idle);
    assert_eq!(state.dest, spawn_pos);
    assert!(!state.moving);
    assert_eq!(state.route, Route::None);
    assert!(state.path.is_empty());
    assert!(state.gather.is_none());
    assert_eq!(state.wait_ticks, 0);
    assert_eq!(state.repaths, 0);
}
