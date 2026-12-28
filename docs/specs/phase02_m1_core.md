# Phase 02 — M1 Core (tasks 1.1, 1.2, 1.3, 1.4)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and SPEC
sections 3, 4.1, 4.2, 4.4.** This applies to every message of this session. Do not run git commit/push.

## Scope (do all four tasks in this session, in this order)

- 1.1 `Pos`, ids, PCG32, integer distance (`i64::isqrt`).
- 1.2 Determinism lints and `clippy.toml` files.
- 1.3 Entity store with generations.
- 1.4 `World`, `Command`, `step`, `checksum`, determinism test.

## Parallel split with subagents (do this)

Start **two** children in one batch, both in this working tree, then integrate yourself:

| child name | owns (only these files) |
|---|---|
| `core` | `crates/hf_core/Cargo.toml` and `crates/hf_core/src/{lib,pos,ids,rng,math,consts}.rs` |
| `simstore` | `crates/hf_sim/Cargo.toml` and `crates/hf_sim/src/{entity,store,command,event,player}.rs` |

Neither child may edit anything else (no `hf_sim/src/lib.rs`, no `world.rs`, no `PROGRESS.md`, no other
crate). The parent (you) owns after they finish: `crates/hf_sim/src/{lib,world,apply,checksum}.rs`,
`crates/hf_sim/tests/determinism.rs`, the four `clippy.toml` files, the `#![deny(clippy::float_arithmetic)]`
lines in `hf_core/src/lib.rs`, `hf_sim/src/lib.rs`, `hf_mapgen/src/lib.rs`, `hf_ai/src/lib.rs`, then
`PROGRESS.md`, `docs/DECISIONS.md` and the final `./check.sh`.

Temporary compile errors while a child is mid-write are expected; do not "fix" a child's file yourself —
message it (`send_message`) or wait, and only touch its files after it reports finished.

## Closed API contract (exact names and shapes — later phases build on these)

### `hf_core` (dependency: `serde = { workspace = true }`)

`consts.rs`:
```rust
pub const TILE_POS: i32 = 1000;          // position units per tile
pub const TICKS_PER_SECOND: u32 = 20;
pub const TICK_MS: u32 = 50;
pub const RES_SCALE: i64 = 1000;         // resources stored in thousandths
pub const PLAYER_MAX: usize = 8;
pub const NATURE_RAW: u8 = 255;
pub const MAX_SELECTION: usize = 100;
pub const TURN_TICKS: u32 = 4;           // ticks per network turn
```

`pos.rs`:
```rust
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pos { pub x: i32, pub y: i32 }

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tile { pub x: u16, pub y: u16 }

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self;
    pub const fn from_tile(t: Tile) -> Self;     // (x*1000, y*1000)
    pub const fn tile_center(t: Tile) -> Self;   // (x*1000+500, y*1000+500)
    pub const fn tile(self) -> Tile;             // div_euclid(TILE_POS), clamp to u16 (negative -> 0)
    pub fn dist_sq(self, other: Pos) -> i64;     // i64 arithmetic, no overflow for map-sized values
    pub fn dist(self, other: Pos) -> i64;        // integer sqrt of dist_sq
    pub fn chebyshev_tiles(self, other: Pos) -> i32; // max(|dx|,|dy|) in whole tiles (div_euclid)
}
```

`ids.rs`:
```rust
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId { pub index: u32, pub generation: u32 }   // Ord by (index, generation)
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u8);
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DefId(pub u16);
impl PlayerId {
    pub const NATURE: PlayerId = PlayerId(255);
    pub const fn index(self) -> usize;            // self.0 as usize
    pub const fn is_nature(self) -> bool;         // self.0 == 255
    pub const fn is_player(self) -> bool;         // self.0 < 8
}
```

