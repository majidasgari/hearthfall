//! Reconnect with Catchup fast-forward and late spectator over the real relay.

use std::thread;
use std::time::{Duration, Instant};

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, TURN_TICKS, Tile};
use hf_data::{data_hash, load_default};
use hf_net::client::NetClient;
use hf_net::protocol::{ClientMsg, LobbySettings, LobbyState, ServerMsg};
use hf_net::server::{ServerHandle, start_server};
use hf_net::session::{NetSession, NetStatus};
use hf_sim::{Command, World};

const TARGET_TURNS: u32 = 120;
const INPUT_DELAY: u32 = 2;
const HOST_SPAWN: Pos = Pos::tile_center(Tile { x: 20, y: 20 });
const GUEST_SPAWN: Pos = Pos::tile_center(Tile { x: 30, y: 30 });
const HOST_TARGET: Pos = Pos::tile_center(Tile { x: 24, y: 24 });
const GUEST_TARGET: Pos = Pos::tile_center(Tile { x: 35, y: 35 });

struct Sim {
    _server: ServerHandle,
    a: NetSession,
    b: Option<NetSession>,
    host_ids: Vec<EntityId>,
    guest_ids: Vec<EntityId>,
    last_a: Option<u32>,
    last_b: Option<u32>,
    addr: String,
    hash: u64,
    seed: u64,
    guest_slot: u8,
    guest_token: u32,
}

/// Starts a relay, completes the lobby flow and builds both sessions.
fn start_match() -> Sim {
    let server = start_server(0).expect("relay binds an ephemeral port");
    let data = load_default().expect("default game data loads");
    let hash = data_hash(&data);
    let addr = format!("127.0.0.1:{}", server.local_port);
    let (mut host, host_slot) = NetClient::connect(&addr, "Host", hash).expect("host connects");
    let (mut guest, guest_slot) = NetClient::connect(&addr, "Guest", hash).expect("guest connects");
    let guest_token = guest.token();
    assert_eq!((host_slot, guest_slot), (0, 1));
    let deadline = Instant::now() + Duration::from_secs(10);
    wait_lobby(&mut host, deadline, |_| true);
    wait_lobby(&mut guest, deadline, |_| true);
    let settings = ClientMsg::SetSettings {
        settings: LobbySettings::default(),
    };
    host.send(&settings).expect("host sends SetSettings");
    host.send(&ClientMsg::Ready { ready: true })
        .expect("host sends Ready");
    guest
        .send(&ClientMsg::Ready { ready: true })
        .expect("guest sends Ready");
    wait_lobby(&mut host, deadline, both_ready);
    wait_lobby(&mut guest, deadline, both_ready);
    host.send(&ClientMsg::StartRequest)
        .expect("host sends StartRequest");
    let seed = wait_start(&mut host, deadline);
    assert_eq!(wait_start(&mut guest, deadline), seed);
    let (world_a, host_ids, _) = build_world(seed);
    let (world_b, _, guest_ids) = build_world(seed);
    Sim {
        _server: server,
        a: NetSession::new(Game::from_world(world_a), host_slot, INPUT_DELAY, host),
        b: Some(NetSession::new(
            Game::from_world(world_b),
            guest_slot,
            INPUT_DELAY,
            guest,
        )),
        host_ids,
        guest_ids,
        last_a: None,
        last_b: None,
        addr,
        hash,
        seed,
        guest_slot,
        guest_token,
    }
}

fn both_ready(state: &LobbyState) -> bool {
    state.slots.len() >= 2
        && state.slots[0].occupied
        && state.slots[1].occupied
        && state.slots[0].ready
        && state.slots[1].ready
}

