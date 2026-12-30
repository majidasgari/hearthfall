//! Pathfinding stress tests: choke point, determinism and unit separation.

use hf_core::{EntityId, PlayerId};
use hf_sim::{Command, Map, Order, Pos, Terrain, Tile, World};

const CHOKE_TICKS: u32 = 3000;
const CHOKE_TARGET: Pos = Pos::new(50_500, 20_500);
/// Position units past the wall; units with `pos.x` above it have crossed.
const CROSS_X: i32 = 31_000;
const STACK_POS: Pos = Pos::new(5_500, 5_500);
/// Ten tiles east of the stack; 60 ticks of movement cannot reach it.
/// Six tiles east and eight tiles south of [`STACK_POS`]: exactly ten tiles away
/// (6-8-10), so the flow field's recentring gives the crowd room to spread in 2D.
const STACK_TARGET: Pos = Pos::new(11_500, 13_500);

/// 60x40 grass map with a cliff wall at x = 30, open only at rows 18..=22.
fn choke_map() -> Map {
    let mut map = Map::new(60, 40, Terrain::Grass);
    for y in 0..40u16 {
        if !(18..=22).contains(&y) {
            map.set_terrain(Tile { x: 30, y }, Terrain::Cliff);
        }
    }
    map
}

/// World with 100 player-0 settlers on the deterministic 10x10 grid shared
/// with the `--demo pathing` glue.
fn choke_world() -> (World, Vec<EntityId>) {
    let mut world = World::new(7);
    world.map = choke_map();
    let def = world.data.unit_key("settler").expect("settler definition");
    let mut ids = Vec::with_capacity(100);
    for i in 0..100u16 {
        let tile = Tile {
            x: 6 + i % 10,
            y: 8 + i / 10,
        };
        let id = world
            .spawn_unit(def, PlayerId(0), Pos::tile_center(tile))
            .expect("settler spawns");
        ids.push(id);
    }
    (world, ids)
}

/// Individual orders keep one shared destination (M19 group moves spread into
/// formation slots) so the pathing stress tests still exercise flow fields.
fn per_unit_moves(ids: &[EntityId], to: Pos) -> Vec<(PlayerId, Command)> {
    ids.iter()
        .map(|&id| {
            (
                PlayerId(0),
                Command::Move {
                    units: vec![id],
                    to,
                    queue: false,
                },
            )
        })
        .collect()
}

#[test]
fn one_hundred_settlers_cross_the_choke_point_without_freezing() {
    let (mut world, ids) = choke_world();
    assert_eq!(ids.len(), 100);
    let mut previous: Vec<Pos> = ids
        .iter()
        .map(|&id| world.entities.get(id).expect("settler is alive").pos)
        .collect();
    let mut still = vec![0u32; ids.len()];
    let mut events = Vec::new();
    for tick in 0..CHOKE_TICKS {
        let commands = if tick == 0 {
            per_unit_moves(&ids, CHOKE_TARGET)
        } else {
            Vec::new()
        };
        world.step(&commands, &mut events);
        for (index, &id) in ids.iter().enumerate() {
            let entity = world.entities.get(id).expect("settler is alive");
            let unit = entity.unit.as_ref().expect("settler has unit state");
            if matches!(unit.order, Order::Move { .. }) && entity.pos == previous[index] {
                still[index] += 1;
            } else {
                still[index] = 0;
            }
            assert!(
                still[index] < 200,
                "unit {id:?} stayed put for {} ticks with a Move order",
                still[index]
            );
            previous[index] = entity.pos;
        }
    }
    assert_eq!(world.tick, CHOKE_TICKS);

    let mut within_reach = 0;
    for &id in &ids {
        let pos = world.entities.get(id).expect("settler is alive").pos;
        assert!(
            pos.x > CROSS_X,
            "unit {id:?} did not cross the wall: {pos:?}"
        );
        if pos.dist(CHOKE_TARGET) <= 1500 {
            within_reach += 1;
        }
    }
    assert!(
        within_reach >= 90,
        "only {within_reach} of 100 settlers reached the target"
    );
}

#[test]
fn choke_scenario_checksums_match_every_100_ticks() {
    let (mut a, ids_a) = choke_world();
    let (mut b, ids_b) = choke_world();
    assert_eq!(ids_a, ids_b);
    let mut events_a = Vec::new();
    let mut events_b = Vec::new();
    for tick in 0..CHOKE_TICKS {
        let commands: Vec<(PlayerId, Command)> = if tick == 0 {
            per_unit_moves(&ids_a, CHOKE_TARGET)
        } else {
            Vec::new()
        };
        a.step(&commands, &mut events_a);
        b.step(&commands, &mut events_b);
        if (tick + 1).is_multiple_of(100) {
            assert_eq!(
                a.checksum(),
                b.checksum(),
                "checksums diverged after tick {}",
                tick + 1
            );
        }
    }
    assert_eq!(a.tick, CHOKE_TICKS);
    assert_eq!(b.tick, CHOKE_TICKS);
    assert_eq!(a.checksum(), b.checksum(), "final checksums differ");
    assert_eq!(ids_a, ids_b);
    for (&id_a, &id_b) in ids_a.iter().zip(&ids_b) {
        let pos_a = a.entities.get(id_a).expect("settler is alive").pos;
        let pos_b = b.entities.get(id_b).expect("settler is alive").pos;
        assert_eq!(
            pos_a, pos_b,
            "final positions differ for {id_a:?} / {id_b:?}"
        );
    }
}

