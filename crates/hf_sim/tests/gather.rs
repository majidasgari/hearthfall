//! Phase 07 gather/drop-off/field integration tests.

use hf_sim::systems::gather::{CARRY_CAP, NODE_REACH_TILES};
use hf_sim::{
    Command, EntityId, GatherPhase, GatherState, Order, PlayerId, Pos, Resource, Route, SimEvent,
    Tile, UnitState, World,
};

fn settler(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, PlayerId(0), Pos::tile_center(tile))
        .expect("settler spawns")
}

fn bush(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.node_key("berry_bush").expect("bush def");
    world.spawn_resource(def, tile).expect("bush spawns")
}

fn place(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, PlayerId(0), tile)
        .expect("building spawns")
}

fn gather(units: Vec<EntityId>, target: EntityId) -> (PlayerId, Command) {
    (
        PlayerId(0),
        Command::Gather {
            units,
            target,
            queue: false,
        },
    )
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state")
}

fn pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is alive").pos
}

fn phase(world: &World, id: EntityId) -> Option<GatherPhase> {
    unit(world, id).gather.as_ref().map(|g| g.phase)
}

fn carrying(world: &World, id: EntityId) -> i64 {
    unit(world, id).gather.as_ref().map_or(-1, |g| g.carrying)
}

fn stock(world: &World, res: Resource) -> i64 {
    world.players[0].resources[res.index()]
}

fn remaining(world: &World, id: EntityId) -> i64 {
    world
        .entities
        .get(id)
        .expect("node is alive")
        .resource
        .as_ref()
        .expect("resource state")
        .remaining
}

fn set_remaining(world: &mut World, id: EntityId, value: i64) {
    world
        .entities
        .get_mut(id)
        .expect("node is alive")
        .resource
        .as_mut()
        .expect("resource state")
        .remaining = value;
}

fn assert_idle(world: &World, id: EntityId) {
    let u = unit(world, id);
    assert_eq!(u.order, Order::Idle);
    assert!(u.gather.is_none());
    assert!(!u.moving);
}

fn assert_gather(world: &World, id: EntityId, target: EntityId) {
    let u = unit(world, id);
    assert_eq!(u.order, Order::Gather { target });
    assert_eq!(u.gather.as_ref().expect("gather state").target, target);
}

/// Puts a unit in `Working` with a full load so the next tick only runs the
/// carry check.
fn force_full_load(world: &mut World, unit_id: EntityId, target: EntityId) {
    let target_pos = pos(world, target);
    let u = world
        .entities
        .get_mut(unit_id)
        .expect("unit is alive")
        .unit
        .as_mut()
        .expect("unit state");
    u.order = Order::Gather { target };
    u.dest = target_pos;
    u.moving = false;
    u.route = Route::None;
    u.path.clear();
    u.gather = Some(GatherState {
        target,
        carrying: CARRY_CAP,
        res: Resource::Food,
        phase: GatherPhase::Working,
    });
}

#[test]
fn load_fills_in_625_working_ticks_then_deposits_10_000_food() {
    let mut world = World::new(1);
    let s = settler(&mut world, Tile { x: 10, y: 10 });
    let target = bush(&mut world, Tile { x: 11, y: 10 });
    place(&mut world, "granary", Tile { x: 11, y: 11 });
    assert_eq!(
        pos(&world, s).chebyshev_tiles(pos(&world, target)),
        NODE_REACH_TILES
    );
    let node_pos = pos(&world, target);
    let mut events = Vec::new();
    world.step(&[gather(vec![s], target)], &mut events);
    // Arriving at the node transitions ToNode -> Working without gathering.
    assert_eq!(phase(&world, s), Some(GatherPhase::Working));
    assert_eq!(carrying(&world, s), 0);
    let mut working_ticks = 0;
    while phase(&world, s) == Some(GatherPhase::Working) {
        working_ticks += 1;
        world.step(&[], &mut events);
        assert!(
            working_ticks <= 1_000,
            "bush must fill in 625 working ticks"
        );
    }
    assert_eq!(working_ticks, 625);
    assert_eq!(carrying(&world, s), CARRY_CAP);
    assert_eq!(phase(&world, s), Some(GatherPhase::ToDropoff));
    assert_eq!(remaining(&world, target), 130_000 - CARRY_CAP);
    assert_gather(&world, s, target);
    let mut extra = 0;
    while phase(&world, s) != Some(GatherPhase::BackToNode) {
        world.step(&[], &mut events);
        extra += 1;
        assert!(extra <= 5, "the granary is next to the settler");
    }
    assert_eq!(stock(&world, Resource::Food), 210_000);
    assert_eq!(carrying(&world, s), 0);
    assert_eq!(phase(&world, s), Some(GatherPhase::BackToNode));
    assert_gather(&world, s, target);
    assert_eq!(unit(&world, s).dest, node_pos);
    assert!(unit(&world, s).moving);
    assert_eq!(remaining(&world, target), 130_000 - CARRY_CAP);
}

