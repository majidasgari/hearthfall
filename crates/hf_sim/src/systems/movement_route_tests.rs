//! Route tests: incomplete A* paths stop, unreachable flow goals stop and nine flow
//! groups keep moving when their fields are evicted from the 8-entry cache.

use hf_core::{EntityId, PlayerId, Pos, Tile};

use crate::command::Command;
use crate::entity::{Order, Route};
use crate::map::{Map, Terrain};
use crate::path::{MoveLayer, PassGrid};
use crate::world::World;

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn spawn_settler(world: &mut World, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, PlayerId(0), pos)
        .expect("settler spawns")
}

fn move_command(ids: &[EntityId], to: Pos) -> (PlayerId, Command) {
    (
        PlayerId(0),
        Command::Move {
            units: ids.to_vec(),
            to,
            queue: false,
        },
    )
}

/// Turns the tiles outside `left..=right` x `top..=bottom` into a one-tile cliff ring.
fn add_cliff_ring(map: &mut Map, left: u16, top: u16, right: u16, bottom: u16) {
    for y in top - 1..=bottom + 1 {
        for x in left - 1..=right + 1 {
            if x < left || x > right || y < top || y > bottom {
                assert!(map.set_terrain(tile(x, y), Terrain::Cliff));
            }
        }
    }
}

