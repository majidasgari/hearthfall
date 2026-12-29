//! LAN discovery: periodic UDP broadcasts and a bounded listener.
//!
//! Announcers send `HEARTHFALL|<protocol>|<port>|<name>` (UTF-8, one line) to
//! 255.255.255.255:47801 once per second. Browsers collect matching datagrams
//! until their timeout and return them sorted by name, then port, then address,
//! with duplicates removed.

use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::protocol::{LAN_DISCOVERY_PORT, PROTOCOL_VERSION};

/// Prefix every announcement starts with.
const PREFIX: &str = "HEARTHFALL";
/// How often an announcer repeats its datagram.
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(1);
/// How long the announcer sleeps between checks of its stop flag.
const STOP_SLICE: Duration = Duration::from_millis(20);
/// Longest name accepted or sent, in characters.
const MAX_NAME_CHARS: usize = 64;
/// Largest datagram the browser reads.
const MAX_DATAGRAM: usize = 1024;

/// A relay discovered on the local network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanHost {
    /// Player-visible host name from the announcement.
    pub name: String,
    /// Source address of the announcing datagram.
    pub addr: IpAddr,
    /// TCP port of the relay.
    pub port: u16,
}

/// Stops the announcement thread when dropped.
pub struct DiscoveryHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for DiscoveryHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Announces `port` under `name` on the LAN broadcast address every second.
pub fn advertise(port: u16, name: &str) -> io::Result<DiscoveryHandle> {
    let target = SocketAddr::from(([255, 255, 255, 255], LAN_DISCOVERY_PORT));
    advertise_to(target, port, name)
}

/// Like [`advertise`], but sends to an arbitrary `target` (used by loopback tests).
pub fn advertise_to(target: SocketAddr, port: u16, name: &str) -> io::Result<DiscoveryHandle> {
    let socket = UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], 0)))?;
    // Enabling SO_BROADCAST can fail on a machine without a usable network
    // interface; keep the handle alive and let every send retry instead.
    let _ = socket.set_broadcast(true);
    let payload = format!("{PREFIX}|{PROTOCOL_VERSION}|{port}|{}", sanitize(name));
    let _ = socket.send_to(payload.as_bytes(), target);
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("hf-lan-advertise".to_string())
        .spawn(move || announce_loop(socket, target, payload, thread_stop))?;
    Ok(DiscoveryHandle {
        stop,
        thread: Some(thread),
    })
}

/// Sends `payload` every second until stopped, checking the flag in short slices.
fn announce_loop(socket: UdpSocket, target: SocketAddr, payload: String, stop: Arc<AtomicBool>) {
    loop {
        let mut waited = Duration::ZERO;
        while waited < ANNOUNCE_INTERVAL && !stop.load(Ordering::SeqCst) {
            thread::sleep(STOP_SLICE);
            waited += STOP_SLICE;
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        // Broadcast can fail when there is no network; keep retrying.
        let _ = socket.send_to(payload.as_bytes(), target);
    }
}

/// Replaces `|` and control characters with spaces and keeps at most 64 chars.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch == '|' || ch.is_control() {
                ' '
            } else {
                ch
            }
        })
        .take(MAX_NAME_CHARS)
        .collect()
}

/// Parses one datagram into a host; `from` is the datagram's source address.
fn parse_datagram(bytes: &[u8], from: IpAddr) -> Option<LanHost> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut parts = text.split('|');
    if parts.next()? != PREFIX {
        return None;
    }
    let protocol: u32 = parts.next()?.parse().ok()?;
    if protocol != PROTOCOL_VERSION {
        return None;
    }
    let port: u16 = parts.next()?.parse().ok()?;
    let name = parts.next()?;
    if parts.next().is_some() || port == 0 || name.is_empty() {
        return None;
    }
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(|ch| ch == '|' || ch.is_control())
    {
        return None;
    }
    Some(LanHost {
        name: name.to_string(),
        addr: from,
        port,
    })
}

/// Listens on the well-known discovery port until `timeout` elapses.
pub fn browse(timeout: Duration) -> Vec<LanHost> {
    browse_on(
        SocketAddr::from(([0, 0, 0, 0], LAN_DISCOVERY_PORT)),
        timeout,
    )
}

/// Like [`browse`], but binds an arbitrary address (e.g. loopback for tests).
/// A bind failure returns an empty list. Results are sorted and deduplicated.
pub fn browse_on(bind: SocketAddr, timeout: Duration) -> Vec<LanHost> {
    let Ok(socket) = UdpSocket::bind(bind) else {
        return Vec::new();
    };
    let Some(deadline) = Instant::now().checked_add(timeout) else {
        return Vec::new();
    };
    let mut hosts: Vec<LanHost> = Vec::new();
    let mut buf = [0u8; MAX_DATAGRAM];
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let remaining = (deadline - now).max(Duration::from_millis(1));
        if socket.set_read_timeout(Some(remaining)).is_err() {
            break;
        }
        match socket.recv_from(&mut buf) {
            Ok((len, src)) => {
                if let Some(host) = parse_datagram(&buf[..len], src.ip())
                    && !hosts.contains(&host)
                {
                    hosts.push(host);
                }
            }
            Err(err) => match err.kind() {
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => break,
                io::ErrorKind::Interrupted => continue,
                // Transient receive errors must not end the browsing window.
                _ => thread::sleep(Duration::from_millis(5)),
            },
        }
    }
    hosts.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(a.port.cmp(&b.port))
            .then(a.addr.cmp(&b.addr))
    });
    hosts
}
