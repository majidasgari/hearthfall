//! LAN discovery loopback tests (no real network or broadcast needed).

use std::net::{IpAddr, UdpSocket};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use hf_net::lan::{LanHost, advertise_to, browse_on};
use hf_net::protocol::PROTOCOL_VERSION;

#[test]
fn advertise_sends_sanitised_payload_to_loopback() {
    let receiver = UdpSocket::bind(("127.0.0.1", 0)).expect("bind receiver");
    receiver
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    let addr = receiver.local_addr().expect("addr");
    let handle = advertise_to(addr, 47999, "Alice's Keep").expect("advertise");
    let mut buf = [0u8; 512];
    let (len, src) = receiver.recv_from(&mut buf).expect("first datagram");
    assert_eq!(src.ip(), IpAddr::from([127, 0, 0, 1]));
    let text = std::str::from_utf8(&buf[..len]).expect("utf8").to_string();
    assert_eq!(
        text,
        format!("HEARTHFALL|{PROTOCOL_VERSION}|47999|Alice's Keep")
    );
    // The announcer repeats about once per second until dropped.
    let (len, _) = receiver.recv_from(&mut buf).expect("repeated datagram");
    let again = std::str::from_utf8(&buf[..len]).expect("utf8");
    assert_eq!(again, text);
    drop(handle);
    // '|' and control characters become spaces.
    let dirty = advertise_to(addr, 1, "bad|name\nline").expect("advertise dirty");
    let (len, _) = receiver.recv_from(&mut buf).expect("dirty datagram");
    let sanitised = std::str::from_utf8(&buf[..len]).expect("utf8");
    assert_eq!(
        sanitised,
        format!("HEARTHFALL|{PROTOCOL_VERSION}|1|bad name line")
    );
    drop(dirty);
}

#[test]
fn browse_on_finds_loopback_advertiser_once() {
    let probe = UdpSocket::bind(("127.0.0.1", 0)).expect("bind probe");
    let addr = probe.local_addr().expect("addr");
    drop(probe);
    let (tx, rx) = mpsc::channel();
    let advertiser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        let handle = advertise_to(addr, 47800, "Loopback Host").expect("advertise");
        tx.send(handle).expect("send handle");
    });
    let hosts = browse_on(addr, Duration::from_millis(1500));
    let handle = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("advertiser handle");
    advertiser.join().expect("advertiser thread");
    drop(handle);
    let expected = LanHost {
        name: "Loopback Host".into(),
        addr: addr.ip(),
        port: 47800,
    };
    assert_eq!(hosts, vec![expected]);
}
