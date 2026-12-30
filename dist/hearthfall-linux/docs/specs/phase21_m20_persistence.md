# Phase 21 — M20 Persistence (tasks 20.1–20.4)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 8 (reconnect,
spectators, Catchup), 11 (replay test), 9 (screens: save/load, replay browser).** Every message. No git
commit/push.

Scope: 20.1 save and load (including multiplayer: host sends the save); 20.2 replays and viewer; 20.3
reconnect; 20.4 spectators.

## Subagent split
Round 1 (batch): `save` → `crates/hf_net/src/save.rs` + `crates/hf_net/tests/save.rs`;
`replay` → `crates/hf_net/src/replay.rs` + `hf_tools/src/bin/replay_verify.rs` + `tests/replay.rs`.
Round 2 (batch): `net-reconnect` → reconnect + spectator support in `crates/hf_net/src/{client,server,session}.rs`
+ `tests/network_reconnect.rs`; `client-persist-ui` → `crates/hf_client/src/screens/{replays,load}.rs`.
Parent: recording hooks in the client/session, app glue, docs, final check.

## Closed contract

### 20.1 Save / load — `save.rs`
```rust
pub const SAVE_MAGIC: [u8; 4] = *b"HFSV";
pub const SAVE_VERSION: u16 = 1;
#[derive(Serialize, Deserialize)]
pub struct SaveFile { pub version: u16, pub settings: MatchSettings, pub seed: u64, pub data_hash: u64,
                      pub world: World, pub saved_at_tick: u32 }
pub fn write_save(path: &Path, save: &SaveFile) -> std::io::Result<()>;   // magic + u16 version LE + postcard payload
pub fn read_save(path: &Path) -> std::result::Result<SaveFile, SaveError>;  // SaveError: Io, BadMagic, Version(u16), Corrupt(String)
```
Never panics on a bad/corrupt/short file — typed errors. Tests: round trip of a mid-match world (after 400
ticks with commands) → `read_save` gives an equal checksum; continuing 200 ticks on both worlds from the
same command script gives equal checksums; a wrong magic / truncated file / wrong version returns the right
error. Multiplayer: the host can save (its World is identical to every client's at the same tick); the save
screen lists `saves/*.hfsave` with tick and map name.

### 20.2 Replays — `replay.rs` (+ `replay_verify`)
```rust
pub const REPLAY_MAGIC: [u8; 4] = *b"HFRP";
#[derive(Serialize, Deserialize)]
pub struct Replay { pub version: u16, pub settings: MatchSettings, pub seed: u64, pub data_hash: u64,
    pub teams: Vec<u8>, pub turns: Vec<(u32, Vec<(u8, Command)>)>, pub checksums: Vec<(u32, u64)> }
impl Replay {
    pub fn record_turn(&mut self, turn: u32, cmds: Vec<(u8, Command)>);
    pub fn record_checksum(&mut self, turn: u32, hash: u64);
    pub fn verify(&self) -> Result<u64, String>;   // rebuilds the world (settings+seed+mode), applies every
        // recorded turn with the recorded commands (4 ticks per turn), and at each recorded checksum turn compares
        // world.checksum(); returns the final checksum or an error naming the first mismatching turn
    pub fn final_turn(&self) -> u32;
}
pub fn write_replay(path: &Path, r: &Replay) -> std::io::Result<()>;
pub fn read_replay(path: &Path) -> Result<Replay, String>;
```
`hf_tools/src/bin/replay_verify.rs`: `replay_verify <file.hfr>` → prints `replay ok turn <t> checksum <h>`
(exit 0) or `replay FAIL <turn> <got> != <want>` (exit 1). The client records a `Replay` for every match
(single-player from the LocalSession's bundles, multiplayer from the NetSession's received bundles) and
saves it to `replays/<timestamp>.hfr` when the game ends; the replay viewer (`screens/replays.rs`) lists
them, plays a replay into a World by applying bundles at a chosen speed (0.5×/1×/2×/4×), switches the
viewed player (fog + side) and shows the tick; Space pauses. Tests: a recorded 200-turn match verifies to
the same final checksum as the live run; tampering one command makes verify fail naming the turn.

### 20.3 Reconnect and 20.4 Spectators — `net-reconnect`
- The server keeps, per slot, the token handed out in `Welcome` and the full list of bundles since Start.
  A client connecting with `Hello { …, token: Some(t) }` matching a disconnected slot gets that slot back
  (Welcome), then immediately `Catchup { settings, seed, bundles }`; the NetSession fast-forwards: it
  applies turns from bundle 0 upward without waiting until it reaches the server's current turn, then
  resumes normal lockstep. While fast-forwarding it emits no `TurnCommands` for old turns; from the current
  turn on it behaves normally.
- A new connection after `Start` that is not a reconnect becomes a spectator: `Welcome { slot: 200 + n }`
  (a spectator id), then `Catchup` with every bundle and every subsequent `TurnBundle` broadcast; the
  server ignores `TurnCommands`/`SetSlot`/`SetSettings` from spectators. Spectators count as "delayed":
  they may lag up to 8 turns behind (the server buffers bundles per spectator and sends them at that
  offset — simplest: send every bundle immediately and let the spectator drop its display; record the
  choice in DECISIONS).
- Tests (`tests/network_reconnect.rs`): 2-client match; client B drops at turn 30; A continues; B
  reconnects with its token at turn 60 → gets Catchup, fast-forwards, both reach turn 120 with equal
  checksums; a late spectator connects at turn 40, receives Catchup + bundles and reaches the same
  checksum without ever sending commands.

### Client persist UI (`screens/{replays,load}.rs`)
`replays.rs`: list `replays/*.hfr` (name, map, size, tick count from the file); select → play/pause, speed
buttons (0.5× 1× 2× 4×), player-view buttons (View as player 0..n), a Back button; the replay draws through
the same game screen render path with a World rebuilt from the Replay (no session).
`load.rs`: list `saves/*.hfsave` (name, map, tick); Load → rebuild `World` from the file and enter the game
screen with a `LocalSession` wrapping it (single-player). Save button in the pause screen calls
`write_save`.
`--demo replay` (or `--replay <file>`) CLI flag for a headless screenshot of the viewer.
## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_net 2>&1 | tail -25
cargo run -q -p hf_tools --bin replay_verify -- <a replay file written by a test>
```
