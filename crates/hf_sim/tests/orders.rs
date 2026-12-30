//! Integration tests for phase 20 M19 controls: formations, group speed cap,
//! waypoint queues, patrol, guard and follow.

use hf_sim::{
    Command, EntityId, Formation, Order, PlayerId, Pos, Stance, UnitState, World, apply_command,
};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
/// The default world is a 64x64 grass map (64000 position units per side).
const MAP_MAX: i32 = 64_000;

fn spawn(world: &mut World, owner: PlayerId, key: &str, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn unit_of(world: &World, id: EntityId) -> UnitState {
    let entity = world.entities.get(id).expect("entity is live");
    entity.unit.clone().expect("unit state exists")
}

fn pos_of(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is live").pos
}

fn step(world: &mut World, cmds: &[(PlayerId, Command)]) {
    let mut events = Vec::new();
    world.step(cmds, &mut events);
}

macro_rules! unit_cmd {
    ($name:ident($($arg:ident: $ty:ty),*) => $variant:ident { $($field:ident),* }) => {
        fn $name(units: &[EntityId], $($arg: $ty),*) -> (PlayerId, Command) {
            (P0, Command::$variant { units: units.to_vec(), $($field: $field),* })
        }
    };
}
unit_cmd!(move_to(to: Pos, queue: bool) => Move { to, queue });
unit_cmd!(set_formation(formation: Formation) => SetFormation { formation });
unit_cmd!(guard_cmd(target: EntityId) => Guard { target });
unit_cmd!(follow_cmd(target: EntityId) => Follow { target });

fn stance(owner: PlayerId, units: &[EntityId], stance: Stance) -> (PlayerId, Command) {
    (
        owner,
        Command::SetStance {
            units: units.to_vec(),
            stance,
        },
    )
}

#[test]
fn formations_produce_distinct_in_bounds_slots() {
    let formations = [
        Formation::Line,
        Formation::Box,
        Formation::Staggered,
        Formation::Flank,
    ];
    for (index, formation) in formations.into_iter().enumerate() {
        let mut world = World::new(21_001 + index as u64);
        let ids: Vec<EntityId> = (0..6i32)
            .map(|i| {
                let pos = Pos::new(10_000 + (i % 3) * 200, 10_000 + (i / 3) * 200);
                spawn(&mut world, P0, "levy", pos)
            })
            .collect();
        let to = Pos::new(32_000, 32_000);
        let set = set_formation(&ids, formation);
        step(&mut world, &[set, move_to(&ids, to, false)]);
        let dests: Vec<Pos> = ids
            .iter()
            .map(|&id| {
                let unit = unit_of(&world, id);
                assert_eq!(unit.formation, formation);
                assert!(matches!(unit.order, Order::Move { .. }));
                unit.dest
            })
            .collect();
        for &dest in &dests {
            assert!(
                (0..MAP_MAX).contains(&dest.x) && (0..MAP_MAX).contains(&dest.y),
                "{formation:?} slot out of bounds: {dest:?}"
            );
        }
        for i in 0..dests.len() {
            for j in (i + 1)..dests.len() {
                assert_ne!(dests[i], dests[j], "{formation:?} duplicate slot");
                if formation != Formation::Flank {
                    let distance = dests[i].dist(dests[j]);
                    assert!(
                        distance >= 900,
                        "{formation:?} slots {i}/{j} spaced {distance} < 900"
                    );
                }
            }
        }
    }
}

#[test]
fn slowest_unit_caps_group_speed() {
    let mut world = World::new(21_101);
    // Two lanes far apart so separation never adds extra displacement.
    let outrider = spawn(&mut world, P0, "outrider", Pos::new(10_000, 10_000));
    let settler = spawn(&mut world, P0, "settler", Pos::new(10_000, 18_000));
    let slow = world.speed_of(settler);
    assert_eq!(world.speed_of(outrider), 1360);
    assert_eq!(slow, 900);
    let ids = vec![outrider, settler];
    let to = Pos::new(24_000, 14_000);
    let mut events = Vec::new();
    let set = set_formation(&ids, Formation::Line).1;
    assert!(apply_command(&mut world, P0, &set, &mut events));
    assert!(apply_command(
        &mut world,
        P0,
        &move_to(&ids, to, false).1,
        &mut events
    ));
    for &id in &ids {
        let unit = unit_of(&world, id);
        assert_eq!(unit.speed_cap, slow, "group speed cap is the slowest speed");
        assert!(unit.moving);
    }
    let before: Vec<Pos> = ids.iter().map(|&id| pos_of(&world, id)).collect();
    let ticks = 60i64;
    for _ in 0..ticks {
        step(&mut world, &[]);
    }
    let limit = i64::from(slow / 20) * ticks;
    for (index, &id) in ids.iter().enumerate() {
        let moved = pos_of(&world, id).dist(before[index]);
        assert!(moved <= limit, "unit {id:?} moved {moved} > limit {limit}");
        assert!(moved >= limit - 300, "unit {id:?} barely moved: {moved}");
        let unit = unit_of(&world, id);
        assert_eq!(unit.speed_cap, slow, "speed cap stays set while moving");
        assert!(matches!(unit.order, Order::Move { .. }));
    }
}

#[test]
fn queued_moves_execute_in_order() {
    let mut world = World::new(21_202);
    let id = spawn(&mut world, P0, "outrider", Pos::new(5_000, 5_000));
    let (a, b, c) = (
        Pos::new(8_000, 5_000),
        Pos::new(11_000, 5_000),
        Pos::new(14_000, 5_000),
    );
    step(
        &mut world,
        &[
            move_to(&[id], a, false),
            move_to(&[id], b, true),
            move_to(&[id], c, true),
        ],
    );
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Move { to: a });
    assert_eq!(
        unit.order_queue,
        vec![Order::Move { to: b }, Order::Move { to: c }]
    );
    let mut visited: Vec<Pos> = Vec::new();
    let mut finished = false;
    for _ in 0..10_000 {
        let unit = unit_of(&world, id);
        if let Order::Move { to } = unit.order
            && visited.last() != Some(&to)
        {
            visited.push(to);
        }
        if unit.order == Order::Idle && unit.order_queue.is_empty() && !unit.moving {
            finished = true;
            break;
        }
        step(&mut world, &[]);
    }
    assert!(finished, "waypoint queue did not finish");
    assert_eq!(visited, vec![a, b, c], "moves executed in queue order");
    let unit = unit_of(&world, id);
    assert_eq!(unit.order, Order::Idle);
    assert!(unit.order_queue.is_empty());
    assert!(!unit.moving);
    assert_eq!(pos_of(&world, id), c);
}

