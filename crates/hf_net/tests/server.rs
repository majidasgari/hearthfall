//! Relay handshake, validation order and lobby rules over raw TCP sockets.

mod server_support;

use hf_net::protocol::{ClientMsg, LobbySettings, PROTOCOL_VERSION, RejectReason, ServerMsg};
use hf_net::server::start_server;
use server_support::*;

#[test]
fn handshake_validation_and_full_lobby() {
    let handle = start_server(0).expect("bind");
    assert_ne!(handle.local_port, 0);
    let (mut host, slot, host_token) = join(&handle, "Alice");
    assert_eq!((slot, host_token != 0), (0, true));
    let (mut guest, guest_slot, guest_token) = join(&handle, "Bob");
    assert_eq!(guest_slot, 1);
    assert_ne!(guest_token, host_token);
    let state = lobby(&mut host);
    assert_eq!((state.host, state.slots[1].name.as_str()), (0, "Bob"));
    // Version first, then DataHash, then Token, then Starting/NameTaken/Full.
    let mut bad = connect(&handle);
    send(
        &mut bad,
        &hello_with(PROTOCOL_VERSION + 1, HASH + 1, "alice", None),
    );
    assert_eq!(reject(&mut bad), RejectReason::Version);
    assert_closed(&mut bad);
    let mut bad = connect(&handle);
    send(
        &mut bad,
        &hello_with(PROTOCOL_VERSION, HASH + 1, "alice", None),
    );
    assert_eq!(reject(&mut bad), RejectReason::DataHash);
    assert_closed(&mut bad);
    let mut bad = connect(&handle);
    send(&mut bad, &hello("ALICE", None));
    assert_eq!(reject(&mut bad), RejectReason::NameTaken);
    assert_closed(&mut bad);
    let mut bad = connect(&handle);
    send(&mut bad, &hello("Alice", Some(9_999_999)));
    assert_eq!(reject(&mut bad), RejectReason::Token);
    assert_closed(&mut bad);
    // The existing pair saw none of that and is still usable.
    ping_ok(&mut host, 1, u32::MAX);
    ping_ok(&mut guest, 2, 7);
    // Fill the remaining six seats (keeping the sockets open), then the ninth is Full.
    let fillers: Vec<_> = (2..8)
        .map(|i| join(&handle, &format!("Player {i}")).0)
        .collect();
    assert_eq!(fillers.len(), 6);
    let mut ninth = connect(&handle);
    send(&mut ninth, &hello("Ninth", None));
    assert_eq!(reject(&mut ninth), RejectReason::Full);
    drop(fillers);
}

#[test]
fn lobby_rules_and_start() {
    let handle = start_server(0).expect("bind");
    let (mut host, _, _) = join(&handle, "Alice");
    let (mut guest, guest_slot, _) = join(&handle, "Bob");
    let _ = lobby(&mut host);
    // SetSlot naming another seat -> BadSlot, and the connection stays usable.
    send(&mut guest, &ClientMsg::SetSlot { slot: 0 });
    assert_eq!(reject(&mut guest), RejectReason::BadSlot);
    send(
        &mut guest,
        &ClientMsg::SetSlot {
            slot: guest_slot + 1,
        },
    );
    assert_eq!(reject(&mut guest), RejectReason::BadSlot);
    // Naming its own seat is ignored without a reject.
    send(&mut guest, &ClientMsg::SetSlot { slot: guest_slot });
    ping_ok(&mut guest, 1, 1);
    // Non-host settings and start requests are silently ignored.
    let settings = LobbySettings {
        speed_permille: 1500,
        map: "river".into(),
        population: 250,
        ..LobbySettings::default()
    };
    send(
        &mut guest,
        &ClientMsg::SetSettings {
            settings: settings.clone(),
        },
    );
    send(&mut guest, &ClientMsg::StartRequest);
    ping_ok(&mut guest, 2, 2);
    ping_ok(&mut host, 3, 3);
    // Host settings replace the lobby and reach everyone.
    send(
        &mut host,
        &ClientMsg::SetSettings {
            settings: settings.clone(),
        },
    );
    assert_eq!(lobby(&mut host).settings, settings);
    assert_eq!(lobby(&mut guest).settings, settings);
    // Start needs every occupied human seat ready, including the host's.
    send(&mut host, &ClientMsg::StartRequest);
    ping_ok(&mut host, 4, 4);
    send(&mut guest, &ClientMsg::Ready { ready: true });
    assert!(lobby(&mut guest).slots[guest_slot as usize].ready);
    assert!(lobby(&mut host).slots[guest_slot as usize].ready);
    send(&mut host, &ClientMsg::StartRequest);
    ping_ok(&mut host, 5, 5);
    // Host readies, then a non-host StartRequest is still ignored.
    send(&mut host, &ClientMsg::Ready { ready: true });
    assert!(lobby(&mut host).slots[0].ready);
    assert!(lobby(&mut guest).slots[0].ready);
    send(&mut guest, &ClientMsg::StartRequest);
    ping_ok(&mut guest, 6, 6);
    send(&mut host, &ClientMsg::StartRequest);
    let (host_settings, seed) = start(&mut host);
    let (guest_settings, guest_seed) = start(&mut guest);
    assert_eq!(host_settings, settings);
    assert_eq!(guest_settings, settings);
    assert_eq!(seed, guest_seed);
    assert!(lobby(&mut host).in_progress);
    assert!(lobby(&mut guest).in_progress);
    // A newcomer without a token becomes a spectator while the match runs:
    // a 200 + n spectator slot, Welcome and an immediate Catchup.
    let mut late = connect(&handle);
    send(&mut late, &hello("Late", None));
    let (spec_slot, _token) = welcome(&mut late);
    assert!(spec_slot >= 200, "spectators get 200 + n slots");
    match recv(&mut late) {
        ServerMsg::Catchup {
            settings: catch_settings,
            seed: catch_seed,
            bundles,
        } => {
            assert_eq!(catch_settings, settings);
            assert_eq!(catch_seed, seed);
            assert!(bundles.is_empty());
        }
        other => panic!("expected Catchup for spectator, got {other:?}"),
    }
}
