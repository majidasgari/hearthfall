# Hearthfall network protocol (version 1)

This document describes the messages defined in `crates/hf_net/src/protocol.rs` and the framing
in `crates/hf_net/src/frame.rs`. The message set is **closed**: there are no other messages.
Postcard encodes enum variants by their declaration order, so the order shown in the source (and
below) is part of the wire format. Changing it, or adding a variant, requires a new
`PROTOCOL_VERSION` and rejecting mismatched peers.

## Transport

- TCP, default port **47800** (`DEFAULT_PORT`). `TCP_NODELAY` is set on every connected and accepted
  socket; frames are written whole per message.
- The relay server (`hf_net::server`, binary `hf_server`) forwards messages; it never runs the
  simulation. The same server code runs inside the hosting client.
- LAN discovery is a separate UDP broadcast on port **47801** (`LAN_DISCOVERY_PORT`). Its payload
  is `HEARTHFALL|<protocol>|<port>|<name>` and it is not a frame.
- All values are encoded with postcard 1. Strings are UTF-8 with a length prefix; integers are
  varints unless they are the frame prefix. There is no compression and no encryption.

## Framing

One frame carries exactly one serialized `ClientMsg` or `ServerMsg`:

```
+--------------------------+-------------------------------------+
| u32 little-endian length | postcard payload (length bytes)     |
+--------------------------+-------------------------------------+
```

- The prefix is the **payload byte count**, not including the four prefix bytes.
- The payload limit is **8 MiB**: `MAX_FRAME_BYTES = 8 * 1024 * 1024 = 8 388 608` bytes.
  A prefix above the limit is rejected with `FrameError::TooLarge(len)`; the relay rejects the
  connection instead of allocating or waiting for that payload.
- Frames are concatenated on the TCP stream with no separator. An incremental decoder returns
  `Ok(None)` until a whole frame (prefix plus declared payload) is present; a complete frame is
  decoded from exactly its payload slice and the consumed byte count `4 + length` is returned,
  leaving any following frame in the buffer.
- A stream that ends before a frame is complete (including a clean EOF before the first prefix
  byte) is a truncation error. A payload that is not valid postcard for the expected message type
  is a decode error; unknown enum variants, bad UTF-8 and short payloads are all ordinary errors,
  never panics. Readers should close the connection on any of these.

## Constants

| Constant | Value | Meaning |
|---|---|---|
| `PROTOCOL_VERSION` | 1 | Must match in `Hello::protocol`. |
| `DEFAULT_PORT` | 47800 | TCP port of the relay. |
| `LAN_DISCOVERY_PORT` | 47801 | UDP port for LAN discovery broadcasts. |
| `MAX_PLAYERS` | 8 | Lobby/match seats; slot ids are `0..=7`. |
| `CHECKSUM_EVERY_TURNS` | 20 | Checksum exchange period in turns. |
| `MAX_INPUT_DELAY` | 6 | Largest valid input delay, in turns. |
| `MIN_INPUT_DELAY` | 2 | Smallest valid input delay, in turns. |
| `DEFAULT_INPUT_DELAY` | 2 | Delay used when the host does not pick one. |
| `DISCONNECT_GRACE_SECONDS` | 60 | Grace period before a silent slot may be dropped. |
| `MAX_FRAME_BYTES` | 8 388 608 | Maximum frame payload. |

A turn is **4 ticks = 200 ms** at the fixed 20 ticks per second. Input delay `D` is chosen once at
match start from measured ping, in `2..=6` turns (default 2).

## Shared types

- `ChatScope`: `All = 0`, `Team = 1`, `Spectators = 2`.
- `RejectReason`: `Version = 0`, `DataHash = 1`, `Full = 2`, `Starting = 3`, `NameTaken = 4`,
  `BadSlot = 5`, `Token = 6` (the numeric values are the postcard variant indices).
- `Command` is `hf_sim::Command` and is forwarded unchanged. The relay never inspects or validates
  commands; every client's simulation validates them identically.