`rng.rs` — PCG32 XSH-RR (pcg32_random_r), the only RNG in the project:
```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pcg32 { state: u64, inc: u64 }
impl Pcg32 {
    pub fn new(seed: u64, stream: u64) -> Self;  // pcg32_srandom_r: state=0; inc=(stream<<1)|1; step; state+=seed; step
    pub fn next_u32(&mut self) -> u32;
    pub fn next_u64(&mut self) -> u64;           // high 32 bits from first draw
    pub fn below(&mut self, n: u32) -> u32;      // uniform [0, n), deterministic; n == 0 -> 0
    pub fn range(&mut self, lo: i32, hi: i32) -> i32; // inclusive, lo > hi -> lo
    pub fn chance(&mut self, permille: u32) -> bool;  // below(1000) < permille
}
```
Test vector (`crates/hf_core/src/rng.rs` `#[cfg(test)]`): `Pcg32::new(42, 54)` must yield, in order,
`0xa15c02b7, 0x7b47f409, 0xba1d3330, 0x83d2f293, 0xbfa4784b, 0xcbed606e`.

`math.rs`: `pub fn isqrt(n: i64) -> i64` (floor sqrt via `i64::isqrt`, n < 0 -> 0), `pub fn clamp_i32(v, lo, hi) -> i32`.

`lib.rs`: re-export (`pub use pos::{Pos, Tile};` etc.), module list, doc comment. **No** lint attributes yet.

### `hf_sim` (deps: `hf_core = { path = "../hf_core" }`, `serde = { workspace = true }`, `postcard = { workspace = true }`)

`entity.rs`:
```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity { pub id: EntityId, pub def: DefId, pub owner: PlayerId, pub pos: Pos, pub hp: i32 }
```
(`unit`/`building`/`resource` fields are added by the tasks that introduce them.)

`store.rs`:
```rust
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EntityStore { /* Vec<Option<Entity>> slots, Vec<u32> free, Vec<u32> generations */ }
impl EntityStore {
    pub fn new() -> Self;
    pub fn insert(&mut self, def: DefId, owner: PlayerId, pos: Pos, hp: i32) -> EntityId;
    pub fn get(&self, id: EntityId) -> Option<&Entity>;
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity>;
    pub fn remove(&mut self, id: EntityId) -> Option<Entity>;  // pushes the slot to the free list and bumps its generation
    pub fn contains(&self, id: EntityId) -> bool;
    pub fn iter(&self) -> impl Iterator<Item = &Entity>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}
```
Slot reuse: the lowest free index is reused; the generation of a slot only ever increases; a removed id
never resolves again (`get`/`get_mut`/`contains` and `remove` all return `None` for a stale id).

`command.rs` (serde-derived, copies cheap):
```rust
pub enum Resource { Food, Timber, Gold, Stone }          // index() -> usize in that order, ALL = [..]
pub enum Stance { Aggressive, Defensive, HoldGround, NoAttack }
pub enum Formation { Line, Box, Staggered, Flank }
pub enum Relation { Ally, Neutral, Enemy }
pub enum Target { Pos(Pos), Entity(EntityId) }
pub enum Command {
    Move { units: Vec<EntityId>, to: Pos, queue: bool },
    AttackMove { units: Vec<EntityId>, to: Pos, queue: bool },
    Attack { units: Vec<EntityId>, target: EntityId, queue: bool },
    Gather { units: Vec<EntityId>, target: EntityId, queue: bool },
    Build { units: Vec<EntityId>, def: DefId, tile: Tile, queue: bool },
    Repair { units: Vec<EntityId>, target: EntityId, queue: bool },
    Patrol { units: Vec<EntityId>, to: Pos },
    Guard { units: Vec<EntityId>, target: EntityId },
    Follow { units: Vec<EntityId>, target: EntityId },
    Stop { units: Vec<EntityId> },
    SetStance { units: Vec<EntityId>, stance: Stance },
    SetFormation { units: Vec<EntityId>, formation: Formation },
    Garrison { units: Vec<EntityId>, target: EntityId },
    Ungarrison { building: EntityId },
    TownBell { hall: EntityId, ring: bool },
    Train { building: EntityId, def: DefId, count: u16 },
    CancelQueue { building: EntityId, slot: u16 },
    Research { building: EntityId, def: DefId },
    SetRally { building: EntityId, target: Target },
    Delete { entity: EntityId },
    Deploy { units: Vec<EntityId>, deployed: bool },
    MarketBuy { res: Resource },
    MarketSell { res: Resource },
    Tribute { to: PlayerId, res: Resource, amount: i64 },
    SetDiplomacy { to: PlayerId, relation: Relation },
    Resign,
    Cheat { code: u16 },
}
```
`event.rs` (never stored in `World`):
```rust
pub enum SimEvent { Attacked { target: EntityId, by: EntityId }, Died { id: EntityId },
                    Built { id: EntityId }, ResearchDone { player: PlayerId, def: DefId } }
```
`player.rs`:
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player { pub id: PlayerId, pub active: bool, pub resources: [i64; 4] }  // thousandths
impl Player { pub fn new(id: PlayerId) -> Self }   // active for 0..8, resources [200_000, 200_000, 100_000, 200_000]
```

### Parent-owned files in `hf_sim`

`lib.rs`: modules `command, entity, event, player, store, apply, world, checksum` (+ `#![deny(clippy::float_arithmetic)]`
added in task 1.2), re-exports of the public types.

