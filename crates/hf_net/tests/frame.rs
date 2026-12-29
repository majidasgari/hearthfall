//! Framing and protocol round-trip tests.

use std::fmt;
use std::io::Cursor;

use hf_net::frame::{
    FrameError, MAX_FRAME_BYTES, decode_frame, encode_frame, read_frame, write_frame,
};
use hf_net::protocol::{
    CHECKSUM_EVERY_TURNS, ChatScope, ClientMsg, DEFAULT_INPUT_DELAY, DEFAULT_PORT,
    DISCONNECT_GRACE_SECONDS, LAN_DISCOVERY_PORT, LobbySettings, LobbySlot, LobbyState,
    MAX_INPUT_DELAY, MAX_PLAYERS, MIN_INPUT_DELAY, PROTOCOL_VERSION, RejectReason, ServerMsg,
    is_valid_input_delay,
};
use hf_sim::{Command, EntityId, Pos};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn unit(index: u32, generation: u32) -> EntityId {
    EntityId { index, generation }
}

fn sample_settings() -> LobbySettings {
    LobbySettings {
        speed_permille: 1500,
        population: 250,
        map: "highland".to_string(),
        map_size: 96,
        reveal_map: true,
        lock_teams: true,
        treaty_minutes: 10,
        ..LobbySettings::default()
    }
}

fn sample_lobby() -> LobbyState {
    let mut state = LobbyState::new(3);
    state.slots[0].name = "Alice".to_string();
    state.slots[0].occupied = true;
    state.slots[0].ready = true;
    state.slots[1].ai = true;
    state.settings = sample_settings();
    state.in_progress = true;
    state
}

fn move_cmd(target: EntityId, x: i32, y: i32, queue: bool) -> Command {
    Command::Move {
        units: vec![target],
        to: Pos::new(x, y),
        queue,
    }
}

fn reject(reason: RejectReason) -> ServerMsg {
    ServerMsg::Reject { reason }
}

fn chat(from: u8, scope: ChatScope, text: &str) -> ServerMsg {
    ServerMsg::Chat {
        from,
        scope,
        text: text.to_string(),
    }
}

fn client_messages() -> Vec<ClientMsg> {
    vec![
        ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            data_hash: 0x0123_4567_89ab_cdef,
            name: "Alice".to_string(),
            token: Some(0xdead_beef),
        },
        ClientMsg::SetSlot { slot: 5 },
        ClientMsg::SetSettings {
            settings: sample_settings(),
        },
        ClientMsg::Ready { ready: true },
        ClientMsg::StartRequest,
        ClientMsg::TurnCommands {
            turn: 42,
            cmds: vec![
                move_cmd(unit(1, 1), 10, 20, false),
                Command::Stop {
                    units: vec![unit(2, 1)],
                },
            ],
        },
        ClientMsg::Checksum {
            turn: 20,
            hash: 0xfeed_face_dead_beef,
        },
        ClientMsg::Chat {
            scope: ChatScope::All,
            text: "gl hf".to_string(),
        },
        ClientMsg::Ping {
            id: 7,
            time_ms: 1_234_567,
        },
        ClientMsg::PauseRequest { pause: true },
        ClientMsg::Leave,
    ]
}

fn server_messages() -> Vec<ServerMsg> {
    let mut msgs = vec![
        ServerMsg::Welcome {
            slot: 3,
            token: 0xabcd_ef01,
        },
        reject(RejectReason::Version),
        ServerMsg::Lobby {
            state: sample_lobby(),
        },
        ServerMsg::Start {
            settings: sample_settings(),
            seed: 0x0123_4567_89ab_cdef,
        },
        ServerMsg::TurnBundle {
            turn: 12,
            cmds: vec![(0, move_cmd(unit(4, 2), 30, 5, true)), (3, Command::Resign)],
        },
        chat(2, ChatScope::Team, "hello"),
        ServerMsg::Waiting { slot: 3 },
        ServerMsg::Dropped { slot: 3, turn: 12 },
        ServerMsg::Desync { turn: 420 },
        ServerMsg::Catchup {
            settings: sample_settings(),
            seed: 99,
            bundles: vec![
                (0, Vec::new()),
                (1, vec![(0, move_cmd(unit(1, 1), -5, 6, false))]),
            ],
        },
        ServerMsg::Pong {
            id: 7,
            time_ms: 1_234_567,
        },
    ];
    use RejectReason::*;
    for reason in [DataHash, Full, Starting, NameTaken, BadSlot, Token] {
        msgs.push(reject(reason));
    }
    for scope in [ChatScope::All, ChatScope::Spectators] {
        msgs.push(chat(0, scope, "hi"));
    }
    msgs
}