/// Twelve settlers share one tile and walk ten tiles east: 60 moving ticks must
/// spread them at least 300 apart, and Stop must freeze every unit in place.
#[test]
fn moving_stacked_settlers_spread_and_stay_idle_after_stop() {
    let mut world = World::new(6);
    let def = world.data.unit_key("settler").expect("settler definition");
    let ids: Vec<EntityId> = (0..12)
        .map(|_| {
            world
                .spawn_unit(def, PlayerId(0), STACK_POS)
                .expect("settler spawns")
        })
        .collect();
    let mut events = Vec::new();
    world.step(&per_unit_moves(&ids, STACK_TARGET), &mut events);
    for _ in 0..59 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 60, "twelve settlers moved for 60 ticks");
    for &id in &ids {
        let unit = world
            .entities
            .get(id)
            .expect("settler is alive")
            .unit
            .as_ref()
            .expect("settler has unit state");
        assert!(
            unit.moving,
            "settler {id:?} stopped before the Stop command"
        );
    }

    world.step(
        &[(PlayerId(0), Command::Stop { units: ids.clone() })],
        &mut events,
    );
    assert_eq!(world.tick, 61, "Stop tick");
    for (i, &a) in ids.iter().enumerate() {
        let pa = world.entities.get(a).expect("settler is alive").pos;
        for &b in &ids[i + 1..] {
            let pb = world.entities.get(b).expect("settler is alive").pos;
            assert!(
                pa.dist(pb) >= 300,
                "settlers {a:?} and {b:?} are only {} units apart after 60 moving ticks",
                pa.dist(pb)
            );
        }
    }
    // Positions right after the Stop tick; an idle crowd must never move again.
    let stopped: Vec<Pos> = ids
        .iter()
        .map(|&id| world.entities.get(id).expect("settler is alive").pos)
        .collect();
    for (index, &id) in ids.iter().enumerate() {
        let entity = world.entities.get(id).expect("settler is alive");
        let unit = entity.unit.as_ref().expect("settler has unit state");
        assert_eq!(
            unit.order,
            Order::Idle,
            "Stop must clear the Move order of {id:?}"
        );
        assert!(!unit.moving, "Stop must clear moving of {id:?}");
        assert_eq!(entity.pos, stopped[index]);
    }
    for _ in 0..10 {
        world.step(&[], &mut events);
    }
    assert_eq!(world.tick, 71, "ten idle ticks after the Stop tick");
    for (index, &id) in ids.iter().enumerate() {
        let entity = world.entities.get(id).expect("settler is alive");
        let unit = entity.unit.as_ref().expect("settler has unit state");
        assert_eq!(
            entity.pos, stopped[index],
            "settler {id:?} moved after Stop"
        );
        assert_eq!(unit.order, Order::Idle, "settler {id:?} is no longer Idle");
        assert!(!unit.moving, "settler {id:?} is moving after Stop");
    }
}

#[test]
fn two_marchers_walking_into_each_other_never_share_a_position() {
    let mut world = World::new(6);
    let def = world.data.unit_key("settler").expect("settler definition");
    let start_a = Pos::new(5_500, 5_500);
    let start_b = Pos::new(8_500, 5_500);
    let a = world
        .spawn_unit(def, PlayerId(0), start_a)
        .expect("settler spawns");
    let b = world
        .spawn_unit(def, PlayerId(0), start_b)
        .expect("settler spawns");
    let mut commands = vec![
        (
            PlayerId(0),
            Command::Move {
                units: vec![a],
                to: start_b,
                queue: false,
            },
        ),
        (
            PlayerId(0),
            Command::Move {
                units: vec![b],
                to: start_a,
                queue: false,
            },
        ),
    ];
    let mut events = Vec::new();
    for tick in 0..200 {
        world.step(&commands, &mut events);
        commands.clear();
        let pos_a = world.entities.get(a).expect("settler is alive").pos;
        let pos_b = world.entities.get(b).expect("settler is alive").pos;
        assert_ne!(
            pos_a,
            pos_b,
            "marchers occupy the same position {pos_a:?} after tick {}",
            tick + 1
        );
    }
    let entity_a = world.entities.get(a).expect("settler is alive");
    let entity_b = world.entities.get(b).expect("settler is alive");
    assert_eq!(entity_a.pos, start_b);
    assert_eq!(entity_b.pos, start_a);
    assert_eq!(
        entity_a.unit.as_ref().expect("unit state").order,
        Order::Idle
    );
    assert_eq!(
        entity_b.unit.as_ref().expect("unit state").order,
        Order::Idle
    );
}