#[test]
fn incomplete_path_stops_at_last_reachable_tile() {
    let mut world = World::new(21);
    let mut map = Map::new(64, 64, Terrain::Grass);
    add_cliff_ring(&mut map, 10, 10, 12, 10);
    world.map = map;

    let start = Pos::tile_center(tile(10, 10));
    let target = Pos::tile_center(tile(16, 10));
    let id = spawn_settler(&mut world, start);
    let grid = PassGrid::from_map(&world.map, MoveLayer::Land);
    let mut events = Vec::new();
    let mut stopped = false;
    for tick in 0..300 {
        if tick == 0 {
            world.step(&[move_command(&[id], target)], &mut events);
        } else {
            world.step(&[], &mut events);
        }
        let entity = world.entities.get(id).expect("unit is live");
        let at = entity.pos.tile();
        assert!(
            grid.get(at),
            "unit entered a blocked tile at tick {tick}: {at:?}"
        );
        assert_eq!(at.y, 10, "unit left the pocket row at tick {tick}: {at:?}");
        assert!(
            at.x <= 12 && entity.pos.x <= 12_500,
            "unit walked past the pocket at tick {tick}: {at:?}, {:?}",
            entity.pos
        );
        if !entity.unit.as_ref().expect("unit state").moving {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "unit did not stop within 300 ticks");

    let entity = world.entities.get(id).expect("unit is live");
    assert_eq!(entity.pos, Pos::new(12_500, 10_500));
    let unit = entity.unit.as_ref().expect("unit state");
    assert!(!unit.moving);
    assert_eq!(unit.route, Route::None);
    assert_eq!(unit.order, Order::Idle);
    assert!(unit.path.is_empty());
    assert!(
        world.flows.is_empty(),
        "a single unit must use an A* path, not a flow field"
    );
    // The stopped unit stays put on later ticks.
    for _ in 0..5 {
        world.step(&[], &mut events);
        let entity = world.entities.get(id).expect("unit is live");
        assert_eq!(entity.pos, Pos::new(12_500, 10_500));
        let unit = entity.unit.as_ref().expect("unit state");
        assert!(!unit.moving);
        assert_eq!(unit.route, Route::None);
        assert_eq!(unit.order, Order::Idle);
    }
}

#[test]
fn unreachable_flow_goal_stops_inside_pocket() {
    let mut world = World::new(22);
    let mut map = Map::new(64, 64, Terrain::Grass);
    add_cliff_ring(&mut map, 10, 10, 12, 12);
    world.map = map;

    let starts: [Pos; 8] = [
        Pos::tile_center(tile(10, 10)),
        Pos::tile_center(tile(11, 10)),
        Pos::tile_center(tile(12, 10)),
        Pos::tile_center(tile(10, 11)),
        Pos::tile_center(tile(11, 11)),
        Pos::tile_center(tile(12, 11)),
        Pos::tile_center(tile(10, 12)),
        Pos::tile_center(tile(11, 12)),
    ];
    let ids: Vec<EntityId> = starts
        .iter()
        .map(|&start| spawn_settler(&mut world, start))
        .collect();
    let target = Pos::tile_center(tile(16, 11));
    let grid = PassGrid::from_map(&world.map, MoveLayer::Land);
    let mut events = Vec::new();
    // Per-unit commands keep a shared goal (M19 group moves would spread slots).
    let commands: Vec<(PlayerId, Command)> =
        ids.iter().map(|&id| move_command(&[id], target)).collect();
    for tick in 0..100 {
        if tick == 0 {
            world.step(&commands, &mut events);
        } else {
            world.step(&[], &mut events);
        }
        for (index, &id) in ids.iter().enumerate() {
            let entity = world.entities.get(id).expect("unit is live");
            assert!(
                grid.get(entity.pos.tile()),
                "unit occupied a blocked tile at tick {tick}: {:?}",
                entity.pos
            );
            assert_eq!(
                entity.pos, starts[index],
                "unit moved instead of stopping at tick {tick}"
            );
            let unit = entity.unit.as_ref().expect("unit state");
            assert!(!unit.moving, "unit still moving at tick {tick}");
            assert_eq!(unit.route, Route::None, "route not cleared at tick {tick}");
            assert_eq!(unit.order, Order::Idle, "order not cleared at tick {tick}");
        }
    }
    assert!(
        world
            .flows
            .iter()
            .any(|(goal, _, _)| *goal == target.tile()),
        "an 8-unit group must have planned a flow field for its goal"
    );
}

#[test]
fn nine_flow_groups_survive_cache_eviction() {
    const GROUPS: u16 = 9;
    const PER_GROUP: u16 = 8;
    let mut world = World::new(23);
    let mut map = Map::new(24, 46, Terrain::Grass);
    for group in 0..GROUPS {
        let row = 2 + 5 * group;
        for y in row - 1..=row + 1 {
            assert!(map.set_terrain(tile(14, y), Terrain::Cliff));
        }
    }
    world.map = map;

    let def = world.data.unit_key("settler").expect("settler def");
    let mut groups: Vec<(Vec<EntityId>, Pos)> = Vec::new();
    // (unit id, spawn position, target position)
    let mut units: Vec<(EntityId, Pos, Pos)> = Vec::new();
    for group in 0..GROUPS {
        let row = 2 + 5 * group;
        let goal = Pos::tile_center(tile(19, row));
        let mut ids = Vec::new();
        for x in 3..=10u16 {
            let start = Pos::tile_center(tile(x, row));
            let id = world
                .spawn_unit(def, PlayerId(0), start)
                .expect("settler spawns");
            ids.push(id);
            units.push((id, start, goal));
        }
        assert_eq!(ids.len(), usize::from(PER_GROUP));
        groups.push((ids, goal));
    }
    assert_eq!(groups.len(), usize::from(GROUPS));
    // Per-unit commands keep every unit in a group on the same goal tile so
    // the movement planner still assigns one flow field per group (M19 group
    // moves spread units into formation slots).
    let commands: Vec<(PlayerId, Command)> = groups
        .iter()
        .flat_map(|(ids, goal)| ids.iter().map(move |&id| move_command(&[id], *goal)))
        .collect();
    let grid = PassGrid::from_map(&world.map, MoveLayer::Land);
    let mut events = Vec::new();
    for tick in 0..200 {
        if tick == 0 {
            world.step(&commands, &mut events);
        } else {
            world.step(&[], &mut events);
        }
        assert!(
            world.flows.len() <= 8,
            "flow cache grew to {} entries at tick {tick}",
            world.flows.len()
        );
        for &(id, _, _) in &units {
            let entity = world.entities.get(id).expect("unit is live");
            assert!(
                grid.get(entity.pos.tile()),
                "unit {id:?} on a blocked tile at tick {tick}: {:?}",
                entity.pos
            );
        }
    }
    for &(id, start, goal) in &units {
        let entity = world.entities.get(id).expect("unit is live");
        let unit = entity.unit.as_ref().expect("unit state");
        assert!(unit.moving, "unit {id:?} stopped before reaching its goal");
        assert_eq!(
            unit.route,
            Route::Flow(goal.tile()),
            "unit {id:?} fell out of its flow group"
        );
        assert!(
            entity.pos.dist(goal) < start.dist(goal),
            "unit {id:?} made no progress toward {goal:?}: {:?} -> {:?}",
            start,
            entity.pos
        );
    }
}

#[test]
fn path_step_carries_across_tile_boundaries() {
    let mut world = World::new(24);
    let id = spawn_settler(&mut world, Pos::new(500, 500));
    let target = Pos::new(3500, 500);
    let mut events = Vec::new();
    world.step(&[move_command(&[id], target)], &mut events);
    // Three tile centres are crossed; every tick before arrival advances exactly
    // 45 units, including the ticks that pop a waypoint.
    for tick in 1..=66i32 {
        if tick > 1 {
            world.step(&[], &mut events);
        }
        let entity = world.entities.get(id).expect("unit is live");
        assert_eq!(
            entity.pos,
            Pos::new(500 + 45 * tick, 500),
            "tick {tick} did not carry the full 45-unit step"
        );
        let unit = entity.unit.as_ref().expect("unit state");
        assert_eq!(unit.order, Order::Move { to: target });
        assert_eq!(unit.route, Route::Path);
    }
    world.step(&[], &mut events);
    let entity = world.entities.get(id).expect("unit is live");
    assert_eq!(entity.pos, target);
    let unit = entity.unit.as_ref().expect("unit state");
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(unit.route, Route::None);
    assert!(!unit.moving);
}