/// Checks encode/decode and write/read round-trips plus the exact wire layout.
fn check_roundtrip<M>(msg: &M)
where
    M: Serialize + DeserializeOwned + PartialEq + fmt::Debug,
{
    let frame = encode_frame(msg).expect("encode_frame");
    let payload = postcard::to_stdvec(msg).expect("postcard payload");
    assert_eq!(frame.len(), payload.len() + 4);
    let declared = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
    assert_eq!(
        declared,
        payload.len(),
        "prefix must be the LE payload length"
    );
    assert_eq!(&frame[4..], payload.as_slice(), "payload must be postcard");

    let (decoded, used) = decode_frame::<M>(&frame)
        .expect("decode_frame")
        .expect("complete frame");
    assert_eq!(&decoded, msg);
    assert_eq!(used, frame.len());

    let mut written = Vec::new();
    write_frame(&mut written, msg).expect("write_frame");
    assert_eq!(written, frame);
    let mut cursor = Cursor::new(written);
    let streamed: M = read_frame(&mut cursor).expect("read_frame");
    assert_eq!(&streamed, msg);
}

#[test]
fn every_client_message_roundtrips() {
    for msg in client_messages() {
        check_roundtrip(&msg);
    }
}

#[test]
fn every_server_message_roundtrips() {
    for msg in server_messages() {
        check_roundtrip(&msg);
    }
}

#[test]
fn protocol_constants_and_helpers_match_the_contract() {
    assert_eq!(
        (
            PROTOCOL_VERSION,
            DEFAULT_PORT,
            LAN_DISCOVERY_PORT,
            MAX_PLAYERS
        ),
        (1, 47800, 47801, 8)
    );
    assert_eq!(
        (
            CHECKSUM_EVERY_TURNS,
            MAX_INPUT_DELAY,
            DISCONNECT_GRACE_SECONDS
        ),
        (20, 6, 60)
    );
    assert_eq!((MIN_INPUT_DELAY, DEFAULT_INPUT_DELAY), (2, 2));
    assert_eq!(MAX_FRAME_BYTES, 8 * 1024 * 1024);
    assert!(is_valid_input_delay(2) && is_valid_input_delay(6));
    assert!(!is_valid_input_delay(1) && !is_valid_input_delay(7));

    let settings = LobbySettings::default();
    assert_eq!(
        (
            settings.speed_permille,
            settings.population,
            settings.map_size
        ),
        (1000, 200, 64)
    );
    assert_eq!(
        (
            settings.map.as_str(),
            settings.mode.as_str(),
            settings.start_era,
            settings.end_era
        ),
        ("default", "standard", 1, 4)
    );
    assert_eq!(settings.treaty_minutes, 0);
    assert!(!settings.reveal_map && !settings.lock_teams && !settings.cheats);

    let empty = LobbySlot::empty(3, 4);
    assert_eq!((empty.team, empty.colour, empty.ping_ms), (3, 4, 0));
    assert!(empty.name.is_empty());
    assert!(!empty.ready && !empty.occupied && !empty.ai);

    let state = LobbyState::new(2);
    assert_eq!(state.slots.len(), MAX_PLAYERS);
    for (index, slot) in state.slots.iter().enumerate() {
        assert_eq!((slot.team, slot.colour), (index as u8, index as u8));
        assert!(!slot.occupied && !slot.ready);
    }
    assert_eq!((state.host, state.in_progress), (2, false));
    assert_eq!(state.settings, LobbySettings::default());
}

#[test]
fn encode_rejects_payloads_over_the_limit() {
    // A string of exactly MAX_FRAME_BYTES bytes plus the enum and string
    // headers is already too large as a payload.
    let msg = ClientMsg::Chat {
        scope: ChatScope::All,
        text: "x".repeat(MAX_FRAME_BYTES),
    };
    let err = encode_frame(&msg).expect_err("oversized chat must fail");
    match err {
        FrameError::TooLarge(len) => assert!(len > MAX_FRAME_BYTES),
        other => panic!("expected TooLarge, got {other:?}"),
    }
}

#[test]
fn decode_and_read_reject_an_oversized_prefix_without_a_payload() {
    let prefix = u32::try_from(MAX_FRAME_BYTES + 1)
        .expect("fits u32")
        .to_le_bytes();

    // Declared length over the limit: rejected on the prefix alone.
    let err = decode_frame::<ServerMsg>(&prefix).expect_err("oversized prefix");
    assert!(matches!(err, FrameError::TooLarge(n) if n == MAX_FRAME_BYTES + 1));

    // Same when some payload follows; the reader must not consume it.
    let mut with_body = prefix.to_vec();
    with_body.extend_from_slice(&[0u8; 16]);
    let mut cursor = Cursor::new(with_body);
    let err = read_frame::<_, ServerMsg>(&mut cursor).expect_err("oversized prefix");
    assert!(matches!(err, FrameError::TooLarge(n) if n == MAX_FRAME_BYTES + 1));
    assert_eq!(cursor.position(), 4, "payload must not be read");

    // Exactly MAX_FRAME_BYTES is a valid announcement, not TooLarge.
    let at_limit = u32::try_from(MAX_FRAME_BYTES)
        .expect("fits u32")
        .to_le_bytes();
    assert!(matches!(decode_frame::<ServerMsg>(&at_limit), Ok(None)));
}

