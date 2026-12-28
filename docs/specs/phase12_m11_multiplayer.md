# Phase 12 — M11 Multiplayer, deterministic lockstep (tasks 11.1–11.6)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC section 8 (all of it),
11 (network test), 4.1.** Every message. No git commit/push. No async runtime — `std::net` + `std::thread`
+ `std::sync::mpsc` only. Determinism lives in the sim; the client never mutates `World` directly.

Scope: 11.1 framing + protocol with tests + `docs/PROTOCOL.md`; 11.2 relay server and `hf_server`; 11.3
client session and input delay; 11.4 lobby screens and chat; 11.5 checksums, desync dump, disconnects;
11.6 LAN discovery. **Done when** two clients finish a match over localhost with no desync (the real
two-computer check is the user's).

## Subagent split
Round 1 (batch): `frame-proto` → `crates/hf_net/src/{frame,protocol}.rs`, `hf_net/tests/frame.rs`,
`docs/PROTOCOL.md`; `relay` → `crates/hf_net/src/{server,lan}.rs`, `crates/hf_server/src/main.rs`,
`hf_net/tests/server.rs`.
Round 2 (batch, after round 1 is green): `net-session` → `crates/hf_net/src/{client,session}.rs` (extend
`session.rs` — the `LocalSession` API stays as it is) + `crates/hf_net/tests/network.rs`;
`lobby-ui` → `crates/hf_client/src/screens/{menu,setup,lobby}.rs`.
Parent: `hf_net/src/lib.rs`, `hf_client` app state machine + chat input + desync dump + `--demo net` or
`--net-*` flags, `docs/DECISIONS.md`, `PROGRESS.md`, final check.

## Closed contract

### Framing — `frame.rs`
Frame = `u32` little-endian length + postcard payload. Length is the payload byte count; reject > 8 MB
(`MAX_FRAME_BYTES = 8 * 1024 * 1024`) with an error, never allocate it. Stream helpers for
`Read`/`Write`: a short/partial read is `Ok(None)` for the incremental decoder
(`decode_frame(&buf) -> Result<Option<(T, usize)>, FrameError>`), an IO error is `Err`. `TCP_NODELAY`
is set on every accepted and connected socket. Tests: round-trip every message type, LE prefix, oversize
rejected, partial buffer returns None, truncated frame on EOF is an error.

### Protocol — `protocol.rs` (+ `docs/PROTOCOL.md` documenting every message and field)

```rust
pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_PORT: u16 = 47800;
pub const LAN_DISCOVERY_PORT: u16 = 47801;
pub const MAX_PLAYERS: usize = 8;
pub const CHECKSUM_EVERY_TURNS: u32 = 20;
pub const MAX_INPUT_DELAY: u32 = 6;          // 2..=6, default 2
pub const DISCONNECT_GRACE_SECONDS: u32 = 60;

pub enum ChatScope { All, Team, Spectators }
pub enum RejectReason { Version, DataHash, Full, Starting, NameTaken, BadSlot, Token }

pub struct LobbySlot { pub name: String, pub ready: bool, pub team: u8, pub colour: u8, pub occupied: bool, pub ai: bool, pub ping_ms: u32 }
pub struct LobbySettings { pub speed_permille: u32, pub population: u16, pub map: String, pub map_size: u16,
    pub start_era: u8, pub end_era: u8, pub mode: String, pub reveal_map: bool, pub lock_teams: bool,
    pub treaty_minutes: u8, pub cheats: bool }
pub struct LobbyState { pub slots: Vec<LobbySlot>, pub settings: LobbySettings, pub host: u8, pub in_progress: bool }
pub enum ClientMsg { Hello { protocol: u32, data_hash: u64, name: String, token: Option<u32> },
    SetSlot { slot: u8 }, SetSettings { settings: LobbySettings }, Ready { ready: bool }, StartRequest,
    TurnCommands { turn: u32, cmds: Vec<Command> }, Checksum { turn: u32, hash: u64 },
    Chat { scope: ChatScope, text: String }, Ping { id: u32, time_ms: u32 }, PauseRequest { pause: bool }, Leave }
pub enum ServerMsg { Welcome { slot: u8, token: u32 }, Reject { reason: RejectReason },
    Lobby { state: LobbyState }, Start { settings: LobbySettings, seed: u64 },
    TurnBundle { turn: u32, cmds: Vec<(u8, Command)> }, Chat { from: u8, scope: ChatScope, text: String },
    Waiting { slot: u8 }, Dropped { slot: u8, turn: u32 }, Desync { turn: u32 },
    Catchup { settings: LobbySettings, seed: u64, bundles: Vec<(u32, Vec<(u8, Command)>)> },
    Pong { id: u32, time_ms: u32 } }
// Exactly these two enums — do not add or rename variants; the SPEC section 8 list is the contract.
```

### Relay server — `server.rs` (used by `hf_server` and inside the hosting client)
```rust
pub struct ServerHandle { pub local_port: u16, /* channels */ }
pub fn start_server(port: u16) -> std::io::Result<ServerHandle>;   // binds 0.0.0.0:port (port 0 = ephemeral), spawns the accept + per-connection threads
```
Rules: the server is a relay only; it never steps a World. It assigns the slot from the connection and
**never trusts a slot id sent by a client** (SetSlot without the right token is rejected with
`RejectReason::BadSlot`; the slot is fixed at Welcome). Hello checks `protocol == PROTOCOL_VERSION`
else Reject(Version), `data_hash` equality else Reject(DataHash), max 8 players else Reject(Full).
`Welcome { slot, token }` — the token is a deterministic-per-connection value the client keeps for
reconnects. The host's `SetSettings`/`StartRequest` are accepted only from the host slot; non-hosts are
ignored. `Lobby` is broadcast to all on every lobby change. `Start` requires all occupied human slots
`ready` and `StartRequest` from the host: broadcasts `Start { settings, seed }` (seed: from the host's
`SetSettings`? derive it deterministically — e.g. `seed = host-provided u64` in `StartRequest` is not in
the enum, so the server picks a seed from its own randomness, records it in `Start` and every client uses
that exact seed).
Lockstep loop: for the current turn N (starting at 0) collect `TurnCommands { turn: N }` from every active
human slot; when every active slot has submitted (an empty command list is a valid submission), broadcast
`TurnBundle { turn: N, cmds }` (all slots' commands concatenated, in slot order) and advance to N+1.
A slot that disconnects stops being required for new turns: the others get `Waiting { slot }`; a turn
bundle cannot proceed past a missing submission until the server declares the slot dropped — the host's
client (or the server after 60 s) may send `DropSlot { slot }`? keep the protocol closed: the host sends
`ClientMsg::SetSlot`? No — use `ClientMsg::Leave` from the host naming the slot is out of contract; instead
the hosting server exposes `drop_slot(slot, turn)` through the `ServerHandle` control channel (server →
clients `Dropped { slot, turn }`) and the remaining clients apply the drop at `turn`. The disconnect window
is `DISCONNECT_GRACE_SECONDS` (a clock only for the UI grace period, not for sim state).
Checksums: each client sends `Checksum { turn, hash }` every `CHECKSUM_EVERY_TURNS` turns; the server
compares with the first value it received for that turn and broadcasts `Desync { turn }` on mismatch.
`Ping` → `Pong` echoing id and time; `PauseRequest` from the host broadcasts a pause flag inside the next
TurnBundle (represent the pause as a reserved `Command`? no: keep pause lobby-only / client-side: the host
may stop submitting `TurnCommands` for the next turn, which stalls everyone through the lockstep rule —
document that pause = host stops submitting; record in DECISIONS).
`hf_server/src/main.rs`: `hf_server [--port 47800]`, prints `hf_server listening on 0.0.0.0:<port>`,
one relay per match-lobby (a single lobby per server process), no rendering, exits on ctrl-c.

### Client session — `client.rs` + `session.rs`
```rust
pub struct NetClient { /* TcpStream + writer thread + mpsc receivers */ }
impl NetClient {
    pub fn connect(addr: &str, name: &str, data_hash: u64) -> std::io::Result<(Self, u8 /*slot*/)>;
    pub fn poll(&mut self) -> Vec<ServerMsg>;                 // non-blocking drain
    pub fn send(&mut self, msg: &ClientMsg) -> std::io::Result<()>;
    pub fn ping_ms(&self) -> u32;
}
pub struct NetSession { /* like LocalSession but lockstep */ }
impl NetSession {
    pub fn new(game: Game, local_slot: u8, delay: u32, client: NetClient) -> Self;
    pub fn submit(&mut self, cmds: Vec<Command>);             // queued for turn = turn + delay; sent as TurnCommands for that turn
    pub fn step_tick(&mut self, events: &mut Vec<SimEvent>) -> StepOutcome;  // enum: Ran, WaitingForBundle, Desync(u32)
    pub fn advance_turn(&mut self, events: &mut Vec<SimEvent>) -> bool;      // 4 x step_tick; false if stalled
    pub fn turn(&self) -> u32; pub fn world(&self) -> &World; pub fn game(&self) -> &Game;
    pub fn handle_messages(&mut self, msgs: Vec<ServerMsg>);   // TurnBundle -> buffer; Desync -> state; Pause -> state
    pub fn status(&self) -> NetStatus;                         // Waiting(slot) | Desync(turn) | Running | Ended
}
```
Rules: a client may execute a turn only when its `TurnBundle { turn }` has arrived; `step_tick` returns
`WaitingForBundle` and does nothing otherwise. Turns < D have empty bundles (the server accepts
`TurnCommands` for them but the first D turns simply execute with no commands). The client sends
`TurnCommands { turn: T + D }` after it finishes executing turn T (and for turns where it has nothing to
say, an empty list). Checksum: after executing a turn where `turn % 20 == 0`, send `Checksum { turn,
hash: world.checksum() }`. On `Desync { turn }` → status Desync, the app pauses and writes the world dump
to `logs/desync_<turn>_slot<slot>.txt` (a plain-text `dbg`/`Debug` dump plus checksum).
`hf_net/tests/network.rs` — the acceptance test: `start_server(0)`, two `NetClient`s connect to
127.0.0.1:port with the same `data_hash` (from `hf_data::load_default` + `hash::data_hash`), host sends
SetSettings + StartRequest after both Ready; both build `World::new(seed)` + `Game` + `NetSession` with
delay 2; run 500 turns (2000 ticks), each submitting a `Move` command every 10 turns for its own units
(spawned identically on both sides before Start; commands executed by player 0 and player 1 respectively);
assert both sessions reach turn 500, their `world.checksum()` values are equal, and a deliberate mismatch
(tampering one world) makes the server emit `Desync`. Also assert a client cannot execute a turn before its
bundle arrives (delay the host's submission and check `step_tick` returns `WaitingForBundle`).

### LAN discovery — `lan.rs`
`pub fn advertise(port: u16, name: &str) -> std::io::Result<DiscoveryHandle>` broadcasting a small UTF-8
payload (`HEARTHFALL|<protocol>|<port>|<name>`) to 255.255.255.255:47801 every second and
`pub fn browse(timeout: Duration) -> Vec<LanHost>` listening on 47801 (SO_REUSEADDR is not in std — set
`set_broadcast(true)` on the sender, bind 0.0.0.0:47801 on the listener, read with a timeout). A test sends
and receives on loopback (bind 127.0.0.1) without needing a network. Installed `if let` errors must never
panic when broadcast fails (no network) — the handle stays alive and retries.

### Lobby UI — `screens/{menu,setup,lobby}.rs` (child `lobby-ui`)
- `menu.rs`: main menu — title "HEARTHFALL", buttons: Play (Skirmish), Multiplayer (Host / Join / LAN list),
  Options (placeholder), Quit. Pure drawing + hit-testing returning an action enum.
- `setup.rs`: skirmish setup — map name, size, era, mode, population, speed, opponents (AI difficulty
  placeholders for now), Start / Back.
- `lobby.rs`: the lobby screen over a `LobbyState` — 8 slot rows (name, ready, team, colour, host star),
  settings summary, chat log (last 8 lines) + an input line, Ready toggle, Start (host only), Leave;
  returns `LobbyAction` values (`Ready(bool)`, `SetSlot(u8)`, `Start`, `Leave`, `Chat(String)`).
Parent glue: client app states `Menu → Lobby → Game`; Enter focuses chat, Escape closes; the net session
replaces `LocalSession` in the game state; `--net-connect <addr>` / `--net-host <port>` CLI flags allow a
scripted smoke run without UI; a `--demo net` headless run prints `demo net: turn <t> checksum <h>`.
