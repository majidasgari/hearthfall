//! Lockstep turns, checksums, chat, disconnects, reconnects and seat drops.

mod server_support;

use hf_net::protocol::{ChatScope, ClientMsg, RejectReason, ServerMsg};
use hf_net::server::start_server;
use server_support::*;

#[test]
fn lockstep_turns_checksums_chat_and_ping() {
    let (_handle, mut host, mut guest) = started_pair();
    // Both pre-send empty commands for turns 0 and 1 (the input-delay turns).
    for turn in [0, 1] {
        send(&mut host, &turn_msg(turn, vec![]));
        send(&mut guest, &turn_msg(turn, vec![]));
    }
    for turn in 0..2 {
        for stream in [&mut host, &mut guest] {
            assert_eq!(recv(stream), bundle(turn, vec![]));
        }
    }
    // First submission per (seat, turn) wins; commands concatenate in slot order.
    send(&mut host, &turn_msg(2, vec![move_cmd(10)]));
    send(&mut guest, &turn_msg(2, vec![]));
    send(&mut host, &turn_msg(3, vec![]));
    send(&mut guest, &turn_msg(3, vec![move_cmd(20)]));
    send(&mut host, &turn_msg(4, vec![move_cmd(30), move_cmd(31)]));
    send(&mut guest, &turn_msg(4, vec![move_cmd(40)]));
    send(&mut host, &turn_msg(4, vec![move_cmd(999)]));
    let expected = [
        vec![(0, move_cmd(10))],
        vec![(1, move_cmd(20))],
        vec![(0, move_cmd(30)), (0, move_cmd(31)), (1, move_cmd(40))],
    ];
    for (offset, cmds) in expected.into_iter().enumerate() {
        for stream in [&mut host, &mut guest] {
            assert_eq!(recv(stream), bundle(2 + offset as u32, cmds.clone()));
        }
    }
    // A bundle waits for both active seats.
    send(&mut host, &turn_msg(5, vec![move_cmd(50)]));
    ping_ok(&mut host, 9, 9);
    ping_ok(&mut guest, 10, 10);
    send(&mut guest, &turn_msg(5, vec![]));
    let fifth = vec![(0, move_cmd(50))];
    for stream in [&mut host, &mut guest] {
        assert_eq!(recv(stream), bundle(5, fifth.clone()));
    }
    // Matching checksums are silent; a mismatch broadcasts Desync once per turn.
    send(
        &mut host,
        &ClientMsg::Checksum {
            turn: 0,
            hash: 1234,
        },
    );
    send(
        &mut guest,
        &ClientMsg::Checksum {
            turn: 0,
            hash: 1234,
        },
    );
    ping_ok(&mut host, 11, 11);
    ping_ok(&mut guest, 12, 12);
    quiet(&mut host);
    quiet(&mut guest);
    send(&mut host, &ClientMsg::Checksum { turn: 1, hash: 5 });
    send(&mut guest, &ClientMsg::Checksum { turn: 1, hash: 6 });
    for stream in [&mut host, &mut guest] {
        assert_eq!(recv(stream), ServerMsg::Desync { turn: 1 });
    }
    // A third differing hash for the same turn does not announce it again.
    send(&mut guest, &ClientMsg::Checksum { turn: 1, hash: 7 });
    ping_ok(&mut guest, 13, 13);
    quiet(&mut host);
    // Chat: All reaches both, Team only its team (host 0, guest 1), no spectators.
    send(
        &mut host,
        &ClientMsg::Chat {
            scope: ChatScope::All,
            text: "hi all".into(),
        },
    );
    for stream in [&mut host, &mut guest] {
        assert_eq!(recv(stream), heard(0, ChatScope::All, "hi all"));
    }
    send(
        &mut guest,
        &ClientMsg::Chat {
            scope: ChatScope::Team,
            text: "team".into(),
        },
    );
    assert_eq!(recv(&mut guest), heard(1, ChatScope::Team, "team"));
    ping_ok(&mut guest, 14, 14);
    ping_ok(&mut host, 15, 15);
    send(
        &mut host,
        &ClientMsg::Chat {
            scope: ChatScope::Spectators,
            text: "nobody".into(),
        },
    );
    ping_ok(&mut host, 16, 16);
    quiet(&mut guest);
}