#[test]
fn patrol_flips_at_both_ends() {
    let mut world = World::new(21_303);
    let a = Pos::new(5_000, 5_000);
    let b = Pos::new(9_000, 5_000);
    let id = spawn(&mut world, P0, "outrider", a);
    step(
        &mut world,
        &[(
            P0,
            Command::Patrol {
                units: vec![id],
                to: b,
            },
        )],
    );
    let unit = unit_of(&world, id);
    assert_eq!(
        unit.order,
        Order::Patrol {
            a,
            b,
            going_to_b: true
        }
    );
    assert_eq!(unit.dest, b);
    assert!(unit.moving);

    let (mut flips, mut previous_going) = (0u32, true);
    let (mut first_flip_pos, mut second_flip_pos) = (None, None);
    for _ in 0..5_000 {
        step(&mut world, &[]);
        let unit = unit_of(&world, id);
        let Order::Patrol {
            a: pa,
            b: pb,
            going_to_b: going,
        } = unit.order
        else {
            panic!("patrol order was lost");
        };
        assert_eq!((pa, pb), (a, b));
        if going != previous_going {
            flips += 1;
            assert!(unit.moving);
            if flips == 1 {
                assert!(!going, "first flip heads back to a");
                assert_eq!(unit.dest, a);
                first_flip_pos = Some(pos_of(&world, id));
            } else if flips == 2 {
                assert!(going, "second flip heads to b again");
                assert_eq!(unit.dest, b);
                second_flip_pos = Some(pos_of(&world, id));
                break;
            }
            previous_going = going;
        }
        assert!(flips <= 2, "patrol flipped more than once per leg");
    }
    assert_eq!(flips, 2, "expected exactly two flips in two legs");
    assert!(first_flip_pos.expect("first flip").dist(b) <= 400);
    assert!(second_flip_pos.expect("second flip").dist(a) <= 400);
}

