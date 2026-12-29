//! TCP client for the relay protocol: one connection split into a reader
//! thread, a writer thread and the caller's poll loop. The poll loop also
//! drives the automatic ping used for round-trip measurement.

use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::frame::{FrameError, encode_frame, read_frame, write_frame};
use crate::protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg};

/// Minimum time between two automatic pings.
const PING_INTERVAL: Duration = Duration::from_secs(1);
/// Automatic ping ids start above any id a small manual ping is likely to use,
/// so a manual `Pong` is never mistaken for the automatic one.
const AUTO_PING_ID_BASE: u32 = 1 << 31;

/// A client connection to a relay, with buffered incoming messages.
pub struct NetClient {
    /// Kept only so [`Drop`] can shut the socket down.
    stream: TcpStream,
    inbox: Receiver<ServerMsg>,
    writer: Option<Sender<Vec<u8>>>,
    writer_thread: Option<JoinHandle<()>>,
    reader_thread: Option<JoinHandle<()>>,
    connected: Arc<AtomicBool>,
    slot: u8,
    token: u32,
    start: Instant,
    next_ping: Instant,
    next_ping_id: u32,
    /// Id of the last automatic ping that has not been answered yet.
    last_ping: Option<u32>,
    ping_ms: u32,
}

impl NetClient {
    /// Connects to `addr`, sends `Hello` and waits for `Welcome`. Returns the
    /// client and its assigned seat (slot 0 is the host).
    pub fn connect(addr: &str, name: &str, data_hash: u64) -> io::Result<(Self, u8)> {
        Self::connect_with_token(addr, name, data_hash, None)
    }

