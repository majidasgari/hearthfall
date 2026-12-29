//! Headless deterministic network matches: the `--demo net` run, the
//! `--net-host`/`--net-connect` scripted smoke runs and the desync dump.

use std::time::{Duration, Instant};

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_data::{data_hash, load_default};
use hf_net::client::NetClient;
use hf_net::protocol::{ClientMsg, LobbySettings, LobbyState, MAX_PLAYERS, ServerMsg};
use hf_net::server::start_server;
use hf_net::session::{NetSession, NetStatus};
use hf_sim::{Command, SimEvent, World};

/// Turns the scripted smoke runs play before printing their summary.
pub const NET_MATCH_TURNS: u32 = 500;
/// Input delay used by the scripted smoke runs and the client UI.
pub const NET_INPUT_DELAY: u32 = 2;
/// Overall deadline for a scripted network run.
const RUN_DEADLINE: Duration = Duration::from_secs(120);
/// Turns between scripted Move orders.
const SCRIPT_EVERY: u32 = 10;

/// Data hash of the embedded definitions (0 when they fail to load).
pub fn data_hash_or_zero() -> u64 {
    load_default().map(|data| data_hash(&data)).unwrap_or(0)
}

/// Base tile of `slot` on the 64x64 default world.
fn base_tile(slot: u8) -> Tile {
    Tile {
        x: 8 + u16::from(slot % 4) * 12,
        y: 10 + u16::from(slot / 4) * 28,
    }
}

/// The shared starting world for every peer: a hall and two settlers per slot.
/// Depends only on the seed, so every client builds the same world.
pub fn net_game(seed: u64) -> Game {
    let mut world = World::new(seed);
    let hall = world.data.building_key("hall");
    let settler = world.data.unit_key("settler");
    for slot in 0..MAX_PLAYERS as u8 {
        let base = base_tile(slot);
        if let Some(def) = hall {
            let _ = world.spawn_building(def, PlayerId(slot), base);
        }
        if let Some(def) = settler {
            for step in 0..2u16 {
                let pos = Pos::new(
                    i32::from(base.x + 1 + step) * 1000 + 500,
                    i32::from(base.y + 3) * 1000 + 500,
                );
                let _ = world.spawn_unit(def, PlayerId(slot), pos);
            }
        }
    }
    Game::from_world(world)
}

fn own_units(world: &World, slot: u8) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|entity| entity.owner == PlayerId(slot) && entity.unit.is_some())
        .map(|entity| entity.id)
        .collect()
}

/// Writes the plain-text desync dump to `logs/desync_<turn>_slot<slot>.txt`.
pub fn write_desync_dump(world: &World, turn: u32, slot: u8) {
    let dir = std::path::Path::new("logs");
    if let Err(error) = std::fs::create_dir_all(dir) {
        eprintln!("cannot create logs directory: {error}");
        return;
    }
    let path = dir.join(format!("desync_{turn}_slot{slot}.txt"));
    let text = format!(
        "turn {turn}\nslot {slot}\nchecksum {}\n{world:#?}\n",
        world.checksum()
    );
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("cannot write {}: {error}", path.display());
    }
}

/// Where the scripted Move orders send a slot's own units, alternating per window.
fn scripted_target(slot: u8, window: u32) -> Pos {
    let base = base_tile(slot);
    let (dx, dy) = if window.is_multiple_of(2) {
        (5, 4)
    } else {
        (1, 6)
    };
    Pos::new(
        (i32::from(base.x) + dx) * 1000 + 500,
        (i32::from(base.y) + dy) * 1000 + 500,
    )
}

/// One scripted peer: connect, auto-ready, host sends settings and Start.
pub(crate) struct Peer {
    pub(crate) client: NetClient,
    pub(crate) slot: u8,
    is_host: bool,
    ready_sent: bool,
    settings_sent: bool,
    start_sent: bool,
    lobby: Option<LobbyState>,
    pub(crate) seed: Option<u64>,
    error: Option<String>,
}