#[test]
fn depleted_bush_retargets_nearest_same_key_bush_within_eight_tiles() {
    let mut world = World::new(2);
    let s = settler(&mut world, Tile { x: 20, y: 20 });
    let first = bush(&mut world, Tile { x: 21, y: 20 });
    let second = bush(&mut world, Tile { x: 18, y: 20 });
    place(&mut world, "granary", Tile { x: 21, y: 21 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], first)], &mut events);
    let mut ticks = 0;
    while world.entities.contains(first) {
        world.step(&[], &mut events);
        ticks += 1;
        assert!(ticks <= 9_000, "130_000 thousandths takes 13 full loads");
    }
    assert!(events.contains(&SimEvent::Died { id: first }));
    assert_gather(&world, s, second);
    assert_eq!(carrying(&world, s), CARRY_CAP);
    // The last load fills on the tick the bush empties, so the carry check turns
    // the retargeted ToNode into a trip to the granary.
    assert_eq!(phase(&world, s), Some(GatherPhase::ToDropoff));
}

#[test]
fn short_bush_depletion_retargets_to_to_node_below_carry_cap() {
    let mut world = World::new(3);
    let s = settler(&mut world, Tile { x: 20, y: 20 });
    let first = bush(&mut world, Tile { x: 21, y: 20 });
    let second = bush(&mut world, Tile { x: 18, y: 20 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], first)], &mut events);
    assert_eq!(phase(&world, s), Some(GatherPhase::Working));
    set_remaining(&mut world, first, 16);
    world.step(&[], &mut events);
    assert!(!world.entities.contains(first));
    assert!(events.contains(&SimEvent::Died { id: first }));
    assert_gather(&world, s, second);
    assert_eq!(phase(&world, s), Some(GatherPhase::ToNode));
    assert_eq!(carrying(&world, s), 16);
    let u = unit(&world, s);
    assert!(!u.moving);
    assert_eq!(u.route, Route::None);
    assert!(u.path.is_empty());
}

#[test]
fn depleted_bush_without_replacement_goes_idle() {
    let mut world = World::new(4);
    let s = settler(&mut world, Tile { x: 20, y: 20 });
    let target = bush(&mut world, Tile { x: 21, y: 20 });
    place(&mut world, "granary", Tile { x: 21, y: 21 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], target)], &mut events);
    let mut ticks = 0;
    while world.entities.contains(target) {
        world.step(&[], &mut events);
        ticks += 1;
        assert!(ticks <= 9_000);
    }
    assert_idle(&world, s);
    assert!(events.contains(&SimEvent::Died { id: target }));

    // The only other bush is more than eight tiles away from the settler.
    let mut world = World::new(5);
    let s = settler(&mut world, Tile { x: 20, y: 20 });
    let first = bush(&mut world, Tile { x: 21, y: 20 });
    let far = bush(&mut world, Tile { x: 31, y: 20 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], first)], &mut events);
    set_remaining(&mut world, first, 16);
    world.step(&[], &mut events);
    assert!(!world.entities.contains(first));
    assert!(world.entities.contains(far));
    assert_idle(&world, s);
}

#[test]
fn dropoff_choice_filters_resource_and_uses_footprint_distance() {
    // Sawpit is nearer than the granary and the hall, but only accepts timber.
    let mut world = World::new(6);
    let s = settler(&mut world, Tile { x: 10, y: 10 });
    let target = bush(&mut world, Tile { x: 11, y: 10 });
    place(&mut world, "sawpit", Tile { x: 10, y: 11 });
    let granary = place(&mut world, "granary", Tile { x: 14, y: 10 });
    let hall = place(&mut world, "hall", Tile { x: 20, y: 10 });
    force_full_load(&mut world, s, target);
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(phase(&world, s), Some(GatherPhase::ToDropoff));
    assert_eq!(unit(&world, s).dest, pos(&world, granary));
    assert_ne!(unit(&world, s).dest, pos(&world, hall));
    assert!(unit(&world, s).moving);

    // With only a timber drop-off the food gatherer gives up.
    let mut world = World::new(7);
    let s = settler(&mut world, Tile { x: 10, y: 10 });
    let target = bush(&mut world, Tile { x: 11, y: 10 });
    place(&mut world, "sawpit", Tile { x: 10, y: 11 });
    force_full_load(&mut world, s, target);
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_idle(&world, s);

    // Two granaries: footprint distance picks `near`, centre distance would pick
    // `far` (its centre is closer to the settler).
    let mut world = World::new(8);
    let s = settler(&mut world, Tile { x: 10, y: 10 });
    let target = bush(&mut world, Tile { x: 11, y: 10 });
    let near = place(&mut world, "granary", Tile { x: 5, y: 6 });
    let far = place(&mut world, "granary", Tile { x: 9, y: 15 });
    force_full_load(&mut world, s, target);
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(phase(&world, s), Some(GatherPhase::ToDropoff));
    assert_eq!(unit(&world, s).dest, pos(&world, near));
    assert_ne!(unit(&world, s).dest, pos(&world, far));
}

