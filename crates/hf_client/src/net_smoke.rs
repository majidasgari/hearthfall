//! Headless `--net-host` / `--net-connect` scripted smoke runs (no window, no UI).

use std::time::{Duration, Instant};

use crate::net_play::{NET_MATCH_TURNS, Peer, data_hash_or_zero, finish_session, wait_for_start};

/// Seconds a host keeps the server alive after reaching the target turn.
const HOST_GRACE: Duration = Duration::from_secs(2);
/// Overall deadline for a scripted network run.
const RUN_DEADLINE: Duration = Duration::from_secs(120);

/// Runs the single-client host side without UI: starts a relay and plays a scripted match.
pub fn run_net_host(port: u16) -> i32 {
    match net_host(port) {
        Ok((turn, checksum)) => {
            println!("net match: turn {turn} checksum {checksum}");
            0
        }
        Err(error) => {
            eprintln!("net host failed: {error}");
            1
        }
    }
}

fn net_host(port: u16) -> Result<(u32, u64), String> {
    let server = hf_net::server::start_server(port).map_err(|error| format!("server: {error}"))?;
    let addr = format!("127.0.0.1:{}", server.local_port);
    let hash = data_hash_or_zero();
    let mut peers = [Peer::connect(&addr, "Host", hash, true)?];
    wait_for_start(&mut peers, Instant::now() + RUN_DEADLINE)?;
    let peer = peers.into_iter().next().ok_or("host peer vanished")?;
    let seed = peer.seed.ok_or("host never received Start")?;
    let result = finish_session(seed, peer.slot, peer.client, NET_MATCH_TURNS);
    // Keep the relay up while the guest finishes its last bundles.
    std::thread::sleep(HOST_GRACE);
    drop(server);
    result
}

/// Runs the single-client guest side without UI: connects, auto-readies and plays.
pub fn run_net_connect(addr: &str) -> i32 {
    match net_connect(addr) {
        Ok((turn, checksum)) => {
            println!("net match: turn {turn} checksum {checksum}");
            0
        }
        Err(error) => {
            eprintln!("net connect failed: {error}");
            1
        }
    }
}

fn net_connect(addr: &str) -> Result<(u32, u64), String> {
    let hash = data_hash_or_zero();
    let mut peers = [Peer::connect(addr, "Guest", hash, false)?];
    wait_for_start(&mut peers, Instant::now() + RUN_DEADLINE)?;
    let peer = peers.into_iter().next().ok_or("guest peer vanished")?;
    let seed = peer.seed.ok_or("guest never received Start")?;
    finish_session(seed, peer.slot, peer.client, NET_MATCH_TURNS)
}