impl Peer {
    pub(crate) fn connect(
        addr: &str,
        name: &str,
        hash: u64,
        is_host: bool,
    ) -> Result<Self, String> {
        let (client, slot) = NetClient::connect(addr, name, hash)
            .map_err(|error| format!("connect {addr}: {error}"))?;
        Ok(Self {
            client,
            slot,
            is_host,
            ready_sent: false,
            settings_sent: false,
            start_sent: false,
            lobby: None,
            seed: None,
            error: None,
        })
    }

    pub(crate) fn pump(&mut self) {
        for message in self.client.poll() {
            match message {
                ServerMsg::Lobby { state } => self.lobby = Some(state),
                ServerMsg::Start { seed, .. } => self.seed = Some(seed),
                ServerMsg::Reject { reason } => {
                    self.error = Some(format!("server rejected: {reason:?}"));
                }
                _ => {}
            }
        }
    }

    pub(crate) fn drive_lobby(&mut self) {
        if !self.ready_sent && self.client.send(&ClientMsg::Ready { ready: true }).is_ok() {
            self.ready_sent = true;
        }
        if !self.is_host {
            return;
        }
        if !self.settings_sent
            && self
                .client
                .send(&ClientMsg::SetSettings {
                    settings: LobbySettings::default(),
                })
                .is_ok()
        {
            self.settings_sent = true;
        }
        if self.start_sent {
            return;
        }
        let all_ready = self.lobby.as_ref().is_some_and(|lobby| {
            let humans: Vec<_> = lobby
                .slots
                .iter()
                .filter(|slot| slot.occupied && !slot.ai)
                .collect();
            // Scripted smoke runs wait for a second human before the host starts.
            humans.len() >= 2 && humans.iter().all(|slot| slot.ready)
        });
        if all_ready && self.client.send(&ClientMsg::StartRequest).is_ok() {
            self.start_sent = true;
        }
    }
}