#[test]
fn field_accepts_only_one_gatherer() {
    let mut world = World::new(9);
    let field = place(&mut world, "field", Tile { x: 10, y: 10 });
    let a = settler(&mut world, Tile { x: 12, y: 12 });
    let b = settler(&mut world, Tile { x: 11, y: 12 });
    let mut events = Vec::new();
    world.step(&[gather(vec![a, b], field)], &mut events);
    assert_gather(&world, a, field);
    assert_idle(&world, b);
    // A later command for the second settler is ignored as well.
    world.step(&[gather(vec![b], field)], &mut events);
    assert_gather(&world, a, field);
    assert_idle(&world, b);
}

#[test]
fn field_yields_200_food_to_owner_and_auto_reseeds_for_70_000_timber() {
    let mut world = World::new(10);
    let field = place(&mut world, "field", Tile { x: 10, y: 10 });
    {
        let resource = world
            .entities
            .get(field)
            .unwrap()
            .resource
            .as_ref()
            .unwrap();
        assert_eq!((resource.remaining, resource.max), (200_000, 200_000));
    }
    let s = settler(&mut world, Tile { x: 12, y: 12 });
    place(&mut world, "granary", Tile { x: 13, y: 10 });
    let mut events = Vec::new();
    let mut deposits = 0;
    let mut last_food = stock(&world, Resource::Food);
    let mut last_timber = stock(&world, Resource::Timber);
    let mut reseed_seen = false;
    world.step(&[gather(vec![s], field)], &mut events);
    let mut ticks = 0;
    while stock(&world, Resource::Food) < 400_000 {
        world.step(&[], &mut events);
        ticks += 1;
        assert!(ticks <= 12_000, "200 food fits in fewer than 12k ticks");
        let food = stock(&world, Resource::Food);
        if food != last_food {
            assert_eq!(food - last_food, CARRY_CAP);
            deposits += 1;
            last_food = food;
        }
        assert_eq!(unit(&world, s).order, Order::Gather { target: field });
        if stock(&world, Resource::Timber) != last_timber {
            assert_eq!(last_timber - stock(&world, Resource::Timber), 70_000);
            reseed_seen = true;
            last_timber = stock(&world, Resource::Timber);
            assert_eq!(remaining(&world, field), 200_000);
            assert_eq!(phase(&world, s), Some(GatherPhase::ToDropoff));
        }
    }
    assert!(reseed_seen);
    assert_eq!(deposits, 20);
    assert_eq!(stock(&world, Resource::Food), 400_000);
    assert_eq!(stock(&world, Resource::Timber), 130_000);
    let resource = world
        .entities
        .get(field)
        .unwrap()
        .resource
        .as_ref()
        .unwrap();
    assert_eq!((resource.remaining, resource.max), (200_000, 200_000));
    assert_eq!(carrying(&world, s), 0);
    assert_eq!(phase(&world, s), Some(GatherPhase::BackToNode));
    assert_gather(&world, s, field);
}

#[test]
fn field_reseed_cost_and_low_timber_depletion() {
    let mut world = World::new(11);
    let field = place(&mut world, "field", Tile { x: 10, y: 10 });
    set_remaining(&mut world, field, 1);
    let s = settler(&mut world, Tile { x: 12, y: 12 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], field)], &mut events);
    assert_eq!(phase(&world, s), Some(GatherPhase::Working));
    world.step(&[], &mut events);
    assert_eq!(remaining(&world, field), 200_000);
    assert_eq!(stock(&world, Resource::Timber), 130_000);
    assert_eq!(stock(&world, Resource::Food), 200_000);
    assert_eq!(phase(&world, s), Some(GatherPhase::Working));
    assert_eq!(carrying(&world, s), 1);
    assert_gather(&world, s, field);
    world.step(&[], &mut events);
    assert_eq!(carrying(&world, s), 19);
    assert_eq!(remaining(&world, field), 200_000 - 18);

    let mut world = World::new(12);
    let field = place(&mut world, "field", Tile { x: 10, y: 10 });
    set_remaining(&mut world, field, 1);
    world.players[0].resources[Resource::Timber.index()] = 69_999;
    let s = settler(&mut world, Tile { x: 12, y: 12 });
    let mut events = Vec::new();
    world.step(&[gather(vec![s], field)], &mut events);
    world.step(&[], &mut events);
    assert_idle(&world, s);
    assert_eq!(stock(&world, Resource::Timber), 69_999);
    assert_eq!(remaining(&world, field), 0);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == field))
    );
}
