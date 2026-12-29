//! Acceptance test for lockstep multiplayer over the real relay: two clients
//! play a match to 500 turns, and a tampered world raises a checksum desync.

use std::thread;
use std::time::{Duration, Instant};

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, TURN_TICKS, Tile};
use hf_data::{data_hash, load_default};
use hf_net::client::NetClient;
use hf_net::protocol::{ClientMsg, LobbySettings, LobbyState, ServerMsg};
use hf_net::server::{ServerHandle, start_server};
use hf_net::session::{NetSession, NetStatus, StepOutcome};
use hf_sim::{Command, World};

const TARGET_TURNS: u32 = 500;
const INPUT_DELAY: u32 = 2;
const HOST_SPAWN: Pos = Pos::tile_center(Tile { x: 20, y: 20 });
const GUEST_SPAWN: Pos = Pos::tile_center(Tile { x: 30, y: 30 });
const HOST_TARGET: Pos = Pos::tile_center(Tile { x: 24, y: 24 });
const GUEST_TARGET: Pos = Pos::tile_center(Tile { x: 35, y: 35 });

/// A relay with two connected clients that already completed the lobby flow
/// and received the same `Start`.
struct Match {
    _server: ServerHandle,
    host: NetClient,
    guest: NetClient,
    host_slot: u8,
    guest_slot: u8,
    seed: u64,
}

/// Starts a fresh relay, connects "Host" then "Guest", readies both, has the
/// host start the match and waits for both `Start` messages.
fn start_match() -> Match {
    let server = start_server(0).expect("relay binds an ephemeral port");
    let data = load_default().expect("default game data loads");
    let hash = data_hash(&data);
    let addr = format!("127.0.0.1:{}", server.local_port);
    let (mut host, host_slot) = NetClient::connect(&addr, "Host", hash).expect("host connects");
    let (mut guest, guest_slot) = NetClient::connect(&addr, "Guest", hash).expect("guest connects");
    assert_ne!(host_slot, guest_slot, "clients must get different seats");
    assert_eq!(host_slot, 0, "the first client is host slot 0");
    assert_eq!(guest_slot, 1, "the second client is guest slot 1");

    let deadline = Instant::now() + Duration::from_secs(10);
    wait_lobby(&mut host, deadline, "host initial lobby", |_| true);
    wait_lobby(&mut guest, deadline, "guest initial lobby", |_| true);
    host.send(&ClientMsg::SetSettings {
        settings: LobbySettings::default(),
    })
    .expect("host sends SetSettings");
    host.send(&ClientMsg::Ready { ready: true })
        .expect("host sends Ready");
    guest
        .send(&ClientMsg::Ready { ready: true })
        .expect("guest sends Ready");
    wait_lobby(&mut host, deadline, "host ready lobby", both_ready);
    wait_lobby(&mut guest, deadline, "guest ready lobby", both_ready);

    host.send(&ClientMsg::StartRequest)
        .expect("host sends StartRequest");
    let (host_settings, host_seed) = wait_start(&mut host, deadline);
    let (guest_settings, guest_seed) = wait_start(&mut guest, deadline);
    assert_eq!(
        host_settings, guest_settings,
        "both clients must receive the same settings"
    );
    assert_eq!(
        host_settings,
        LobbySettings::default(),
        "the host's settings must reach Start"
    );
    assert_eq!(
        host_seed, guest_seed,
        "both clients must receive the same seed"
    );
    Match {
        _server: server,
        host,
        guest,
        host_slot,
        guest_slot,
        seed: host_seed,
    }
}

fn both_ready(state: &LobbyState) -> bool {
    state.slots.len() >= 2
        && state.slots[0].occupied
        && state.slots[1].occupied
        && state.slots[0].ready
        && state.slots[1].ready
}

