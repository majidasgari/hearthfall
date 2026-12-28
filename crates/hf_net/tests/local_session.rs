//! LocalSession integration tests: turn-bundle timing, straight-line movement,
//! arrival and checksum determinism.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, TURN_TICKS};
use hf_net::LocalSession;
use hf_sim::{Command, Order, World};

/// Where the four settlers spawn (tile centres around (20..22, 20..22)).
const SPAWNS: [Pos; 4] = [
    Pos::new(20_500, 20_500),
    Pos::new(21_500, 20_500),
    Pos::new(20_500, 21_500),
    Pos::new(21_500, 21_500),
];
/// First move target of the phase-05 contract.
const TARGET: Pos = Pos::new(22_500, 21_500);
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
    session.submit(vec![Command::Move {
        units: ids.clone(),
        to: TARGET,
        queue: false,
    }]);
    (session, ids)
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

fn all_arrived_and_idle(session: &LocalSession, ids: &[EntityId]) -> bool {
    ids.iter().all(|&id| {
        let Some(entity) = session.world().entities.get(id) else {
            return false;
        };
        entity.pos == TARGET && entity.unit.as_ref().map(|unit| unit.order) == Some(Order::Idle)
    })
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
    assert_eq!(session.pending_bundle_len(INPUT_DELAY_TURNS), 1);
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
    assert_eq!(session.pending_bundle_len(2), 1);

    // First tick of turn 2 consumes the bundle and movement runs in the same
    // step, so every unit is displaced after exactly this tick.
    session.step_tick(&mut events);
    assert_eq!(session.tick_in_turn(), 1);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(session.world().tick, 2 * TURN_TICKS + 1);
    let mut previous = positions(&session, &ids);
    let mut ticks = 2 * TURN_TICKS + 1;
    for (spawn, now) in spawns.iter().zip(&previous) {
        assert_ne!(now, spawn, "unit did not move on the first tick of turn 2");
        // Distances use the same integer isqrt metric as the movement rule.
        assert!(
            now.dist(*spawn) <= SETTLER_STEP,
            "unit moved more than 45 in its first tick"
        );
    }

    let arrived_at = loop {
        if all_arrived_and_idle(&session, &ids) {
            break ticks;
        }
        assert!(
            ticks < 300,
            "units did not reach the target within 300 ticks"
        );
        session.step_tick(&mut events);
        ticks += 1;
        let now = positions(&session, &ids);
        for (index, (current, before)) in now.iter().zip(&previous).enumerate() {
            // The movement rule compares `isqrt(dx^2 + dy^2)` with the step, so
            // the arrival tick clamps a floored distance of at most 45 (the
            // true Euclidean distance can then be just under 46). Use the same
            // floored distance here.
            let moved = current.dist(*before);
            assert!(
                moved <= SETTLER_STEP,
                "unit {index} moved {moved} position units in one tick (max 45)"
            );
        }
        previous = now;
    };

    assert!(arrived_at <= 300);
    assert!(all_arrived_and_idle(&session, &ids));
    assert_eq!(session.world().tick, ticks);
    assert_eq!(session.turn(), ticks / TURN_TICKS);
    assert_eq!(session.tick_in_turn(), ticks % TURN_TICKS);
    for &id in &ids {
        let entity = session.world().entities.get(id).expect("unit alive");
        assert_eq!(entity.pos, TARGET);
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
