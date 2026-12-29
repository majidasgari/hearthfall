//! Auto-target priority and tie-breaking tests for `systems::target::run`
//! (phase 10, task 9.3). Candidate units are given explicit orders so only the
//! unit under test runs acquisition; `systems::target::run` must leave those
//! candidates' orders and targets alone.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::systems::target;
use hf_sim::{Order, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
/// Stand-in for the acquiring unit's position in these tests.
const START: Pos = Pos::new(500, 500);

fn spawn(world: &mut World, owner: PlayerId, key: &str, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn spawn_building(world: &mut World, owner: PlayerId, key: &str, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

fn unit_mut(world: &mut World, id: EntityId) -> &mut hf_sim::UnitState {
    world
        .entities
        .get_mut(id)
        .expect("entity is live")
        .unit
        .as_mut()
        .expect("unit state exists")
}

fn unit_of(world: &World, id: EntityId) -> hf_sim::UnitState {
    world
        .entities
        .get(id)
        .expect("entity is live")
        .unit
        .clone()
        .expect("unit state exists")
}

fn kill(world: &mut World, id: EntityId) {
    world.entities.get_mut(id).expect("entity is live").hp = 0;
}

/// Side-lines a candidate with an explicit order and no target, so it is still a
/// valid target but does not itself acquire during later runs.
fn sidelined(world: &mut World, id: EntityId) {
    let unit = unit_mut(world, id);
    unit.order = Order::Move { to: Pos::new(0, 0) };
    unit.target = None;
}

#[test]
fn auto_target_prefers_priority_classes_without_falling_back() {
    let mut world = World::new(9301);
    let me = spawn(&mut world, P0, "levy", START);
    // Sight of a levy is 5 tiles = 5000 units. Every candidate is in sight.
    let attacker = spawn(&mut world, P1, "levy", Pos::new(4400, 500)); // class 1, far
    let military = spawn(&mut world, P1, "levy", Pos::new(2500, 500)); // class 2
    let civilian = spawn(&mut world, P1, "settler", Pos::new(1200, 500)); // class 3, nearest
    let building = spawn_building(&mut world, P1, "palisade", Tile { x: 5, y: 0 }); // class 4
    {
        let unit = unit_mut(&mut world, attacker);
        unit.order = Order::Attack { target: me };
        unit.target = Some(me);
    }
    sidelined(&mut world, military);
    sidelined(&mut world, civilian);

    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(attacker),
        "class 1 wins even though it is farther than class 2 and 3"
    );

    kill(&mut world, attacker);
    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(military),
        "class 2 wins over the nearer class 3 and the building"
    );

    kill(&mut world, military);
    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(civilian),
        "class 3 wins over the building"
    );

    kill(&mut world, civilian);
    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(building),
        "the building is the last class"
    );

    kill(&mut world, building);
    target::run(&mut world);
    let unit = unit_of(&world, me);
    assert_eq!(unit.target, None);
    assert!(!unit.moving);
    assert_eq!(unit.order, Order::Idle);
}

#[test]
fn auto_target_ties_break_by_distance_then_entity_id() {
    let mut world = World::new(9302);
    let me = spawn(&mut world, P0, "levy", START);
    // Same class: nearest wins even when its EntityId is larger.
    let early_far = spawn(&mut world, P1, "levy", Pos::new(2600, 500)); // dist 2100
    let late_near = spawn(&mut world, P1, "levy", Pos::new(1600, 500)); // dist 1100
    sidelined(&mut world, early_far);
    sidelined(&mut world, late_near);
    target::run(&mut world);
    assert_eq!(unit_of(&world, me).target, Some(late_near));
    assert!(early_far < late_near);

    // Two equidistant candidates: the smaller EntityId wins.
    kill(&mut world, late_near);
    let tie_a = spawn(&mut world, P1, "levy", Pos::new(1600, 500)); // dist 1100, larger id
    let tie_b = spawn(&mut world, P1, "levy", Pos::new(500, 1600)); // dist 1100, larger id
    sidelined(&mut world, tie_a);
    sidelined(&mut world, tie_b);
    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(tie_a),
        "distance ties break by the smaller EntityId"
    );

    kill(&mut world, tie_a);
    target::run(&mut world);
    assert_eq!(
        unit_of(&world, me).target,
        Some(tie_b),
        "the other equidistant candidate is next (early_far is farther)"
    );
}