fn wait_msg<F>(client: &mut NetClient, deadline: Instant, what: &str, mut want: F) -> ServerMsg
where
    F: FnMut(&ServerMsg) -> bool,
{
    loop {
        for msg in client.poll() {
            if want(&msg) {
                return msg;
            }
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

fn wait_lobby<F>(client: &mut NetClient, deadline: Instant, what: &str, mut want: F) -> LobbyState
where
    F: FnMut(&LobbyState) -> bool,
{
    let msg = wait_msg(client, deadline, what, |msg| match msg {
        ServerMsg::Lobby { state } => want(state),
        _ => false,
    });
    match msg {
        ServerMsg::Lobby { state } => state,
        other => panic!("expected Lobby for {what}, got {other:?}"),
    }
}

fn wait_start(client: &mut NetClient, deadline: Instant) -> (LobbySettings, u64) {
    let msg = wait_msg(client, deadline, "Start", |msg| {
        matches!(msg, ServerMsg::Start { .. })
    });
    match msg {
        ServerMsg::Start { settings, seed } => (settings, seed),
        other => panic!("expected Start, got {other:?}"),
    }
}

/// Builds the shared starting world: one settler for player 0 and one for
/// player 1. Returns the world and both players' unit ids.
fn build_world(seed: u64) -> (World, Vec<EntityId>, Vec<EntityId>) {
    let mut world = World::new(seed);
    let settler = world
        .data
        .unit_key("settler")
        .expect("default data has a settler");
    let host = world
        .spawn_unit(settler, PlayerId(0), HOST_SPAWN)
        .expect("host settler spawns");
    let guest = world
        .spawn_unit(settler, PlayerId(1), GUEST_SPAWN)
        .expect("guest settler spawns");
    (world, vec![host], vec![guest])
}

/// Polls `session`'s connection and hands every message to the session.
fn pump(session: &mut NetSession) -> Vec<ServerMsg> {
    let msgs = session.client_mut().poll();
    session.handle_messages(msgs.clone());
    msgs
}

/// Submits one scripted `Move` for the current 10-turn window of `session`.
fn scripted_submit(
    session: &mut NetSession,
    units: &[EntityId],
    last_window: &mut Option<u32>,
    target: Pos,
) {
    if session.turn() >= TARGET_TURNS {
        return;
    }
    let window = session.turn() / 10;
    if *last_window == Some(window) {
        return;
    }
    *last_window = Some(window);
    session.submit(vec![Command::Move {
        units: units.to_vec(),
        to: target,
        queue: false,
    }]);
}

fn is_desync(msg: &ServerMsg, turn: u32) -> bool {
    matches!(msg, ServerMsg::Desync { turn: t } if *t == turn)
}

#[test]
fn two_clients_play_five_hundred_turns_in_lockstep() {
    let Match {
        _server,
        host,
        guest,
        host_slot,
        guest_slot,
        seed,
    } = start_match();

    let (world_a, host_ids_a, _) = build_world(seed);
    let (world_b, _, guest_ids_b) = build_world(seed);
    let mut a = NetSession::new(Game::from_world(world_a), host_slot, INPUT_DELAY, host);
    let mut b = NetSession::new(Game::from_world(world_b), guest_slot, INPUT_DELAY, guest);
    let mut events = Vec::new();

    // The guest may execute turns 0 and 1 from the pre-sent submissions while
    // the host has not advanced at all.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut last_host = None;
    let mut last_guest = None;
    while b.turn() < 2 {
        pump(&mut b);
        scripted_submit(&mut b, &guest_ids_b, &mut last_guest, GUEST_TARGET);
        if b.turn() < 2 {
            let before = b.turn();
            if b.advance_turn(&mut events) {
                assert_eq!(b.turn(), before + 1, "one completed turn per advance");
            } else {
                assert!(
                    Instant::now() < deadline,
                    "guest could not finish the pre-sent turns 0 and 1"
                );
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
    assert_eq!(b.turn(), 2, "guest executed exactly the two pre-sent turns");
    assert_eq!(b.tick_in_turn(), 0);
    assert_eq!(b.world().tick, 2 * TURN_TICKS);

    // The host has not advanced, so it has not submitted for turn 2. Give the
    // relay time to deliver anything pending and then check the client refuses
    // to execute the turn without its bundle.
    let blocked_ticks = b.world().tick;
    let blocked_checksum = b.world().checksum();
    for _ in 0..5 {
        pump(&mut b);
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(b.step_tick(&mut events), StepOutcome::WaitingForBundle);
    assert!(!b.advance_turn(&mut events));
    assert_eq!(b.turn(), 2);
    assert_eq!(b.tick_in_turn(), 0);
    assert_eq!(b.world().tick, blocked_ticks);
    assert_eq!(b.world().checksum(), blocked_checksum);

    // Now run both sessions to 500 turns.
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        pump(&mut a);
        pump(&mut b);

        for (name, status) in [("host", a.status()), ("guest", b.status())] {
            if let NetStatus::Desync(turn) = status {
                panic!("{name} reported a desync at turn {turn}");
            }
        }

        scripted_submit(&mut a, &host_ids_a, &mut last_host, HOST_TARGET);
        scripted_submit(&mut b, &guest_ids_b, &mut last_guest, GUEST_TARGET);

        let mut advanced = false;
        if a.turn() < TARGET_TURNS {
            advanced |= a.advance_turn(&mut events);
        }
        if b.turn() < TARGET_TURNS {
            advanced |= b.advance_turn(&mut events);
        }
        if a.turn() >= TARGET_TURNS && b.turn() >= TARGET_TURNS {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "lockstep match stalled at host turn {}, guest turn {}",
            a.turn(),
            b.turn()
        );
        if !advanced {
            thread::sleep(Duration::from_millis(1));
        }
    }

    assert_eq!(a.turn(), TARGET_TURNS);
    assert_eq!(b.turn(), TARGET_TURNS);
    assert_eq!(a.world().tick, 2000);
    assert_eq!(b.world().tick, 2000);
    assert_eq!(
        a.world().checksum(),
        b.world().checksum(),
        "the two worlds diverged after 500 turns"
    );
}

#[test]
fn a_tampered_world_makes_the_relay_report_a_desync() {
    let Match {
        _server,
        host,
        guest,
        host_slot,
        guest_slot,
        seed,
    } = start_match();

    let (world_a, _, _) = build_world(seed);
    let (mut world_b, _, _) = build_world(seed);
    assert_eq!(
        world_a.checksum(),
        world_b.checksum(),
        "identical construction must give identical checksums"
    );
    world_b.players[0].resources[0] = world_b.players[0].resources[0].saturating_add(1);
    assert_ne!(
        world_a.checksum(),
        world_b.checksum(),
        "tampering must change the turn-0 checksum"
    );

    let mut a = NetSession::new(Game::from_world(world_a), host_slot, INPUT_DELAY, host);
    let mut b = NetSession::new(Game::from_world(world_b), guest_slot, INPUT_DELAY, guest);
    let mut events = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut host_saw_desync = false;
    let mut guest_saw_desync = false;
    loop {
        let msgs = pump(&mut a);
        host_saw_desync |= msgs.iter().any(|msg| is_desync(msg, 0));
        let msgs = pump(&mut b);
        guest_saw_desync |= msgs.iter().any(|msg| is_desync(msg, 0));
        if host_saw_desync && guest_saw_desync {
            break;
        }
        if a.turn() < 2 {
            a.advance_turn(&mut events);
        }
        if b.turn() < 2 {
            b.advance_turn(&mut events);
        }
        assert!(
            Instant::now() < deadline,
            "relay did not report the turn-0 desync (host saw it: {host_saw_desync}, \
             guest saw it: {guest_saw_desync})"
        );
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(a.status(), NetStatus::Desync(0));
    assert_eq!(b.status(), NetStatus::Desync(0));
}
