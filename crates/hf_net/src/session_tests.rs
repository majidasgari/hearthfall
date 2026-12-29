use super::*;
use hf_core::{EntityId, Pos};
use hf_sim::Order;

fn stop() -> Command {
    Command::Stop { units: Vec::new() }
}

fn move_to(id: EntityId, to: Pos) -> Command {
    Command::Move {
        units: vec![id],
        to,
        queue: false,
    }
}

fn spawn_settler(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("default settler");
    world.spawn_unit(def, owner, pos).expect("settler spawns")
}

fn pos_of(session: &LocalSession, id: EntityId) -> Pos {
    session
        .world()
        .entities
        .get(id)
        .expect("entity is alive")
        .pos
}

fn order_of(session: &LocalSession, id: EntityId) -> Option<Order> {
    let entity = session.world().entities.get(id).expect("entity is alive");
    entity.unit.as_ref().map(|unit| unit.order)
}

#[test]
fn new_starts_at_turn_zero_with_two_turn_delay() {
    let mut session = LocalSession::new(Game::new(1), PlayerId(1));
    assert_eq!(session.turn(), 0);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.local_player(), PlayerId(1));
    assert_eq!(session.world().tick, 0);
    assert_eq!(session.game().world.tick, 0);

    session.submit(vec![stop()]);
    assert_eq!(session.pending_bundle_len(0), 0);
    assert_eq!(session.pending_bundle_len(1), 0);
    assert_eq!(session.pending_bundle_len(2), 1);
    assert_eq!(session.pending_bundle_len(3), 0);
    assert_eq!(session.pending_bundle_len(99), 0);
}

#[test]
fn advance_turn_runs_exactly_turn_ticks_and_wraps() {
    let mut session = LocalSession::new(Game::new(2), PlayerId(0));
    let mut events = Vec::new();
    let start_tick = session.world().tick;

    session.advance_turn(&mut events);
    assert_eq!(session.world().tick, start_tick + TURN_TICKS);
    assert_eq!(session.turn(), 1);
    assert_eq!(session.tick_in_turn(), 0);

    session.advance_turn(&mut events);
    assert_eq!(session.world().tick, start_tick + 2 * TURN_TICKS);
    assert_eq!(session.turn(), 2);
    assert_eq!(session.tick_in_turn(), 0);

    // Three single ticks stay in turn 2; the fourth wraps to turn 3.
    for expected in 1..TURN_TICKS {
        session.step_tick(&mut events);
        assert_eq!(session.turn(), 2);
        assert_eq!(session.tick_in_turn(), expected);
        assert_eq!(session.world().tick, 2 * TURN_TICKS + expected);
    }
    session.step_tick(&mut events);
    assert_eq!(session.turn(), 3);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.world().tick, 3 * TURN_TICKS);
}

#[test]
fn submitted_commands_start_at_the_first_tick_of_turn_two() {
    let mut world = World::new(7);
    let start = Pos::new(1500, 2500);
    let id = spawn_settler(&mut world, PlayerId(0), start);
    let mut session = LocalSession::new(Game::from_world(world), PlayerId(0));
    let mut events = Vec::new();

    session.submit(vec![Command::Move {
        units: vec![id],
        to: Pos::new(2500, 2500),
        queue: false,
    }]);

    // Turns 0 and 1 (ticks 0..=7) must not execute the command.
    for tick in 0..(2 * TURN_TICKS) {
        session.step_tick(&mut events);
        assert_eq!(
            pos_of(&session, id),
            start,
            "the settler must not move on tick {tick}"
        );
    }
    assert_eq!(session.world().tick, 8);
    assert_eq!(session.turn(), 2);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.pending_bundle_len(2), 1);

    // Tick 8 is the first tick of turn 2: the Move applies, A* returns the next
    // tile centre (2500, 2500) and the settler (speed 900 -> 45 position units
    // per tick) takes its first step east toward it.
    session.step_tick(&mut events);
    assert_eq!(session.world().tick, 9);
    assert_eq!(session.turn(), 2);
    assert_eq!(session.tick_in_turn(), 1);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(pos_of(&session, id), Pos::new(start.x + 45, start.y));
    assert_eq!(
        order_of(&session, id),
        Some(Order::Move {
            to: Pos::new(2500, 2500)
        })
    );
}

#[test]
fn turns_without_commands_still_advance_the_world() {
    let mut session = LocalSession::new(Game::new(11), PlayerId(0));
    let mut events = Vec::new();
    let checksum_at_start = session.game().checksum();

    session.advance_turn(&mut events);
    assert_eq!(session.turn(), 1);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.world().tick, TURN_TICKS);
    assert_ne!(session.game().checksum(), checksum_at_start);
    assert!(events.is_empty());

    for turn in 1..5 {
        session.advance_turn(&mut events);
        assert_eq!(session.turn(), turn + 1);
        assert_eq!(session.tick_in_turn(), 0);
        assert_eq!(session.world().tick, (turn + 1) * TURN_TICKS);
        assert!(events.is_empty());
    }
}