#[test]
fn disconnect_reconnect_and_drop_slot() {
    let handle = start_server(0).expect("bind");
    let (mut host, _, _) = join(&handle, "Alice");
    let (mut guest, gslot, gtoken) = join(&handle, "Bob");
    let _ = lobby(&mut host);
    send(&mut host, &ClientMsg::Ready { ready: true });
    send(&mut guest, &ClientMsg::Ready { ready: true });
    for stream in [&mut host, &mut guest] {
        let _ = lobby(stream);
        let _ = lobby(stream);
    }
    send(&mut host, &ClientMsg::StartRequest);
    let (settings, seed) = start(&mut host);
    let (guest_settings, guest_seed) = start(&mut guest);
    assert_eq!((guest_settings, guest_seed), (settings.clone(), seed));
    for stream in [&mut host, &mut guest] {
        assert!(lobby(stream).in_progress);
    }
    // Turns 0 and 1: one command each, then empty.
    send(&mut host, &turn_msg(0, vec![move_cmd(1)]));
    send(&mut guest, &turn_msg(0, vec![move_cmd(2)]));
    send(&mut host, &turn_msg(1, vec![]));
    send(&mut guest, &turn_msg(1, vec![]));
    let first = vec![(0, move_cmd(1)), (1, move_cmd(2))];
    for stream in [&mut host, &mut guest] {
        assert_eq!(recv(stream), bundle(0, first.clone()));
        assert_eq!(recv(stream), bundle(1, vec![]));
    }
    // Guest vanishes: host is told and the lockstep stalls at turn 2.
    drop(guest);
    assert_eq!(recv(&mut host), ServerMsg::Waiting { slot: gslot });
    send(&mut host, &turn_msg(2, vec![move_cmd(3)]));
    ping_ok(&mut host, 1, 1);
    // Reconnecting with the token restores the seat and replays the history.
    let mut back = connect(&handle);
    send(&mut back, &hello("Bob", Some(gtoken)));
    assert_eq!(welcome(&mut back), (gslot, gtoken));
    match recv(&mut back) {
        ServerMsg::Catchup {
            settings: cs,
            seed: cs_seed,
            bundles,
        } => {
            assert_eq!((cs, cs_seed), (settings.clone(), seed));
            assert_eq!(bundles, vec![(0, first.clone()), (1, vec![])]);
        }
        other => panic!("expected Catchup, got {other:?}"),
    }
    assert!(lobby(&mut back).in_progress);
    assert!(lobby(&mut host).slots[gslot as usize].occupied);
    // The seat is required again: its submission releases the waiting turn 2.
    send(&mut back, &turn_msg(2, vec![]));
    let second = vec![(0, move_cmd(3))];
    for stream in [&mut host, &mut back] {
        assert_eq!(recv(stream), bundle(2, second.clone()));
    }
    // Guest vanishes again; the host submits turn 3, then drops the seat at 3.
    drop(back);
    assert_eq!(recv(&mut host), ServerMsg::Waiting { slot: gslot });
    send(&mut host, &turn_msg(3, vec![move_cmd(4)]));
    ping_ok(&mut host, 2, 2);
    handle.drop_slot(gslot, 3);
    let state = lobby(&mut host);
    assert!(!state.slots[gslot as usize].occupied);
    assert_eq!(state.slots[gslot as usize].name, "");
    assert_eq!(
        recv(&mut host),
        ServerMsg::Dropped {
            slot: gslot,
            turn: 3
        }
    );
    assert_eq!(recv(&mut host), bundle(3, vec![(0, move_cmd(4))]));
    // Dropping is idempotent; unknown slots are ignored.
    handle.drop_slot(gslot, 3);
    handle.drop_slot(99, 0);
    send(&mut host, &turn_msg(4, vec![]));
    assert_eq!(recv(&mut host), bundle(4, vec![]));
    ping_ok(&mut host, 3, 3);
    // A dropped seat's token no longer reconnects.
    let mut stale = connect(&handle);
    send(&mut stale, &hello("Bob", Some(gtoken)));
    assert_eq!(reject(&mut stale), RejectReason::Token);
}

#[test]
fn drop_slot_at_future_turn_keeps_earlier_submissions() {
    let (handle, mut host, mut guest) = started_pair();
    send(&mut host, &turn_msg(0, vec![]));
    send(&mut guest, &turn_msg(0, vec![]));
    for stream in [&mut host, &mut guest] {
        assert_eq!(recv(stream), bundle(0, vec![]));
    }
    // Guest pre-submits turn 2 (it will be dropped at 2) and turn 1.
    send(&mut guest, &turn_msg(2, vec![move_cmd(9)]));
    send(&mut guest, &turn_msg(1, vec![move_cmd(2)]));
    ping_ok(&mut guest, 20, 20);
    // Dropping at turn 2 frees the lobby seat now but keeps the guest required
    // for turn 1, where its already buffered submission is still used.
    handle.drop_slot(1, 2);
    assert!(!lobby(&mut host).slots[1].occupied);
    assert_eq!(recv(&mut host), ServerMsg::Dropped { slot: 1, turn: 2 });
    send(&mut host, &turn_msg(1, vec![move_cmd(3)]));
    send(&mut host, &turn_msg(2, vec![]));
    assert_eq!(
        recv(&mut host),
        bundle(1, vec![(0, move_cmd(3)), (1, move_cmd(2))])
    );
    // From turn 2 the guest is gone, so its buffered move_cmd(9) is excluded.
    assert_eq!(recv(&mut host), bundle(2, vec![]));
    ping_ok(&mut host, 21, 21);
}

#[test]
fn lobby_drop_with_future_turn_leaves_no_ghost_seat() {
    let handle = start_server(0).expect("bind");
    let (mut host, _, _) = join(&handle, "Alice");
    let (guest, gslot, _) = join(&handle, "Bob");
    let _ = lobby(&mut host);
    // The seat is dropped in the lobby, so the match starts without it.
    handle.drop_slot(gslot, 5);
    let _ = lobby(&mut host);
    assert_eq!(
        recv(&mut host),
        ServerMsg::Dropped {
            slot: gslot,
            turn: 5
        }
    );
    drop(guest);
    send(&mut host, &ClientMsg::Ready { ready: true });
    let _ = lobby(&mut host);
    send(&mut host, &ClientMsg::StartRequest);
    let _ = start(&mut host);
    assert!(lobby(&mut host).in_progress);
    send(&mut host, &turn_msg(0, vec![]));
    assert_eq!(recv(&mut host), bundle(0, vec![]));
}