`world.rs`:
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World { pub tick: u32, pub rng: Pcg32, pub entities: EntityStore, pub players: Vec<Player> /* len 8 */ }
impl World {
    pub fn new(seed: u64) -> Self;                     // rng = Pcg32::new(seed, 0x4846_4641_4c4c), tick 0, players 0..8
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>);
    pub fn checksum(&self) -> u64;                     // checksum.rs: FNV-1a 64 over postcard::to_allocvec(self)
    pub fn player(&self, id: PlayerId) -> Option<&Player>;
}
```
`apply.rs`: `pub fn apply_command(world: &mut World, issuer: PlayerId, cmd: &Command, events: &mut Vec<SimEvent>) -> bool`.
At this phase the only command with an effect is `Delete { entity }`: it removes the entity when it exists
and its `owner == issuer`, pushes `SimEvent::Died { id }`, and returns true; otherwise the command is ignored
(returns false, nothing changes, no panic). Every other command is validated for shape only and returns
false for now — later tasks fill them in. `step` calls `apply_command` for every command in order, then
increments `tick` (wrapping_add(1)). No command may ever panic, on any id or issuer (including
`PlayerId(255)`).

`tests/determinism.rs`: build two `World::new(7)`; insert 30 entities at deterministic positions of your
choice; feed both worlds the identical scripted command list per tick over 1000 ticks (includes `Delete`
of existing ids, `Delete` of stale/never-created ids, `Move`, `Stop`, and a command from `PlayerId(255)`);
assert `world_a.checksum() == world_b.checksum()` at every multiple of 100 ticks, that the checksums are
not all equal over time (something changed), that `World::new(1).checksum() != World::new(2).checksum()`,
and that entity count dropped by exactly the number of valid Deletes. Keep this test passing forever.

## Task 1.2 specifics

- Add `#![deny(clippy::float_arithmetic)]` as the first line of `hf_core/src/lib.rs`, `hf_sim/src/lib.rs`,
  `hf_mapgen/src/lib.rs`, `hf_ai/src/lib.rs`.
- Write `clippy.toml` in each of those four crate roots:
  `disallowed-types = ["std::collections::HashMap","std::collections::HashSet","std::time::Instant","std::time::SystemTime"]`.
- Prove the lint bites: temporarily add `pub fn _lint_probe() -> f32 { 1.0f32 + 2.0f32 }` to `hf_sim/src/lib.rs`,
  run `./check.sh`, confirm it fails (`clippy::float_arithmetic`), then remove the probe and confirm green.
  Paste both results in the report. Do not leave the probe in the tree.

## Acceptance

```
./check.sh; echo "check rc=$?"
cargo test -p hf_core 2>&1 | tail -12
cargo test -p hf_sim 2>&1 | tail -12
```

Expected: `check rc=0`, the RNG vector test and store/determinism tests listed as passing.

## Report

Report format from `docs/RULES.md`; list child → files.