fn wait_msg<F: FnMut(&ServerMsg) -> bool>(
    client: &mut NetClient,
    deadline: Instant,
    what: &str,
    mut want: F,
) -> ServerMsg {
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

fn wait_lobby<F: FnMut(&LobbyState) -> bool>(
    client: &mut NetClient,
    deadline: Instant,
    mut want: F,
) -> LobbyState {
    match wait_msg(client, deadline, "Lobby", |msg| match msg {
        ServerMsg::Lobby { state } => want(state),
        _ => false,
    }) {
        ServerMsg::Lobby { state } => state,
        other => panic!("expected Lobby, got {other:?}"),
    }
}

fn wait_start(client: &mut NetClient, deadline: Instant) -> u64 {
    match wait_msg(client, deadline, "Start", |msg| {
        matches!(msg, ServerMsg::Start { .. })
    }) {
        ServerMsg::Start { seed, .. } => seed,
        other => panic!("expected Start, got {other:?}"),
    }
}

fn build_world(seed: u64) -> (World, Vec<EntityId>, Vec<EntityId>) {
    let mut world = World::new(seed);
    let settler = world.data.unit_key("settler").expect("settler def");
    let host = world
        .spawn_unit(settler, PlayerId(0), HOST_SPAWN)
        .expect("host settler");
    let guest = world
        .spawn_unit(settler, PlayerId(1), GUEST_SPAWN)
        .expect("guest settler");
    (world, vec![host], vec![guest])
}

fn pump(session: &mut NetSession) {
    let msgs = session.client_mut().poll();
    session.handle_messages(msgs);
}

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

fn assert_no_desync(session: &NetSession) {
    if let NetStatus::Desync(turn) = session.status() {
        panic!("session reported a desync at turn {turn}");
    }
}

fn assert_contiguous_history(session: &NetSession) {
    let history = session.history();
    assert_eq!(history.len(), session.turn() as usize);
    for (index, (turn, _)) in history.iter().enumerate() {
        assert_eq!(*turn, index as u32, "gap in history");
    }
}

impl Sim {
    /// Advances the active sessions until each reaches `target`.
    fn drive(&mut self, target: u32) {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut events = Vec::new();
        loop {
            pump(&mut self.a);
            assert_no_desync(&self.a);
            let mut advanced = false;
            if self.a.turn() < target {
                scripted_submit(&mut self.a, &self.host_ids, &mut self.last_a, HOST_TARGET);
                advanced |= self.a.advance_turn(&mut events);
            }
            let mut done = self.a.turn() >= target;
            if let Some(b) = self.b.as_mut() {
                pump(b);
                assert_no_desync(b);
                if b.turn() < target {
                    scripted_submit(b, &self.guest_ids, &mut self.last_b, GUEST_TARGET);
                    advanced |= b.advance_turn(&mut events);
                }
                done &= b.turn() >= target;
            }
            if done {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "match stalled at turn {}",
                self.a.turn()
            );
            if !advanced {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Pump `session` until it reaches at least `turn`.
    fn wait_turn(session: &mut NetSession, turn: u32, what: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while session.turn() < turn {
            pump(session);
            assert!(Instant::now() < deadline, "{what} did not catch up");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

#[test]
fn disconnected_seat_stalls_and_reconnecting_client_resumes_in_lockstep() {
    let mut sim = start_match();
    sim.drive(30);
    let b = sim.b.as_ref().expect("guest session");
    assert_eq!((sim.a.turn(), b.turn()), (30, 30));
    // The disconnected seat stays required: the relay broadcasts Waiting and
    // lockstep stalls once the already-buffered in-flight turns are consumed.
    sim.b = None;
    let stall_deadline = Instant::now() + Duration::from_millis(400);
    let mut events = Vec::new();
    loop {
        pump(&mut sim.a);
        assert_no_desync(&sim.a);
        if sim.a.turn() < TARGET_TURNS {
            scripted_submit(&mut sim.a, &sim.host_ids, &mut sim.last_a, HOST_TARGET);
            let _ = sim.a.advance_turn(&mut events);
        }
        if Instant::now() >= stall_deadline {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let stalled_turn = sim.a.turn();
    assert!(
        (30..=30 + INPUT_DELAY).contains(&stalled_turn),
        "host advanced to {stalled_turn} while guest seat was disconnected"
    );
    assert_eq!(sim.a.status(), NetStatus::Waiting(sim.guest_slot));
    let (back_client, back_slot) =
        NetClient::connect_with_token(&sim.addr, "Guest", sim.hash, Some(sim.guest_token))
            .expect("guest reconnects with token");
    assert_eq!(back_slot, sim.guest_slot);
    let (world_back, _, _) = build_world(sim.seed);
    let mut b = NetSession::new(
        Game::from_world(world_back),
        back_slot,
        INPUT_DELAY,
        back_client,
    );
    Sim::wait_turn(&mut b, stalled_turn, "guest");
    let caught_up = b.turn();
    assert_eq!(caught_up, stalled_turn);
    assert_eq!(b.tick_in_turn(), 0);
    assert_eq!(b.world().tick, caught_up * TURN_TICKS);
    assert_contiguous_history(&b);
    sim.b = Some(b);
    // Resume lockstep with both sessions live until turn 120.
    sim.drive(TARGET_TURNS);
    let b = sim.b.as_ref().expect("guest session");
    assert_eq!((sim.a.turn(), b.turn()), (TARGET_TURNS, TARGET_TURNS));
    assert_eq!(
        (sim.a.world().tick, b.world().tick),
        (TARGET_TURNS * TURN_TICKS, TARGET_TURNS * TURN_TICKS)
    );
    assert_eq!(
        sim.a.world().checksum(),
        b.world().checksum(),
        "reconnected guest diverged"
    );
    assert_contiguous_history(&sim.a);
    assert_contiguous_history(b);
}

#[test]
fn late_spectator_catches_up_and_reaches_the_same_checksum() {
    let mut sim = start_match();
    sim.drive(40);
    assert_eq!(sim.a.turn(), 40);
    let (spec_client, spec_slot) =
        NetClient::connect(&sim.addr, "Watcher", sim.hash).expect("spectator connects after Start");
    assert!(spec_slot >= 200, "spectator slot was {spec_slot}");
    let (world_s, _, _) = build_world(sim.seed);
    let mut spec = NetSession::new(
        Game::from_world(world_s),
        spec_slot,
        INPUT_DELAY,
        spec_client,
    );
    Sim::wait_turn(&mut spec, 40, "spectator");
    assert!(spec.history().len() >= 40, "catchup missing early bundles");
    assert_contiguous_history(&spec);
    assert_eq!(spec.tick_in_turn(), 0);
    assert_eq!(spec.world().tick, spec.turn() * TURN_TICKS);

    // The relay must ignore everything a spectator sends besides Ping/Chat/Leave.
    let turn = spec.turn();
    for msg in [
        ClientMsg::SetSlot { slot: 0 },
        ClientMsg::SetSettings {
            settings: LobbySettings::default(),
        },
        ClientMsg::Ready { ready: true },
        ClientMsg::StartRequest,
        ClientMsg::TurnCommands {
            turn,
            cmds: vec![Command::Stop { units: Vec::new() }],
        },
        ClientMsg::Checksum { turn: 0, hash: 0 },
        ClientMsg::Ping { id: 77, time_ms: 5 },
    ] {
        spec.client_mut().send(&msg).expect("spectator raw send");
    }

    // Drive host, guest and the spectator live to turn 120.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut events = Vec::new();
    loop {
        let b = sim.b.as_mut().expect("guest session");
        pump(&mut sim.a);
        pump(b);
        pump(&mut spec);
        for session in [&sim.a, &*b, &spec] {
            assert_no_desync(session);
        }
        scripted_submit(&mut sim.a, &sim.host_ids, &mut sim.last_a, HOST_TARGET);
        scripted_submit(b, &sim.guest_ids, &mut sim.last_b, GUEST_TARGET);
        let mut advanced = false;
        if sim.a.turn() < TARGET_TURNS {
            advanced |= sim.a.advance_turn(&mut events);
        }
        if b.turn() < TARGET_TURNS {
            advanced |= b.advance_turn(&mut events);
        }
        if spec.turn() < TARGET_TURNS {
            advanced |= spec.advance_turn(&mut events);
        }
        let done =
            sim.a.turn() >= TARGET_TURNS && b.turn() >= TARGET_TURNS && spec.turn() >= TARGET_TURNS;
        if done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "spectator match stalled: a {}, b {}, spec {}",
            sim.a.turn(),
            b.turn(),
            spec.turn()
        );
        if !advanced {
            thread::sleep(Duration::from_millis(1));
        }
    }
    let b = sim.b.as_ref().expect("guest session");
    assert_eq!(spec.turn(), TARGET_TURNS);
    assert_eq!(spec.world().tick, TARGET_TURNS * TURN_TICKS);
    assert_eq!(
        spec.world().checksum(),
        sim.a.world().checksum(),
        "spectator diverged from the players"
    );
    assert_eq!(sim.a.world().checksum(), b.world().checksum());
    assert_contiguous_history(&spec);
}
