//! The Hearthfall wire protocol: lobby state, lockstep traffic and chat.
//!
//! The message set is closed. Postcard encodes enum variants by declaration
//! order, so adding, removing or reordering variants changes the wire format
//! and requires a new [`PROTOCOL_VERSION`]. See `docs/PROTOCOL.md` for the
//! meaning and units of every field.

use hf_sim::Command;
use serde::{Deserialize, Serialize};

/// Protocol revision carried by `Hello` and checked by the relay.
pub const PROTOCOL_VERSION: u32 = 1;
/// TCP port of a relay when no explicit port is given.
pub const DEFAULT_PORT: u16 = 47800;
/// UDP port used for LAN discovery broadcasts.
pub const LAN_DISCOVERY_PORT: u16 = 47801;
/// Maximum number of player slots in a lobby or match.
pub const MAX_PLAYERS: usize = 8;
/// Frequency, in turns, of world-checksum exchange between clients.
pub const CHECKSUM_EVERY_TURNS: u32 = 20;
/// Largest allowed lockstep input delay in turns (the range is 2..=6).
pub const MAX_INPUT_DELAY: u32 = 6;
/// Smallest allowed lockstep input delay in turns.
pub const MIN_INPUT_DELAY: u32 = 2;
/// Default lockstep input delay in turns.
pub const DEFAULT_INPUT_DELAY: u32 = 2;
/// Window, in seconds, before a silent slot may be dropped or handed to AI.
pub const DISCONNECT_GRACE_SECONDS: u32 = 60;

/// Whether `delay` (in turns) is an allowed lockstep input delay.
pub fn is_valid_input_delay(delay: u32) -> bool {
    (MIN_INPUT_DELAY..=MAX_INPUT_DELAY).contains(&delay)
}

/// Audience of a chat message.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatScope {
    /// Every player in the lobby or match.
    All,
    /// Players on the sender's team only.
    Team,
    /// Spectators only.
    Spectators,
}

/// Why the relay refused a connection or a request.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    /// `Hello::protocol` differs from [`PROTOCOL_VERSION`].
    Version,
    /// `Hello::data_hash` differs from the host's game-data hash.
    DataHash,
    /// All [`MAX_PLAYERS`] slots are occupied.
    Full,
    /// The match has already started.
    Starting,
    /// Another slot already uses the requested player name.
    NameTaken,
    /// A slot was named that this connection does not control.
    BadSlot,
    /// A reconnect token does not belong to any known slot.
    Token,
}

/// One seat in the lobby.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbySlot {
    /// Player name; empty for an unoccupied seat.
    pub name: String,
    /// Whether this player marked the seat ready.
    pub ready: bool,
    /// Team index (0..[`MAX_PLAYERS`]).
    pub team: u8,
    /// Player colour index (0..[`MAX_PLAYERS`]).
    pub colour: u8,
    /// Whether the seat is taken by a human or an AI.
    pub occupied: bool,
    /// Whether an AI controls this seat.
    pub ai: bool,
    /// Last measured round-trip time in milliseconds; 0 when unknown or AI.
    pub ping_ms: u32,
}

/// Match settings the host chooses in the lobby.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbySettings {
    /// Game speed in thousandths of normal (1000 = 1.0x).
    pub speed_permille: u32,
    /// Population cap per player.
    pub population: u16,
    /// Map name or key.
    pub map: String,
    /// Map edge length in tiles.
    pub map_size: u16,
    /// First era (1..=4).
    pub start_era: u8,
    /// Final era (1..=4).
    pub end_era: u8,
    /// Game mode name, e.g. `"standard"`.
    pub mode: String,
    /// Whether the whole map is visible from the start.
    pub reveal_map: bool,
    /// Whether team assignments are locked.
    pub lock_teams: bool,
    /// Non-aggression treaty length in minutes; 0 disables it.
    pub treaty_minutes: u8,
    /// Whether cheats are enabled.
    pub cheats: bool,
}

impl Default for LobbySettings {
    fn default() -> Self {
        Self {
            speed_permille: 1000,
            population: 200,
            map: "default".to_string(),
            map_size: 64,
            start_era: 1,
            end_era: 4,
            mode: "standard".to_string(),
            reveal_map: false,
            lock_teams: false,
            treaty_minutes: 0,
            cheats: false,
        }
    }
}

