//! LocalSession integration tests: turn-bundle timing, path-following movement,
//! arrival and checksum determinism.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, TURN_TICKS};
use hf_net::LocalSession;
use hf_sim::{Command, Order, Terrain, World};

/// Where the four settlers spawn (tile centres around (20..22, 20..22)).
const SPAWNS: [Pos; 4] = [
    Pos::new(20_500, 20_500),
    Pos::new(21_500, 20_500),
    Pos::new(20_500, 21_500),
    Pos::new(21_500, 21_500),
];
/// Four distinct tile-centre targets on the default open-grass 64x64 world,
/// paired with `SPAWNS` in order. Every pair is at least 3000 position units
/// apart, so the settlers never share a target or a separation neighbourhood.
const TARGETS: [Pos; 4] = [
    Pos::new(18_500, 18_500),
    Pos::new(22_500, 18_500),
    Pos::new(18_500, 22_500),
    Pos::new(22_500, 22_500),
];
/// Ticks of input delay configured by `LocalSession::new`.
const INPUT_DELAY_TURNS: u32 = 2;
/// A settler moves speed 900 / 20 = 45 position units per tick.
const SETTLER_STEP: i64 = 45;

fn spawn_world() -> (World, Vec<EntityId>) {
    let mut world = World::new(7);
    let settler = world
        .data
        .unit_key("settler")
        .expect("default data has a settler");
    let mut ids = Vec::with_capacity(SPAWNS.len());
    for pos in SPAWNS {
        let id = world
            .spawn_unit(settler, PlayerId(0), pos)
            .expect("settler spawns");
        ids.push(id);
    }
    (world, ids)
}

fn make_session() -> (LocalSession, Vec<EntityId>) {
    let (world, ids) = spawn_world();
    let mut session = LocalSession::new(Game::from_world(world), PlayerId(0));
    session.submit(move_commands(&ids));
    (session, ids)
}

/// One `Move` command per settler, all bundled in a single submission.
fn move_commands(ids: &[EntityId]) -> Vec<Command> {
    ids.iter()
        .zip(TARGETS)
        .map(|(&id, to)| Command::Move {
            units: vec![id],
            to,
            queue: false,
        })
        .collect()
}

fn positions(session: &LocalSession, ids: &[EntityId]) -> Vec<Pos> {
    ids.iter()
        .map(|&id| {
            session
                .world()
                .entities
                .get(id)
                .expect("spawned unit is alive")
                .pos
        })
        .collect()
}

fn all_arrived(session: &LocalSession, ids: &[EntityId]) -> bool {
    ids.iter().zip(TARGETS).all(|(&id, target)| {
        let Some(entity) = session.world().entities.get(id) else {
            return false;
        };
        entity.pos == target && entity.unit.as_ref().map(|unit| unit.order) == Some(Order::Idle)
    })
}

#[test]
fn targets_are_distinct_grass_tile_centres_at_least_3000_apart() {
    let world = World::new(7);
    for (index, &target) in TARGETS.iter().enumerate() {
        let tile = target.tile();
        assert_eq!(
            target,
            Pos::tile_center(tile),
            "target {index} is not a tile centre"
        );
        assert_eq!(
            world.map.terrain(tile),
            Some(Terrain::Grass),
            "target {index} is not on open grass"
        );
        for (other_index, &other) in TARGETS.iter().enumerate().skip(index + 1) {
            let apart = target.dist(other);
            assert!(
                apart >= 3000,
                "targets {index} and {other_index} are only {apart} apart"
            );
        }
    }
}