### `LobbySlot`

| Field | Type | Meaning |
|---|---|---|
| `name` | string | Player name; empty for an unoccupied seat. |
| `ready` | bool | The seat holder marked the seat ready. |
| `team` | u8 | Team index, `0..=7`. |
| `colour` | u8 | Player colour index, `0..=7`. |
| `occupied` | bool | The seat is taken (by a human or an AI). |
| `ai` | bool | The seat is controlled by AI. |
| `ping_ms` | u32 | Last measured round-trip time in milliseconds; 0 when unknown or AI. |

### `LobbySettings`

| Field | Type | Meaning |
|---|---|---|
| `speed_permille` | u32 | Game speed in thousandths of normal: 1000 = 1.0x. |
| `population` | u16 | Population cap per player. |
| `map` | string | Map name/key. |
| `map_size` | u16 | Map edge length in tiles. |
| `start_era` | u8 | First era, `1..=4`. |
| `end_era` | u8 | Final era, `1..=4`. |
| `mode` | string | Game mode name, e.g. `"standard"`. |
| `reveal_map` | bool | Whole map visible from the start. |
| `lock_teams` | bool | Team assignments are locked. |
| `treaty_minutes` | u8 | Non-aggression treaty length in minutes; 0 = none. |
| `cheats` | bool | Cheats are enabled. |

`LobbySettings::default()` is: speed 1000, population 200, map `"default"`, map size 64,
start era 1, end era 4, mode `"standard"`, no reveal, unlocked teams, no treaty, no cheats.

### `LobbyState`

| Field | Type | Meaning |
|---|---|---|
| `slots` | `Vec<LobbySlot>` | Exactly 8 seats, in slot order. |
| `settings` | `LobbySettings` | Current match settings. |
| `host` | u8 | Slot index of the host. |
| `in_progress` | bool | A match has started from this lobby. |

`LobbyState::new(host)` starts with 8 unoccupied seats, seat `i` on team `i` with colour `i`,
default settings, the given host and `in_progress = false`. `LobbySlot::empty(team, colour)` is
the unoccupied seat used by it.

## Lobby and session rules

1. **Join.** The client's first message is `Hello`. As applicable, the relay checks:
   `protocol == PROTOCOL_VERSION` else `Reject { reason: Version }`; the game-data hash matches the
   lobby's (`hf_data::hash::data_hash`, sent as `Hello::data_hash`) else `Reject { reason: DataHash }`;
   a seat is available (at most 8 players) else `Reject { reason: Full }`; the match has not started
   unless this is a valid reconnect else `Reject { reason: Starting }`; the name is unused else
   `Reject { reason: NameTaken }`; a presented token must belong to a known seat else
   `Reject { reason: Token }`. On success the relay sends `Welcome { slot, token }`.
2. **Seats and tokens.** The relay assigns the slot from the connection and it is authoritative
   for the whole session; a client never chooses its slot. `token` is a per-seat value the client
   keeps for reconnecting: a later `Hello` carrying `token: Some(t)` reclaims that seat and keeps
   the same slot. `SetSlot { slot }` is a request only: it can never move a connection to a
   different seat, and a request without the right token for the named seat is answered with
   `Reject { reason: BadSlot }`. Every message from a client is attributed to its assigned slot;
   a slot id inside a message is never trusted as identity.
3. **Lobby updates.** `Ready` and the host's `SetSettings` change the lobby; after every change the
   relay broadcasts the full `Lobby { state }` to all connected clients. Only the host's
   `SetSettings` is accepted; a non-host's is ignored. `StartRequest` is host-only and starts the
   match only when every occupied human seat is `ready`; the relay then broadcasts
   `Start { settings, seed }` to everyone. The seed is chosen by the relay and is the world RNG
   seed; the `settings` in `Start` are the match settings (clients use those, not a possibly
   stale `Lobby`).