/// Pumps peers until all of them received `Start`.
pub(crate) fn wait_for_start(peers: &mut [Peer], deadline: Instant) -> Result<(), String> {
    loop {
        for peer in peers.iter_mut() {
            peer.pump();
            peer.drive_lobby();
        }
        if let Some(error) = peers.iter().find_map(|peer| peer.error.clone()) {
            return Err(error);
        }
        if peers.iter().all(|peer| peer.seed.is_some()) {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("timed out waiting for the match to start".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Submits this turn window's scripted Move if it has not been sent yet.
fn scripted_submit(
    session: &mut NetSession,
    units: &[EntityId],
    slot: u8,
    last_window: &mut Option<u32>,
) {
    if session.tick_in_turn() != 0 {
        return;
    }
    let turn = session.turn();
    let window = turn / SCRIPT_EVERY;
    if !turn.is_multiple_of(SCRIPT_EVERY) || *last_window == Some(window) {
        return;
    }
    *last_window = Some(window);
    session.submit(vec![Command::Move {
        units: units.to_vec(),
        to: scripted_target(slot, window),
        queue: false,
    }]);
}

fn check_desync(session: &NetSession, slot: u8) -> Result<(), String> {
    if let NetStatus::Desync(turn) = session.status() {
        write_desync_dump(session.world(), turn, slot);
        return Err(format!("desync at turn {turn} (slot {slot})"));
    }
    Ok(())
}

/// Drives one peer to `target` turns, pumping its connection every turn.
fn drive_peer(
    session: &mut NetSession,
    units: &[EntityId],
    slot: u8,
    target: u32,
    deadline: Instant,
) -> Result<(u32, u64), String> {
    let mut events: Vec<SimEvent> = Vec::new();
    let mut last_window = None;
    loop {
        let messages = session.client_mut().poll();
        session.handle_messages(messages);
        check_desync(session, slot)?;
        if session.turn() >= target {
            return Ok((session.turn(), session.world().checksum()));
        }
        scripted_submit(session, units, slot, &mut last_window);
        let ran = session.advance_turn(&mut events);
        if Instant::now() > deadline {
            return Err(format!(
                "timed out at turn {} tick {}",
                session.turn(),
                session.tick_in_turn()
            ));
        }
        if !ran {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn start_session(seed: u64, slot: u8, client: NetClient) -> (NetSession, Vec<EntityId>) {
    let game = net_game(seed);
    let units = own_units(&game.world, slot);
    let session = NetSession::new(game, slot, NET_INPUT_DELAY, client);
    (session, units)
}

pub(crate) fn finish_session(
    seed: u64,
    slot: u8,
    client: NetClient,
    target: u32,
) -> Result<(u32, u64), String> {
    let (mut session, units) = start_session(seed, slot, client);
    let deadline = Instant::now() + RUN_DEADLINE;
    drive_peer(&mut session, &units, slot, target, deadline)
}

/// Runs a scripted in-process two-client match and returns `(turn, checksum)`.
pub fn demo_net_match() -> Result<(u32, u64), String> {
    let server = start_server(0).map_err(|error| format!("server: {error}"))?;
    let addr = format!("127.0.0.1:{}", server.local_port);
    let hash = data_hash_or_zero();
    let host = Peer::connect(&addr, "Host", hash, true)?;
    let guest = Peer::connect(&addr, "Guest", hash, false)?;
    let mut peers = [host, guest];
    wait_for_start(&mut peers, Instant::now() + Duration::from_secs(30))?;
    let [host, guest] = peers;
    let seed = host.seed.ok_or("host never received Start")?;
    let guest_seed = guest.seed.ok_or("guest never received Start")?;
    if seed != guest_seed {
        return Err(format!(
            "peers received different seeds: {seed} != {guest_seed}"
        ));
    }
    let (first, first_units) = start_session(seed, host.slot, host.client);
    let (second, second_units) = start_session(seed, guest.slot, guest.client);
    let mut sessions = [first, second];
    let slots = [host.slot, guest.slot];
    let units = [first_units, second_units];
    let mut last_windows = [None, None];
    let mut events: Vec<SimEvent> = Vec::new();
    let deadline = Instant::now() + RUN_DEADLINE;
    loop {
        for (index, session) in sessions.iter_mut().enumerate() {
            let messages = session.client_mut().poll();
            session.handle_messages(messages);
            check_desync(session, slots[index])?;
        }
        if sessions
            .iter()
            .all(|session| session.turn() >= NET_MATCH_TURNS)
        {
            break;
        }
        let mut progressed = false;
        for (index, session) in sessions.iter_mut().enumerate() {
            if session.turn() >= NET_MATCH_TURNS {
                continue;
            }
            scripted_submit(
                session,
                &units[index],
                slots[index],
                &mut last_windows[index],
            );
            if session.advance_turn(&mut events) {
                progressed = true;
            }
        }
        if Instant::now() > deadline {
            return Err(format!(
                "timed out at turns {}/{}",
                sessions[0].turn(),
                sessions[1].turn()
            ));
        }
        if !progressed {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let checksum = sessions[0].world().checksum();
    let other = sessions[1].world().checksum();
    if checksum != other {
        write_desync_dump(sessions[0].world(), sessions[0].turn(), slots[0]);
        write_desync_dump(sessions[1].world(), sessions[1].turn(), slots[1]);
        return Err(format!(
            "checksum mismatch at the end: {checksum} != {other}"
        ));
    }
    drop(server);
    Ok((sessions[0].turn(), checksum))
}

/// Entry point for `--demo net`: prints the summary line, returns the exit code.
pub fn run_demo_net() -> i32 {
    match demo_net_match() {
        Ok((turn, checksum)) => {
            println!("demo net: turn {turn} checksum {checksum}");
            0
        }
        Err(error) => {
            eprintln!("demo net failed: {error}");
            1
        }
    }
}