#[test]
fn commands_start_on_first_tick_of_turn_two_and_units_arrive() {
    let (mut session, ids) = make_session();
    let spawns = positions(&session, &ids);
    let mut events = Vec::new();

    // Scheduled for turn 2 (delay 2), not the current or next turn.
    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!(session.turn(), 0);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.pending_bundle_len(0), 0);
    assert_eq!(session.pending_bundle_len(1), 0);
    // The single submission carries one `Move` per settler (four commands).
    assert_eq!(session.pending_bundle_len(INPUT_DELAY_TURNS), ids.len());
    assert_eq!(session.world().tick, 0);

    // Turn 0: advance_turn is exactly TURN_TICKS ticks; nothing moves.
    session.advance_turn(&mut events);
    assert_eq!(session.world().tick, TURN_TICKS);
    assert_eq!(session.turn(), 1);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(positions(&session, &ids), spawns);

    // Turn 1: still no movement on any tick of the turn.
    for _ in 0..TURN_TICKS {
        session.step_tick(&mut events);
        assert_eq!(positions(&session, &ids), spawns);
    }
    assert_eq!(session.world().tick, 2 * TURN_TICKS);
    assert_eq!(session.turn(), 2);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.pending_bundle_len(2), ids.len());
    assert_eq!(positions(&session, &ids), spawns);

    // First tick of turn 2 consumes the bundle and movement runs in the same
    // step, so every unit is displaced after exactly this tick.
    session.step_tick(&mut events);
    assert_eq!(session.tick_in_turn(), 1);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(session.world().tick, 2 * TURN_TICKS + 1);
    let mut previous = positions(&session, &ids);
    let mut ticks = 2 * TURN_TICKS + 1;
    for (index, (spawn, now)) in spawns.iter().zip(&previous).enumerate() {
        assert_ne!(
            now, spawn,
            "unit {index} did not move on the first tick of turn 2"
        );
        let moved = now.dist(*spawn);
        assert!(
            moved <= SETTLER_STEP,
            "unit {index} moved {moved} position units in its first tick (max {SETTLER_STEP})"
        );
    }

    let arrived_at = loop {
        if all_arrived(&session, &ids) {
            break ticks;
        }
        assert!(
            ticks < 300,
            "units did not all reach their targets within 300 ticks"
        );
        session.step_tick(&mut events);
        ticks += 1;
        let now = positions(&session, &ids);
        for (index, (current, before)) in now.iter().zip(&previous).enumerate() {
            // One movement step is 45 position units per tick, measured with the
            // same floored isqrt metric as the movement rule. No slack is allowed.
            let moved = current.dist(*before);
            assert!(
                moved <= SETTLER_STEP,
                "unit {index} moved {moved} position units in one tick (max {SETTLER_STEP})"
            );
        }
        // A unit is idle only once it has arrived, and it must then be exactly
        // on its target (an idle arrived unit is never pushed off it).
        for (index, &id) in ids.iter().enumerate() {
            let entity = session.world().entities.get(id).expect("unit alive");
            if entity.unit.as_ref().map(|unit| unit.order) == Some(Order::Idle) {
                assert_eq!(
                    entity.pos, TARGETS[index],
                    "unit {index} went idle away from its target"
                );
            }
        }
        previous = now;
    };

    assert!(arrived_at <= 300);
    assert!(all_arrived(&session, &ids));
    assert_eq!(session.world().tick, ticks);
    assert_eq!(session.turn(), ticks / TURN_TICKS);
    assert_eq!(session.tick_in_turn(), ticks % TURN_TICKS);
    for (index, &id) in ids.iter().enumerate() {
        let entity = session.world().entities.get(id).expect("unit alive");
        assert_eq!(
            entity.pos, TARGETS[index],
            "unit {index} ended at {:?}, not at its target {:?}",
            entity.pos, TARGETS[index]
        );
        assert_eq!(
            entity.unit.as_ref().map(|unit| unit.order),
            Some(Order::Idle)
        );
    }
}

#[test]
fn identical_sessions_have_equal_checksums_every_100_ticks() {
    let (mut first, ids_first) = make_session();
    let (mut second, ids_second) = make_session();
    assert_eq!(ids_first, ids_second);
    assert_eq!(first.world().checksum(), second.world().checksum());

    let mut events_first = Vec::new();
    let mut events_second = Vec::new();
    for tick in 1..=1000u32 {
        first.step_tick(&mut events_first);
        second.step_tick(&mut events_second);
        if tick % 100 == 0 {
            assert_eq!(
                first.world().checksum(),
                second.world().checksum(),
                "checksums diverged after tick {tick}"
            );
        }
    }
    assert_eq!(first.world().tick, 1000);
    assert_eq!(second.world().tick, 1000);
    assert_eq!(first.world().checksum(), second.world().checksum());
    assert_eq!(events_first, events_second);
}