impl LobbySlot {
    /// An unoccupied seat with the given team and colour.
    pub fn empty(team: u8, colour: u8) -> Self {
        Self {
            name: String::new(),
            ready: false,
            team,
            colour,
            occupied: false,
            ai: false,
            ping_ms: 0,
        }
    }
}

/// The complete lobby as broadcast by the relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyState {
    /// Exactly [`MAX_PLAYERS`] seats, in slot order.
    pub slots: Vec<LobbySlot>,
    /// Current match settings.
    pub settings: LobbySettings,
    /// Slot index of the host.
    pub host: u8,
    /// Whether a match has started from this lobby.
    pub in_progress: bool,
}

impl LobbyState {
    /// A fresh lobby with [`MAX_PLAYERS`] empty seats and `host` as host.
    ///
    /// Seat `i` starts with team `i` and colour `i`.
    pub fn new(host: u8) -> Self {
        let mut slots = Vec::with_capacity(MAX_PLAYERS);
        for index in 0..MAX_PLAYERS {
            let seat = index as u8;
            slots.push(LobbySlot::empty(seat, seat));
        }
        Self {
            slots,
            settings: LobbySettings::default(),
            host,
            in_progress: false,
        }
    }
}

/// Messages sent from a client to the relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMsg {
    /// First message on a connection: protocol revision, game-data hash,
    /// player name and, on reconnect, the token received in `Welcome`.
    Hello {
        protocol: u32,
        data_hash: u64,
        name: String,
        token: Option<u32>,
    },
    /// Ask the relay for a specific seat. A seat is assigned by the relay and
    /// can never be changed to another one from the client.
    SetSlot { slot: u8 },
    /// Host only: replace the lobby settings.
    SetSettings { settings: LobbySettings },
    /// Mark the sender's seat ready or not ready.
    Ready { ready: bool },
    /// Host only: start the match once every occupied human seat is ready.
    StartRequest,
    /// The sender's commands for `turn` (an empty list is a valid submission).
    TurnCommands { turn: u32, cmds: Vec<Command> },
    /// The sender's world checksum after executing `turn`.
    Checksum { turn: u32, hash: u64 },
    /// A chat line for the given audience.
    Chat { scope: ChatScope, text: String },
    /// Round-trip probe; `time_ms` is an opaque client timestamp echoed back.
    Ping { id: u32, time_ms: u32 },
    /// Host's pause intent; pause is client-side in protocol version 1.
    PauseRequest { pause: bool },
    /// The sender is leaving the lobby or match voluntarily.
    Leave,
}

/// Messages sent from the relay to a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMsg {
    /// Admission succeeded: the seat assigned to this connection and the token
    /// to present on reconnect.
    Welcome { slot: u8, token: u32 },
    /// Admission or request failed; the connection may be closed afterwards.
    Reject { reason: RejectReason },
    /// A new lobby snapshot, broadcast on every lobby change.
    Lobby { state: LobbyState },
    /// The match begins with these settings and this world RNG seed.
    Start { settings: LobbySettings, seed: u64 },
    /// Every active seat's commands for `turn`, tagged by slot in slot order.
    /// Broadcast only after all active seats submitted for that turn.
    TurnBundle { turn: u32, cmds: Vec<(u8, Command)> },
    /// A chat line; `from` is the sender's slot as stamped by the relay.
    Chat {
        from: u8,
        scope: ChatScope,
        text: String,
    },
    /// `slot` missed its submission for the current turn; the match waits.
    Waiting { slot: u8 },
    /// `slot` stops being an active seat at `turn`; apply on that turn.
    Dropped { slot: u8, turn: u32 },
    /// Clients reported different checksums for `turn`.
    Desync { turn: u32 },
    /// Match state for a reconnecting client or spectator, with every turn
    /// bundle issued so far in order.
    Catchup {
        settings: LobbySettings,
        seed: u64,
        bundles: Vec<(u32, Vec<(u8, Command)>)>,
    },
    /// Reply to `Ping`, echoing `id` and `time_ms` unchanged.
    Pong { id: u32, time_ms: u32 },
}