4. **Lockstep.** Clients never execute a turn without its bundle. After executing turn `T` the
   client sends `TurnCommands { turn: T + D, cmds }` for its own commands; `cmds` may be empty, and
   an empty list is still a required submission. The bundles for turns `< D` are empty. The relay
   collects `TurnCommands` for the current turn `N` from every active slot; once every active slot
   has submitted, it broadcasts one `TurnBundle { turn: N, cmds }` containing all slots' commands
   concatenated in slot order, each tagged with its sender's slot. The turn then advances to
   `N + 1`. If any active slot has not submitted, the turn does not proceed and no bundle is sent.
5. **Checksums.** After executing turn `T` with `T % CHECKSUM_EVERY_TURNS == 0`, each client sends
   `Checksum { turn: T, hash }` where `hash` is its world checksum. The relay compares every
   checksum for a turn with the first one it received for that turn and broadcasts
   `Desync { turn }` if any differs. On `Desync` the clients pause, show the turn and dump their
   world for investigation. Checksums are detection only; the relay does not repair state.
6. **Waiting, drops, catch-up.**
   - If an active slot has not submitted for the current turn (typically because it disconnected),
     the relay tells the others `Waiting { slot }`; the lockstep stalls because that turn's bundle
     cannot be completed.
   - After `DISCONNECT_GRACE_SECONDS` (60 s), or by host action, the slot may be dropped. The drop
     is announced to every client as `Dropped { slot, turn }` and all clients apply it at the same
     turn `turn` as part of the deterministic stream. From that turn on the slot is no longer
     active: its commands are neither required nor included. This is how the "drop or hand to AI"
     change stays identical for every client.
   - A reconnecting client or a spectator is brought up to date with
     `Catchup { settings, seed, bundles }`: the match settings, the RNG seed, and every turn bundle
     issued so far in turn order (`(turn, Vec<(slot, Command)>)`). The client rebuilds the match
     from `settings` and `seed`, replays the bundles without rendering, then resumes live play.
     Spectators may therefore join delayed; they receive the same authoritative bundles.
7. **Ping.** `Ping { id, time_ms }` is sent by a client; the relay answers `Pong { id, time_ms }`
   echoing both fields unchanged. `id` is a client-chosen correlation id; `time_ms` is an opaque
   client timestamp in milliseconds (the relay never interprets it). The client matches the
   `Pong` by `id` and derives its round-trip time from the elapsed time (`NetClient::ping_ms`).
   The relay does not time round trips itself, so `LobbySlot::ping_ms` is 0 for client seats in
   protocol version 1 (it exists for a later relay-side measurement / AI seats).
8. **Chat.** `Chat { scope, text }` from a client is delivered as
   `Chat { from, scope, text }` where `from` is the sender's slot as stamped by the relay (never a
   client-supplied id). Scope `All` reaches every participant, `Team` only players on the sender's
   team, and `Spectators` only spectators. `text` is UTF-8 and carries no protocol-level length
   limit beyond the frame limit.
9. **Pause.** Protocol version 1 has no pause state in any server message and no pause field in
   `TurnBundle`. Pause is client-side and works through the lockstep rule: the host pauses by
   **not submitting** `TurnCommands` for the next turn, so the turn never completes and every
   client waits; the host resumes by submitting again. `PauseRequest { pause }` merely carries the
   host's intent for the UI and does not change relay behaviour. It is not a state that is
   persisted or replayed, and it cannot alter simulation state.
10. **Leave.** `Leave` tells the relay the client is leaving the lobby or match voluntarily.
    In the lobby the seat is freed and the remaining clients receive a new `Lobby`. During a
    match `Leave` is handled exactly like a dropped connection: the others receive
    `Waiting { slot }` and the seat stays required until the host (or the standalone relay's
    operator) calls the server control `drop_slot(slot, turn)`, which broadcasts
    `Dropped { slot, turn }` so every client applies the removal on the same turn.

## Client messages (`ClientMsg`)