#[test]
fn guard_stays_near_charge_and_returns_after_fight() {
    let mut world = World::new(21_404);
    let charge_pos = Pos::new(20_000, 20_000);
    let charge = spawn(&mut world, P0, "settler", charge_pos);
    let guard = spawn(&mut world, P0, "levy", Pos::new(20_000, 19_000));
    // Four tiles from the charge: outside the guard's three-tile acquisition limit.
    let far = spawn(&mut world, P1, "levy", Pos::new(20_000, 16_000));
    step(
        &mut world,
        &[
            stance(P0, &[charge], Stance::NoAttack),
            stance(P1, &[far], Stance::NoAttack),
            guard_cmd(&[guard], charge),
        ],
    );
    for _ in 0..30 {
        step(&mut world, &[]);
        let unit = unit_of(&world, guard);
        assert_eq!(unit.order, Order::Guard { target: charge });
        assert_ne!(
            unit.target,
            Some(far),
            "hostile >3 tiles from the charge must not be acquired"
        );
        assert!(
            pos_of(&world, guard).dist(charge_pos) <= 2000,
            "guard left its 2-tile leash while idle"
        );
    }
    assert_eq!(unit_of(&world, guard).target, None);
    assert_eq!(pos_of(&world, charge), charge_pos);

    // A hostile within three tiles of the charge is acquired and killed.
    let near = spawn(&mut world, P1, "levy", Pos::new(22_500, 20_000));
    step(&mut world, &[stance(P1, &[near], Stance::NoAttack)]);
    let (mut saw_target, mut killed) = (false, false);
    for _ in 0..3_000 {
        if unit_of(&world, guard).target == Some(near) {
            saw_target = true;
        }
        if world.entities.get(near).is_none() {
            killed = true;
            break;
        }
        step(&mut world, &[]);
    }
    assert!(
        saw_target,
        "guard acquired hostile within 3 tiles of charge"
    );
    assert!(killed, "guard killed the nearby hostile");

    let mut settled = false;
    for _ in 0..600 {
        step(&mut world, &[]);
        let unit = unit_of(&world, guard);
        assert_eq!(unit.order, Order::Guard { target: charge });
        if unit.target.is_none() && !unit.moving && pos_of(&world, guard).dist(charge_pos) <= 2100 {
            settled = true;
            break;
        }
    }
    assert!(settled, "guard returned to within 2 tiles after the fight");

    // Move the guard well away and prove the guard system walks it back.
    world.entities.get_mut(guard).expect("guard is live").pos =
        Pos::new(charge_pos.x + 4_000, charge_pos.y);
    let mut returned = false;
    for _ in 0..600 {
        step(&mut world, &[]);
        let unit = unit_of(&world, guard);
        if !unit.moving && pos_of(&world, guard).dist(charge_pos) <= 2000 {
            returned = true;
            break;
        }
    }
    assert!(returned, "guard walked back to its charge");
    assert!(pos_of(&world, guard).dist(charge_pos) <= 2100);
}

#[test]
fn follow_tracks_a_moving_target() {
    let mut world = World::new(21_505);
    let follower = spawn(&mut world, P0, "levy", Pos::new(5_000, 5_000));
    let target = spawn(&mut world, P0, "outrider", Pos::new(6_000, 5_000));
    let a = Pos::new(16_000, 5_000);
    step(
        &mut world,
        &[
            follow_cmd(&[follower], target),
            move_to(&[target], a, false),
        ],
    );
    assert_eq!(unit_of(&world, follower).order, Order::Follow { target });
    let mut reached = false;
    for _ in 0..3_000 {
        step(&mut world, &[]);
        let (tu, fu) = (unit_of(&world, target), unit_of(&world, follower));
        if tu.order == Order::Idle
            && !tu.moving
            && pos_of(&world, target) == a
            && !fu.moving
            && pos_of(&world, follower).dist(pos_of(&world, target)) <= 1600
        {
            reached = true;
            break;
        }
    }
    assert!(reached, "follower reached the stopped target at a");
    assert!(pos_of(&world, follower).dist(a) <= 1600);
    assert_eq!(unit_of(&world, follower).order, Order::Follow { target });
    let old_dest = unit_of(&world, follower).dest;

    // Move the target more than two tiles away: the follower must re-path.
    let b = Pos::new(24_000, 5_000);
    step(&mut world, &[move_to(&[target], b, false)]);
    let (mut dest_updated, mut reached_again) = (false, false);
    for _ in 0..4_000 {
        step(&mut world, &[]);
        let (tu, fu) = (unit_of(&world, target), unit_of(&world, follower));
        if fu.dest != old_dest || fu.moving {
            dest_updated = true;
        }
        assert_eq!(fu.order, Order::Follow { target });
        if tu.order == Order::Idle
            && !tu.moving
            && pos_of(&world, target) == b
            && !fu.moving
            && pos_of(&world, follower).dist(pos_of(&world, target)) <= 1600
        {
            reached_again = true;
            break;
        }
    }
    assert!(dest_updated, "follower dest updated to chase moving target");
    assert!(reached_again, "follower caught up with the target at b");
    assert!(pos_of(&world, follower).dist(b) <= 1600);
    assert_eq!(unit_of(&world, follower).order, Order::Follow { target });
}