#[test]
fn multiple_submits_append_and_consumption_empties_the_bundle() {
    let mut session = LocalSession::new(Game::new(12), PlayerId(0));
    let mut events = Vec::new();

    session.submit(vec![stop(), stop()]);
    session.submit(vec![stop()]);
    assert_eq!(session.pending_bundle_len(2), 3);
    assert_eq!(session.pending_bundle_len(3), 0);

    session.advance_turn(&mut events);
    assert_eq!(
        session.pending_bundle_len(2),
        3,
        "turn 2 has not started yet"
    );
    session.advance_turn(&mut events);
    assert_eq!(session.turn(), 2);
    assert_eq!(session.pending_bundle_len(2), 3);

    session.step_tick(&mut events);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(session.pending_bundle_len(3), 0);
}

#[test]
fn commands_in_one_bundle_apply_in_submission_order() {
    let first = Pos::new(3000, 1000);
    let second = Pos::new(1000, 3000);
    let mut world = World::new(21);
    let id = spawn_settler(&mut world, PlayerId(0), Pos::new(1000, 1000));
    let mut session = LocalSession::with_input_delay(Game::from_world(world), PlayerId(0), 0);
    let mut events = Vec::new();

    session.submit(vec![move_to(id, first)]);
    session.submit(vec![move_to(id, second)]);
    assert_eq!(session.pending_bundle_len(0), 2);

    session.step_tick(&mut events);
    assert_eq!(session.pending_bundle_len(0), 0);
    // The second Move overwrote the first order before movement ran.
    assert_eq!(order_of(&session, id), Some(Order::Move { to: second }));
}

#[test]
fn zero_input_delay_executes_on_the_next_tick_zero() {
    let start = Pos::new(1000, 1000);
    let mut world = World::new(17);
    let id = spawn_settler(&mut world, PlayerId(1), start);
    let mut session = LocalSession::with_input_delay(Game::from_world(world), PlayerId(1), 0);
    let mut events = Vec::new();

    session.advance_turn(&mut events);
    assert_eq!(session.turn(), 1);
    assert_eq!(session.tick_in_turn(), 0);

    session.submit(vec![move_to(id, Pos::new(start.x + 900, start.y))]);
    assert_eq!(session.pending_bundle_len(0), 0);
    assert_eq!(session.pending_bundle_len(1), 1);
    assert_eq!(session.pending_bundle_len(2), 0);

    session.step_tick(&mut events);
    assert_eq!(session.pending_bundle_len(1), 0);
    assert_eq!(pos_of(&session, id), Pos::new(start.x + 45, start.y));
}

#[test]
fn bundles_for_different_turns_keep_their_order() {
    let start = Pos::new(1500, 1500);
    let first = Pos::new(2500, 1500);
    let second = Pos::new(1500, 2500);
    let mut world = World::new(31);
    let id = spawn_settler(&mut world, PlayerId(0), start);
    let mut session = LocalSession::new(Game::from_world(world), PlayerId(0));
    let mut events = Vec::new();

    // Turn 0 schedules for turn 2; turn 1 schedules for turn 3.
    session.submit(vec![move_to(id, first)]);
    session.advance_turn(&mut events);
    assert_eq!(session.turn(), 1);
    session.submit(vec![move_to(id, second)]);
    assert_eq!(session.pending_bundle_len(2), 1);
    assert_eq!(session.pending_bundle_len(3), 1);
    session.advance_turn(&mut events);

    // Turn 2: the first bundle executes on its first tick.
    assert_eq!(session.turn(), 2);
    assert_eq!(session.tick_in_turn(), 0);
    session.step_tick(&mut events);
    assert_eq!(session.pending_bundle_len(2), 0);
    assert_eq!(session.pending_bundle_len(3), 1);
    assert_eq!(order_of(&session, id), Some(Order::Move { to: first }));
    assert_eq!(pos_of(&session, id), Pos::new(start.x + 45, start.y));

    // Finish turn 2 without touching turn 3's bundle yet.
    for _ in 1..TURN_TICKS {
        session.step_tick(&mut events);
    }
    assert_eq!(session.turn(), 3);
    assert_eq!(session.tick_in_turn(), 0);
    assert_eq!(session.pending_bundle_len(3), 1);
    assert_eq!(order_of(&session, id), Some(Order::Move { to: first }));

    // Turn 3: the second bundle executes and replaces the order.
    session.step_tick(&mut events);
    assert_eq!(session.pending_bundle_len(3), 0);
    assert_eq!(order_of(&session, id), Some(Order::Move { to: second }));
}

#[test]
fn submitting_mid_turn_targets_current_turn_plus_delay() {
    let mut session = LocalSession::new(Game::new(23), PlayerId(0));
    let mut events = Vec::new();
    session.step_tick(&mut events);
    assert_eq!(session.turn(), 0);
    assert_eq!(session.tick_in_turn(), 1);

    session.submit(vec![stop()]);
    assert_eq!(session.pending_bundle_len(0), 0);
    assert_eq!(session.pending_bundle_len(1), 0);
    assert_eq!(session.pending_bundle_len(2), 1);

    let mut zero = LocalSession::with_input_delay(Game::new(24), PlayerId(0), 0);
    zero.step_tick(&mut events);
    zero.submit(vec![stop()]);
    assert_eq!(zero.pending_bundle_len(0), 1);
    assert_eq!(zero.pending_bundle_len(1), 0);
}