#[test]
fn partial_buffers_decode_to_none() {
    let msg = ServerMsg::Pong { id: 9, time_ms: 77 };
    let frame = encode_frame(&msg).expect("encode_frame");

    for cut in [0, 1, 2, 3, 4, frame.len() - 1] {
        assert!(
            matches!(decode_frame::<ServerMsg>(&frame[..cut]), Ok(None)),
            "buffer of {cut} bytes must be incomplete"
        );
    }
    let (decoded, used) = decode_frame::<ServerMsg>(&frame)
        .expect("decode_frame")
        .expect("complete frame");
    assert_eq!(decoded, msg);
    assert_eq!(used, frame.len());
}

#[test]
fn decode_consumes_exactly_one_frame() {
    let first = ClientMsg::Ready { ready: true };
    let second = ClientMsg::Checksum { turn: 20, hash: 99 };
    let first_frame = encode_frame(&first).expect("encode_frame");
    let second_frame = encode_frame(&second).expect("encode_frame");
    let first_len = first_frame.len();
    let mut buffer = first_frame;
    buffer.extend_from_slice(&second_frame);

    let (decoded, used) = decode_frame::<ClientMsg>(&buffer)
        .expect("decode_frame")
        .expect("first frame");
    assert_eq!(decoded, first);
    assert_eq!(used, first_len);

    let rest = &buffer[used..];
    let (decoded, used) = decode_frame::<ClientMsg>(rest)
        .expect("decode_frame")
        .expect("second frame");
    assert_eq!(decoded, second);
    assert_eq!(used, rest.len());
    assert!(matches!(decode_frame::<ClientMsg>(&rest[used..]), Ok(None)));
}

#[test]
fn read_frame_streams_frames_and_reports_truncation() {
    let msg = ClientMsg::Ping { id: 1, time_ms: 2 };
    let frame = encode_frame(&msg).expect("encode_frame");

    // Back-to-back frames in one cursor.
    let mut wire = Vec::new();
    write_frame(&mut wire, &msg).expect("write_frame");
    write_frame(&mut wire, &ClientMsg::Leave).expect("write_frame");
    let mut cursor = Cursor::new(wire);
    assert_eq!(read_frame::<_, ClientMsg>(&mut cursor).expect("first"), msg);
    assert_eq!(
        read_frame::<_, ClientMsg>(&mut cursor).expect("second"),
        ClientMsg::Leave
    );
    let err = read_frame::<_, ClientMsg>(&mut cursor).expect_err("end of stream");
    assert!(matches!(err, FrameError::Truncated));

    // Clean EOF at a frame start and every partial prefix/payload cut.
    let err = read_frame::<_, ClientMsg>(&mut Cursor::new(Vec::<u8>::new()))
        .expect_err("clean EOF at frame start");
    assert!(matches!(err, FrameError::Truncated), "got {err:?}");
    for cut in [1, 2, 3, 4, frame.len() - 1] {
        let err = read_frame::<_, ClientMsg>(&mut Cursor::new(frame[..cut].to_vec()))
            .expect_err("truncated frame");
        assert!(
            matches!(err, FrameError::Truncated),
            "cut {cut}: got {err:?}"
        );
    }
}

#[test]
fn invalid_postcard_payloads_are_errors_not_panics() {
    // A complete frame (prefix says one byte) whose payload cannot be a
    // ServerMsg::Welcome, which needs a slot plus a token.
    let mut short = 1u32.to_le_bytes().to_vec();
    short.push(0x00);
    let err = decode_frame::<ServerMsg>(&short).expect_err("short payload");
    assert!(matches!(err, FrameError::Postcard(_)), "got {err:?}");
    let err = read_frame::<_, ServerMsg>(&mut Cursor::new(short)).expect_err("short payload");
    assert!(matches!(err, FrameError::Postcard(_)), "got {err:?}");

    // An empty payload is a postcard error too.
    let empty = 0u32.to_le_bytes().to_vec();
    assert!(matches!(
        decode_frame::<ServerMsg>(&empty),
        Err(FrameError::Postcard(_))
    ));

    // Non-UTF-8 text inside an otherwise valid frame is a postcard error.
    // Chat is ClientMsg variant 7; its fields are scope (0 = All) and text.
    let mut frame = 4u32.to_le_bytes().to_vec();
    frame.extend_from_slice(&[7, 0, 1, 0xff]);
    assert!(matches!(
        decode_frame::<ClientMsg>(&frame),
        Err(FrameError::Postcard(_))
    ));
}
