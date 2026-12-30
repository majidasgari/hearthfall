use super::*;
use hf_core::{DefId, PlayerId};

use crate::apply::apply_command;
use crate::command::{Command, Stance};
use crate::entity::UnitState;

fn spawn_settler(world: &mut World, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, PlayerId(0), pos)
        .expect("settler spawns")
}

fn move_to(world: &mut World, id: EntityId, to: Pos) {
    let mut events = Vec::new();
    apply_command(
        world,
        PlayerId(0),
        &Command::Move {
            units: vec![id],
            to,
            queue: false,
        },
        &mut events,
    );
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("unit is live")
        .unit
        .clone()
        .expect("unit state exists")
}

#[test]
fn move_order_plans_a_path_and_follows_it() {
    let mut world = World::new(1);
    let id = spawn_settler(&mut world, Pos::new(500, 500));
    move_to(&mut world, id, Pos::new(3500, 500));
    let mut events = Vec::new();
    // First tick: plan queues and immediately resolves the path, then the unit
    // walks 45 units toward the first waypoint.
    world.step(&[], &mut events);
    world.step(&[], &mut events);
    let entity = world.entities.get(id).expect("live");
    assert_eq!(entity.pos, Pos::new(590, 500));
    let unit = unit_of(&world, id);
    assert_eq!(
        unit.order,
        Order::Move {
            to: Pos::new(3500, 500)
        }
    );
    assert_eq!(unit.route, Route::Path);
}

#[test]
fn arrival_at_dest_clears_the_move_order_and_route() {
    let mut world = World::new(2);
    let id = spawn_settler(&mut world, Pos::new(100, 100));
    move_to(&mut world, id, Pos::new(130, 130));
    world.step(&[], &mut Vec::new());
    let entity = world.entities.get(id).expect("live");
    assert_eq!(entity.pos, Pos::new(130, 130));
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.route, Route::None);
    assert!(!unit.moving);
    assert!(unit.path.is_empty());
    assert_eq!(unit.facing, 1);
}

#[test]
fn stop_clears_routing_state_and_keeps_stance_and_facing() {
    let mut world = World::new(3);
    let id = spawn_settler(&mut world, Pos::new(0, 0));
    move_to(&mut world, id, Pos::new(2000, 0));
    {
        let unit = world
            .entities
            .get_mut(id)
            .expect("live")
            .unit
            .as_mut()
            .expect("unit state");
        unit.facing = 3;
        unit.stance = Stance::HoldGround;
        unit.path = vec![Pos::new(500, 0)];
        unit.wait_ticks = 9;
        unit.repaths = 2;
    }
    let mut events = Vec::new();
    world.step(
        &[(PlayerId(0), Command::Stop { units: vec![id] })],
        &mut events,
    );
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.stance, Stance::HoldGround);
    assert_eq!(unit.facing, 3);
    assert!(!unit.moving);
    assert_eq!(unit.dest, Pos::new(0, 0));
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert_eq!(unit.wait_ticks, 0);
    assert_eq!(unit.repaths, 0);
    assert_eq!(world.entities.get(id).expect("live").pos, Pos::new(0, 0));
}

#[test]
fn large_equal_goal_group_uses_a_cached_flow_field() {
    let mut world = World::new(4);
    let def = world.data.unit_key("settler").expect("settler def");
    let goal = Pos::new(10_500, 5_500);
    let ids: Vec<EntityId> = (0..FLOW_MIN_GROUP)
        .map(|i| {
            let i = i as i32;
            world
                .spawn_unit(
                    def,
                    PlayerId(0),
                    Pos::new(500 + (i % 4) * 1000, 500 + (i / 4) * 1000),
                )
                .expect("settler spawns")
        })
        .collect();
    let mut events = Vec::new();
    // One order per unit keeps every destination equal (M19 group moves spread
    // into formation slots) so the group still plans a shared flow field.
    let commands: Vec<(PlayerId, Command)> = ids
        .iter()
        .map(|&id| {
            (
                PlayerId(0),
                Command::Move {
                    units: vec![id],
                    to: goal,
                    queue: false,
                },
            )
        })
        .collect();
    world.step(&commands, &mut events);
    assert_eq!(world.flows.len(), 1);
    for id in ids {
        let unit = unit_of(&world, id);
        assert_eq!(unit.route, Route::Flow(goal.tile()));
        assert!(world.path_queue.is_empty());
    }
    // The field is reused on later ticks instead of being recomputed.
    world.step(&[], &mut events);
    assert_eq!(world.flows.len(), 1);
}

#[test]
fn small_group_queues_astar_requests_and_follows_the_result() {
    let mut world = World::new(5);
    let id = spawn_settler(&mut world, Pos::new(500, 500));
    move_to(&mut world, id, Pos::new(6500, 500));
    world.step(&[], &mut Vec::new());
    let unit = unit_of(&world, id);
    assert_eq!(unit.route, Route::Path);
    // The first waypoint is the centre of the next tile (E from tile (0, 0)).
    assert_eq!(unit.path.first().copied(), Some(Pos::new(1500, 500)));
    assert!(world.flows.is_empty());
    assert!(world.path_queue.is_empty());
}

#[test]
fn non_unit_definitions_are_skipped_by_planning_and_movement() {
    let mut world = World::new(8);
    let hall = world.data.building_key("hall").expect("hall def");
    let non_unit = world
        .entities
        .insert(hall, PlayerId(0), Pos::new(50, 50), 600);
    let missing = world
        .entities
        .insert(DefId(55_000), PlayerId(0), Pos::new(70, 70), 10);
    for id in [non_unit, missing] {
        let unit = UnitState {
            order: Order::Move {
                to: Pos::new(500, 500),
            },
            dest: Pos::new(500, 500),
            moving: true,
            ..UnitState::idle()
        };
        world.entities.get_mut(id).expect("live").unit = Some(unit);
    }
    world.step(&[], &mut Vec::new());
    for (id, pos) in [(non_unit, Pos::new(50, 50)), (missing, Pos::new(70, 70))] {
        let entity = world.entities.get(id).expect("live");
        assert_eq!(entity.pos, pos);
        let unit = entity.unit.as_ref().expect("unit state");
        assert!(unit.moving);
    }
}