| Variant and fields | Meaning |
|---|---|
| `Hello { protocol: u32, data_hash: u64, name: String, token: Option<u32> }` | First message on every connection. `protocol` must equal `PROTOCOL_VERSION`; `data_hash` is the hash of the loaded game data; `name` is the display name; `token` is `Some` only when reclaiming a seat after a disconnect (the value from `Welcome`). |
| `SetSlot { slot: u8 }` | Ask for seat index `slot` (0..7). The assigned seat never changes; see rule 2. |
| `SetSettings { settings: LobbySettings }` | Host only: propose/replace the lobby settings. Ignored for non-hosts. |
| `Ready { ready: bool }` | Mark the sender's seat ready or not ready. |
| `StartRequest` | Host only: start the match when all occupied human seats are ready. |
| `TurnCommands { turn: u32, cmds: Vec<Command> }` | The sender's commands for `turn` (0-based turn number). Sent for `T + D` after executing turn `T`; `cmds` may be empty. The relay tags them with the sender's slot. |
| `Checksum { turn: u32, hash: u64 }` | The sender's world checksum after executing `turn`; sent at turns that are multiples of `CHECKSUM_EVERY_TURNS`. |
| `Chat { scope: ChatScope, text: String }` | Chat line for the given audience. |
| `Ping { id: u32, time_ms: u32 }` | Round-trip probe: `id` correlates the reply, `time_ms` is an opaque client timestamp. |
| `PauseRequest { pause: bool }` | Host's pause intent for the UI. Pause itself is the host not submitting; see rule 9. |
| `Leave` | The sender is leaving voluntarily. |

## Server messages (`ServerMsg`)

| Variant and fields | Meaning |
|---|---|
| `Welcome { slot: u8, token: u32 }` | Admission succeeded. `slot` is the seat assigned to this connection (0..7); `token` must be kept for a reconnect. |
| `Reject { reason: RejectReason }` | Admission or seat request refused. Reasons: `Version` (protocol mismatch), `DataHash` (game-data hash mismatch), `Full` (no free seat), `Starting` (match already running and not a valid reconnect), `NameTaken`, `BadSlot`, `Token`. |
| `Lobby { state: LobbyState }` | Full lobby snapshot, broadcast after every lobby change. |
| `Start { settings: LobbySettings, seed: u64 }` | Match start: authoritative settings and world RNG seed. |
| `TurnBundle { turn: u32, cmds: Vec<(u8, Command)> }` | All active slots' commands for `turn`, as `(slot, command)` pairs in slot order. Sent only when every active slot has submitted for that turn; an empty `cmds` means nobody submitted commands. |
| `Chat { from: u8, scope: ChatScope, text: String }` | Chat line; `from` is the relay-stamped sender slot. |
| `Waiting { slot: u8 }` | Seat `slot` has not submitted for the current turn; the match is waiting on it. |
| `Dropped { slot: u8, turn: u32 }` | Seat `slot` stops being active at `turn`. All clients apply the drop at that same turn. |
| `Desync { turn: u32 }` | Clients' checksums for `turn` differ; pause and report the turn. |
| `Catchup { settings: LobbySettings, seed: u64, bundles: Vec<(u32, Vec<(u8, Command)>)> }` | State for a reconnect or spectator: settings, seed, and all turn bundles so far in order. |
| `Pong { id: u32, time_ms: u32 }` | Echo of `Ping`, with the same `id` and `time_ms`. |

## Turn flow example

With input delay `D = 2`:

- Turns 0 and 1 execute from empty bundles.
- After executing turn 0 the client sends `TurnCommands { turn: 2, cmds }`; after turn 1 it sends
  for turn 3, and so on.
- The relay broadcasts `TurnBundle { turn: 2, cmds }` only when every active slot has sent its
  turn-2 submission; each client executes turn 2 from that bundle, then sends its turn-4 commands.
- After executing turn 0, 20, 40, … each client also sends `Checksum { turn, hash }`.
