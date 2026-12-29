//! Shared helpers for the relay server integration tests.
#![allow(dead_code)]

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use hf_net::frame::{FrameError, read_frame, write_frame};
use hf_net::protocol::{
    ChatScope, ClientMsg, LobbySettings, LobbyState, PROTOCOL_VERSION, RejectReason, ServerMsg,
};
use hf_net::server::{ServerHandle, start_server};
use hf_sim::{Command, EntityId, Pos};

pub const WAIT: Duration = Duration::from_secs(2);
pub const QUIET: Duration = Duration::from_millis(120);
pub const HASH: u64 = 0x5EED;

pub fn connect(handle: &ServerHandle) -> TcpStream {
    let addr = SocketAddr::from(([127, 0, 0, 1], handle.local_port));
    let stream = TcpStream::connect_timeout(&addr, WAIT).expect("connect");
    stream.set_nodelay(true).expect("nodelay");
    stream.set_read_timeout(Some(WAIT)).expect("read timeout");
    stream
}
pub fn send(stream: &mut TcpStream, msg: &ClientMsg) {
    write_frame(stream, msg).expect("write frame");
}
pub fn recv(stream: &mut TcpStream) -> ServerMsg {
    read_frame(stream).expect("read frame")
}
pub fn hello_with(protocol: u32, hash: u64, name: &str, token: Option<u32>) -> ClientMsg {
    ClientMsg::Hello {
        protocol,
        data_hash: hash,
        name: name.into(),
        token,
    }
}
pub fn hello(name: &str, token: Option<u32>) -> ClientMsg {
    hello_with(PROTOCOL_VERSION, HASH, name, token)
}
pub fn turn_msg(turn: u32, cmds: Vec<Command>) -> ClientMsg {
    ClientMsg::TurnCommands { turn, cmds }
}
pub fn bundle(turn: u32, cmds: Vec<(u8, Command)>) -> ServerMsg {
    ServerMsg::TurnBundle { turn, cmds }
}
pub fn heard(from: u8, scope: ChatScope, text: &str) -> ServerMsg {
    ServerMsg::Chat {
        from,
        scope,
        text: text.into(),
    }
}
pub fn ping_ok(stream: &mut TcpStream, id: u32, time_ms: u32) {
    send(stream, &ClientMsg::Ping { id, time_ms });
    assert_eq!(recv(stream), ServerMsg::Pong { id, time_ms });
}
pub fn move_cmd(x: i32) -> Command {
    let units = vec![EntityId {
        index: 1,
        generation: 1,
    }];
    Command::Move {
        units,
        to: Pos::new(x, 0),
        queue: false,
    }
}
pub fn welcome(stream: &mut TcpStream) -> (u8, u32) {
    match recv(stream) {
        ServerMsg::Welcome { slot, token } => (slot, token),
        other => panic!("expected Welcome, got {other:?}"),
    }
}
pub fn lobby(stream: &mut TcpStream) -> LobbyState {
    match recv(stream) {
        ServerMsg::Lobby { state } => state,
        other => panic!("expected Lobby, got {other:?}"),
    }
}
pub fn start(stream: &mut TcpStream) -> (LobbySettings, u64) {
    match recv(stream) {
        ServerMsg::Start { settings, seed } => (settings, seed),
        other => panic!("expected Start, got {other:?}"),
    }
}
pub fn reject(stream: &mut TcpStream) -> RejectReason {
    match recv(stream) {
        ServerMsg::Reject { reason } => reason,
        other => panic!("expected Reject, got {other:?}"),
    }
}
/// Connects, says Hello and consumes Welcome and the join Lobby.
pub fn join(handle: &ServerHandle, name: &str) -> (TcpStream, u8, u32) {
    let mut stream = connect(handle);
    send(&mut stream, &hello(name, None));
    let (slot, token) = welcome(&mut stream);
    let state = lobby(&mut stream);
    assert_ne!(token, 0);
    assert!(state.slots[slot as usize].occupied);
    (stream, slot, token)
}
/// Asserts that the relay closed the connection (not merely went quiet).
pub fn assert_closed(stream: &mut TcpStream) {
    match read_frame::<_, ServerMsg>(stream) {
        Ok(other) => panic!("expected a closed connection, got {other:?}"),
        Err(FrameError::Io(err))
            if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
        {
            panic!("connection was not closed");
        }
        Err(_) => {}
    }
}
/// Asserts that no message arrives within `QUIET`.
pub fn quiet(stream: &mut TcpStream) {
    stream.set_read_timeout(Some(QUIET)).expect("timeout");
    let got = read_frame::<_, ServerMsg>(stream);
    stream.set_read_timeout(Some(WAIT)).expect("timeout");
    assert!(got.is_err(), "unexpected message: {got:?}");
}
/// A server with two welcomed, ready clients and a match whose turn is 0.
pub fn started_pair() -> (ServerHandle, TcpStream, TcpStream) {
    let handle = start_server(0).expect("bind");
    let (mut host, _, _) = join(&handle, "Alice");
    let (mut guest, _, _) = join(&handle, "Bob");
    assert_eq!(lobby(&mut host).slots[1].name, "Bob");
    send(&mut host, &ClientMsg::Ready { ready: true });
    send(&mut guest, &ClientMsg::Ready { ready: true });
    for stream in [&mut host, &mut guest] {
        let _ = lobby(stream);
        let state = lobby(stream);
        assert!(state.slots[0].ready && state.slots[1].ready);
    }
    send(&mut host, &ClientMsg::StartRequest);
    let (settings, seed) = start(&mut host);
    let (guest_settings, guest_seed) = start(&mut guest);
    assert_eq!((guest_settings, guest_seed), (settings.clone(), seed));
    for stream in [&mut host, &mut guest] {
        assert!(lobby(stream).in_progress);
    }
    (handle, host, guest)
}