    /// Like [`NetClient::connect`], but presents `token` to reclaim a seat
    /// after a disconnect.
    pub fn connect_with_token(
        addr: &str,
        name: &str,
        data_hash: u64,
        token: Option<u32>,
    ) -> io::Result<(Self, u8)> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        let mut outbound = &stream;
        write_frame(
            &mut outbound,
            &ClientMsg::Hello {
                protocol: PROTOCOL_VERSION,
                data_hash,
                name: name.to_owned(),
                token,
            },
        )
        .map_err(frame_to_io)?;
        let mut inbound = &stream;
        let first = read_frame::<_, ServerMsg>(&mut inbound).map_err(frame_to_io)?;
        let (slot, seat_token) = match first {
            ServerMsg::Welcome { slot, token } => (slot, token),
            ServerMsg::Reject { reason } => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("rejected: {reason:?}"),
                ));
            }
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unexpected first server frame: {other:?}"),
                ));
            }
        };
        let reader_stream = stream.try_clone()?;
        let writer_stream = stream.try_clone()?;
        let (inbox_tx, inbox) = mpsc::channel::<ServerMsg>();
        let (writer_tx, writer_rx) = mpsc::channel::<Vec<u8>>();
        let connected = Arc::new(AtomicBool::new(true));
        let reader_connected = Arc::clone(&connected);
        let reader = thread::Builder::new()
            .name("hf-net-client-reader".to_owned())
            .spawn(move || reader_loop(reader_stream, inbox_tx, reader_connected));
        let reader_thread = match reader {
            Ok(handle) => handle,
            Err(err) => {
                let _ = stream.shutdown(Shutdown::Both);
                return Err(err);
            }
        };
        let writer_connected = Arc::clone(&connected);
        let writer = thread::Builder::new()
            .name("hf-net-client-writer".to_owned())
            .spawn(move || writer_loop(writer_stream, writer_rx, writer_connected));
        let writer_thread = match writer {
            Ok(handle) => handle,
            Err(err) => {
                let _ = stream.shutdown(Shutdown::Both);
                let _ = reader_thread.join();
                return Err(err);
            }
        };
        let start = Instant::now();
        let client = Self {
            stream,
            inbox,
            writer: Some(writer_tx),
            writer_thread: Some(writer_thread),
            reader_thread: Some(reader_thread),
            connected,
            slot,
            token: seat_token,
            start,
            next_ping: start,
            next_ping_id: AUTO_PING_ID_BASE,
            last_ping: None,
            ping_ms: 0,
        };
        Ok((client, slot))
    }

    /// Drains every message received so far without blocking. Also sends the
    /// automatic `Ping` at most once per second and records the round-trip
    /// time of its `Pong`.
    pub fn poll(&mut self) -> Vec<ServerMsg> {
        let mut messages = Vec::new();
        while let Ok(msg) = self.inbox.try_recv() {
            if let ServerMsg::Pong { id, time_ms } = &msg
                && self.last_ping == Some(*id)
            {
                let elapsed = elapsed_ms(self.start);
                self.ping_ms = elapsed.saturating_sub(*time_ms);
                self.last_ping = None;
            }
            messages.push(msg);
        }
        self.maybe_ping();
        messages
    }

    /// Encodes `msg` and queues it for the writer thread. Fails with
    /// [`io::ErrorKind::BrokenPipe`] when the connection or writer is gone.
    pub fn send(&mut self, msg: &ClientMsg) -> io::Result<()> {
        if !self.is_connected() {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "client is not connected",
            ));
        }
        let frame = encode_frame(msg).map_err(frame_to_io)?;
        let writer = self
            .writer
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "client writer is closed"))?;
        writer.send(frame).map_err(|_| {
            io::Error::new(io::ErrorKind::BrokenPipe, "client writer thread has exited")
        })
    }

    /// Last measured automatic-ping round-trip time in milliseconds; zero
    /// before the first matching `Pong` arrives.
    pub fn ping_ms(&self) -> u32 {
        self.ping_ms
    }

    /// Seat assigned by the relay.
    pub fn slot(&self) -> u8 {
        self.slot
    }

    /// Reconnect token received with `Welcome`.
    pub fn token(&self) -> u32 {
        self.token
    }

    /// False once the reader thread saw EOF or an error and shut the socket
    /// down.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// Sends one automatic ping if a second has passed since the previous one.
    fn maybe_ping(&mut self) {
        if !self.is_connected() {
            return;
        }
        let now = Instant::now();
        if now < self.next_ping {
            return;
        }
        self.next_ping = now + PING_INTERVAL;
        let time_ms = elapsed_ms(self.start);
        let id = self.next_ping_id;
        self.next_ping_id = self.next_ping_id.saturating_add(1);
        self.last_ping = Some(id);
        let _ = self.send(&ClientMsg::Ping { id, time_ms });
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
        self.writer.take();
        if let Some(handle) = self.writer_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.reader_thread.take() {
            let _ = handle.join();
        }
    }
}

/// Reader thread: frames `ServerMsg`s into `inbox` until EOF or an error.
fn reader_loop(mut stream: TcpStream, inbox: Sender<ServerMsg>, connected: Arc<AtomicBool>) {
    while let Ok(msg) = read_frame::<_, ServerMsg>(&mut stream) {
        if inbox.send(msg).is_err() {
            break;
        }
    }
    connected.store(false, Ordering::SeqCst);
    let _ = stream.shutdown(Shutdown::Both);
}

/// Writer thread: writes queued frames until the channel closes or a write
/// fails.
fn writer_loop(mut stream: TcpStream, rx: Receiver<Vec<u8>>, connected: Arc<AtomicBool>) {
    while let Ok(frame) = rx.recv() {
        if stream.write_all(&frame).is_err() {
            break;
        }
    }
    connected.store(false, Ordering::SeqCst);
    let _ = stream.shutdown(Shutdown::Both);
}

/// Milliseconds since `start`, saturated to the `u32` used on the wire.
fn elapsed_ms(start: Instant) -> u32 {
    u32::try_from(start.elapsed().as_millis()).unwrap_or(u32::MAX)
}

/// Converts a framing error to an I/O error, preserving transport errors.
fn frame_to_io(err: FrameError) -> io::Error {
    match err {
        FrameError::Io(err) => err,
        other => io::Error::new(io::ErrorKind::InvalidData, other),
    }
}
