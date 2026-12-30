//! Relay-only lockstep server: one lobby per process, no simulation. An accept
//! thread feeds a central state thread; each connection has a reader thread
//! (decoding [`ClientMsg`]s) and a writer thread (encoding [`ServerMsg`]s).
//! All lobby, turn and checksum state lives in the central thread.

mod state;
mod turns;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, Builder};
use std::time::Duration;

use hf_sim::Command;

use crate::frame::{read_frame, write_frame};
use crate::protocol::{ClientMsg, LobbySlot, LobbyState, ServerMsg};

/// Wait before retrying a failed `accept` so a persistent error cannot spin.
const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(10);

/// First slot id handed to a spectator; player seats are `0..MAX_PLAYERS`.
pub const SPECTATOR_SLOT_BASE: u8 = 200;

/// Events handled by the central state thread.
enum Event {
    NewConnection(TcpStream),
    Message(u64, ClientMsg),
    Closed(u64),
    DropSlot(u8, u32),
    Stop,
}

/// Handle to a running relay. Dropping it performs a best-effort shutdown.
pub struct ServerHandle {
    /// Port the listener is bound to (the resolved port when 0 was requested).
    pub local_port: u16,
    events: Sender<Event>,
    stop: Arc<AtomicBool>,
}

impl ServerHandle {
    /// Drop `slot` for the current and future turns and free its lobby seat.
    /// Ignored for unknown, empty, AI-controlled or already dropped slots.
    pub fn drop_slot(&self, slot: u8, turn: u32) {
        let _ = self.events.send(Event::DropSlot(slot, turn));
    }

    /// Best-effort shutdown of the listener, the central loop and all sockets.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.events.send(Event::Stop);
        let addr = SocketAddr::from(([127, 0, 0, 1], self.local_port));
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(200));
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Binds `0.0.0.0:port` (0 picks an ephemeral port) and starts the relay.
pub fn start_server(port: u16) -> io::Result<ServerHandle> {
    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port)))?;
    let local_port = listener.local_addr()?.port();
    let (events, inbox) = mpsc::channel::<Event>();
    let stop = Arc::new(AtomicBool::new(false));
    let (accept_events, accept_stop) = (events.clone(), Arc::clone(&stop));
    Builder::new().spawn(move || accept_loop(listener, accept_events, accept_stop))?;
    let state_events = events.clone();
    Builder::new().spawn(move || state_loop(inbox, state_events))?;
    Ok(ServerHandle {
        local_port,
        events,
        stop,
    })
}

fn accept_loop(listener: TcpListener, events: Sender<Event>, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        let Ok((stream, _peer)) = listener.accept() else {
            thread::sleep(ACCEPT_ERROR_BACKOFF);
            continue;
        };
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if stream.set_nodelay(true).is_err() {
            continue;
        }
        if events.send(Event::NewConnection(stream)).is_err() {
            break;
        }
    }
}

fn state_loop(inbox: Receiver<Event>, events: Sender<Event>) {
    let mut state = ServerState::new();
    while let Ok(event) = inbox.recv() {
        match event {
            Event::NewConnection(stream) => state.accept(stream, &events),
            Event::Message(conn_id, msg) => state.on_message(conn_id, msg),
            Event::Closed(conn_id) => state.on_closed(conn_id),
            Event::DropSlot(slot, turn) => state.drop_slot(slot, turn),
            Event::Stop => break,
        }
    }
}

fn writer_loop(mut stream: TcpStream, rx: Receiver<ServerMsg>) {
    while let Ok(msg) = rx.recv() {
        if write_frame(&mut stream, &msg).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}

fn reader_loop(mut stream: TcpStream, conn_id: u64, events: Sender<Event>) {
    while let Ok(msg) = read_frame::<_, ClientMsg>(&mut stream) {
        if events.send(Event::Message(conn_id, msg)).is_err() {
            break;
        }
    }
    let _ = events.send(Event::Closed(conn_id));
}

/// A welcomed connection's outbound queue and its fixed seat, if welcomed.
struct Conn {
    tx: Sender<ServerMsg>,
    slot: Option<u8>,
}

/// Per-seat reconnect and lockstep bookkeeping.
#[derive(Clone, Default)]
struct Seat {
    token: u32,
    conn: Option<u64>,
    dropped_at: Option<u32>,
}

/// Everything the central thread owns. Fields are private to the `server`
/// module so the child modules can implement the protocol on this one type.
struct ServerState {
    conns: BTreeMap<u64, Conn>,
    seats: Vec<Seat>,
    /// Active spectating connection slots, all `>= SPECTATOR_SLOT_BASE`.
    spectators: BTreeSet<u8>,
    lobby: LobbyState,
    defaults: Vec<LobbySlot>,
    /// `(next connection id, next token, seed counter)`.
    ids: (u64, u32, u64),
    seed: u64,
    data_hash: Option<u64>,
    current_turn: u32,
    history: Vec<(u32, Vec<(u8, Command)>)>,
    pending: BTreeMap<u32, BTreeMap<u8, Vec<Command>>>,
    checksums: BTreeMap<u32, u64>,
    desyncs: BTreeSet<u32>,
}
