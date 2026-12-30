# Phase 05 — M4 Units through the command pipeline (tasks 4.1, 4.2, 4.3)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC
sections 4.1–4.4, 5.4, 7 (Game), 9 (client/selection/HUD) and the phase-04 data files.** Applies to
every message of this session. No git commit/push.

## Scope

- 4.1 `LocalSession`: commands go into turn bundles, then `Game::step`.
- 4.2 Spawn units, draw them, click and box selection.
- 4.3 Right-click `Move` in straight lines, interpolation, control groups.

No pathfinding yet (M5), no buildings yet (M7), no combat yet (M9). A `Move` is a straight line.

## Parallel split with subagents

Round 1 — spawn both in one batch:

| child | owns (only these files) |
|---|---|
| `sim-move` | `crates/hf_sim/src/entity.rs` (extend), `crates/hf_sim/src/systems/mod.rs`, `crates/hf_sim/src/systems/movement.rs` |
| `net-session` | `crates/hf_net/Cargo.toml`, `crates/hf_net/src/session.rs` (and `crates/hf_net/src/lib.rs`) |

Round 2 — after both are in and `./check.sh` is green, spawn both in one batch while you write the glue:

| child | owns (only these files) |
|---|---|
| `client-render` | `crates/hf_client/src/render/entities.rs` |
| `client-select` | `crates/hf_client/src/selection.rs` |

Parent (you): `hf_ai` (`crates/hf_ai/Cargo.toml`, `src/lib.rs`, `src/game.rs`), `hf_sim/src/{world,apply,lib}.rs`
and `hf_core/src/math.rs` (`facing_from_delta`), `hf_net/tests/local_session.rs`, `hf_client/src/{app,main}.rs`
and `render/mod.rs`, `docs/DECISIONS.md`, `PROGRESS.md`, final `./check.sh`.

## Closed contract

### `hf_core::math`

```rust
/// 8-way facing from a delta: 0 E, 1 SE, 2 S, 3 SW, 4 W, 5 NW, 6 N, 7 NE (y grows south).
/// (0,0) returns 0. Uses ratio tests: |dx| >= 2*|dy| -> E/W, |dy| >= 2*|dx| -> S/N, else diagonal.
pub fn facing_from_delta(dx: i32, dy: i32) -> u8;
```

### `hf_sim` changes

`entity.rs` — `UnitState` and `Order`, `Entity` gains `pub unit: Option<UnitState>`:
```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order { Idle, Move { to: Pos } }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitState { pub stance: Stance, pub facing: u8, pub order: Order }
impl UnitState { pub fn idle() -> Self; }     // Aggressive, facing 0, Idle
```
`systems/movement.rs`:
```rust
pub fn run(world: &mut World);   // for every entity with unit+Move order: step = def.speed / 20 position units per tick
```
Movement rule: `let step = speed / 20;` (integer division; speeds are multiples of 20 so it is exact).
`dx = to.x - pos.x, dy = to.y - pos.y`, `d = isqrt(dx*dx + dy*dy)` (i64). If `d <= step` → `pos = to`,
`order = Idle`, facing from (dx, dy) when d > 0. Else `pos.x += (dx as i64 * step as i64 / d) as i32`
(same for y), `facing = facing_from_delta(dx, dy)`. A unit already at the target becomes Idle. Iterate in
entity-slot order so the result is deterministic.

`world.rs`:
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub tick: u32, pub rng: Pcg32, pub entities: EntityStore, pub players: Vec<Player>,
    pub data: GameData,          // NEW: the loaded definitions travel with the world (part of the checksum)
}
impl World {
    pub fn new(seed: u64) -> Self;                              // data = embedded default (cached in a OnceLock, cloned)
    pub fn new_with(seed: u64, data: GameData) -> Self;
    pub fn spawn_unit(&mut self, def: DefId, owner: PlayerId, pos: Pos) -> Option<EntityId>;
        // None unless def is a unit; hp = def.hp; unit = Some(UnitState::idle())
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>);
        // order: apply all commands in order, then systems::movement::run(self), then tick += 1
    pub fn event_tick(&self) -> u32;                            // = tick (helper)
}
```
`apply.rs`: `Command::Move { units, to, .. }` now applies: for each id in `units`, if the entity exists,
`owner == issuer`, and has `unit: Some(u)` → `u.order = Order::Move { to }`; `Command::Stop { units }` →
`order = Idle`. The `queue` flag is ignored until M19 (record in DECISIONS). Duplicate ids are harmless;
unknown/stale/other-owner ids are ignored; the command returns true when at least one unit was changed.
`apply_command` reads definitions from `world.data` when it needs them.

### `hf_ai::Game` (hf_ai deps: hf_core, hf_data, hf_sim, serde)

```rust
// crates/hf_ai/src/game.rs
pub struct Game { pub world: World }
impl Game {
    pub fn new(seed: u64) -> Self;
    pub fn from_world(world: World) -> Self;
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>);
        // AI thinking hooks here (every 10 ticks, staggered per player; no AI yet) then self.world.step(cmds, events)
    pub fn checksum(&self) -> u64;   // = world.checksum()
}
```
`hf_ai/src/lib.rs`: `pub mod game; pub use game::Game;` (keep `#![deny(clippy::float_arithmetic)]`).

### `hf_net::LocalSession` (hf_net deps: hf_core, hf_data, hf_sim, hf_ai, serde, postcard)

```rust
// crates/hf_net/src/session.rs
pub struct LocalSession { /* game, local_player, turn: u32, tick_in_turn: u32, input_delay: u32, queue: Vec<Vec<(PlayerId, Command)>> */ }
impl LocalSession {
    pub fn new(game: Game, player: PlayerId) -> Self;     // input_delay = 2 turns, turn 0, tick_in_turn 0
    pub fn with_input_delay(game: Game, player: PlayerId, delay: u32) -> Self;
    pub fn submit(&mut self, cmds: Vec<Command>);          // schedule the player's commands for turn = self.turn + input_delay
    pub fn step_tick(&mut self, events: &mut Vec<SimEvent>);
        // one tick: on tick_in_turn == 0 take the bundle for self.turn (commands queued for this turn, else empty)
        // and pass them to game.step; other ticks of the turn pass &[]. After TURN_TICKS (hf_core::consts::TURN_TICKS = 4)
        // ticks, tick_in_turn wraps to 0 and turn += 1. Events append to `events`.
    pub fn advance_turn(&mut self, events: &mut Vec<SimEvent>);   // 4 x step_tick
    pub fn turn(&self) -> u32;          // turn currently being executed = turns fully advanced
    pub fn tick_in_turn(&self) -> u32;
    pub fn local_player(&self) -> PlayerId;
    pub fn world(&self) -> &World;
    pub fn game(&self) -> &Game;
    pub fn pending_bundle_len(&self, turn: u32) -> usize;   // commands queued for a turn (for tests)
}
```
Semantics that the tests must pin: commands submitted during turn T are NOT executed during turn T or T+1
but start exactly at the first tick of turn T+2 (delay 2); submitting inside a turn that is already
partially advanced schedules for `turn + delay` where `turn` is the turn in progress (if `tick_in_turn > 0`,
that turn's bundle has already been consumed, so it lands in `turn + delay`); turns with no commands
execute empty bundles; `advance_turn` is exactly `TURN_TICKS` teleports.

`crates/hf_net/tests/local_session.rs`: spawn 4 settlers with `World::new(7)` + `spawn_unit` via
`data.unit_key("settler")`, wrap in `Game::from_world`, `LocalSession::new(game, PlayerId(0))`;
`submit(vec![Command::Move { units, to: Pos::new(22_500, 21_500), queue: false }])`; run turns and assert:
no unit position changes during turns 0 and 1, the first displacement happens exactly on the first tick of
turn 2, no unit ever moves more than `speed/20 = 45` position units in one tick, every unit reaches the
target and its order becomes Idle within 300 ticks, and two identical sessions have equal checksums at
every 100 ticks (determinism, 1000 ticks). (The exact 45-per-tick arithmetic belongs to a single unit with
no neighbours — phase 06 adds separation, so do not pin exact per-tick displacement for a group here.)

### `hf_client::render::entities` (child `client-render`)

```rust
pub struct EntityView { pub anim_ms: u32 }   // client-side animation clock, advanced by the app
// draws every entity that has unit: Some(u), in painter's order (screen_y ascending, ties by EntityId):
pub fn draw_units(world: &World, atlas: &Atlas, cam: &Camera, vp: (f32, f32), sel: &Selection,
                  interp: &Positions, anim_ms: u32);
```
- screen position: `pos_to_iso(p.x, p.y)` (interpolated position `Positions::pos_of(id, world, alpha)`) →
  `cam.screen_of(iso, vp)`; the sprite is drawn centred on that point, offset up by half its height.
- frame key: `unit/<key>/<anim>/<dir>/<idx>` with `key = def.key`, `dir = u.facing`, anim = `idle` when
  `order == Idle` else `move`; frame count 2 (idle, 120 ms each) / 4 (move, 90 ms each);
  `idx = (anim_ms / dur) % count`. Missing frame → skip drawing, no panic.
- player colour tint: owner 0 → (0.85, 0.90, 1.0), owner 1 → (1.0, 0.85, 0.80), others by index
  `(0.9, 0.9, 0.9 - 0.05 * idx)`; buildings/neutral colour = white.
- selected units: a light ellipse-ish outline under the sprite (4 short `draw_line` segments around the
  feet, colour (1.0, 1.0, 1.0, 0.9), radius 14 px) and a 2 px selection bracket;
  every unit shows a 22×3 px health bar above the head: background (0.1,0.05,0.05,0.8), fill
  (0.2,0.85,0.25,1.0) scaled by hp / def.hp.
- `pub struct Positions` (interpolation store, part of `render/entities.rs`):
  ```rust
  pub struct Positions { /* BTreeMap<EntityId, Pos> previous tick positions */ }
  impl Positions {
      pub fn snapshot(&mut self, world: &World);        // call once per executed sim tick (before stepping)
      pub fn pos_of(&self, id: EntityId, world: &World, alpha: u8) -> Pos;
          // previous if known and still alive, lerped to current by alpha/255 using i64 math; current otherwise
  }
  ```

### `hf_client::selection` (child `client-select`)

```rust
#[derive(Default)]
pub struct Selection { pub units: Vec<EntityId> }
impl Selection {
    pub fn clear(&mut self);
    pub fn click(&mut self, id: EntityId, shift: bool);       // no shift: replace with [id]; shift: toggle id
    pub fn add(&mut self, ids: &[EntityId]);                  // append unique, keep order, cap MAX_SELECTION (100)
    pub fn retain_alive(&mut self, world: &World);            // drop ids that no longer exist or lost unit state
    pub fn len(&self) -> usize;  pub fn is_empty(&self) -> bool;
}
/// Own units whose sprite centre lies inside the screen rect (x0,y0,x1,y1); sorted by screen y then EntityId.
pub fn units_in_rect(world: &World, cam: &Camera, vp: (f32, f32), rect: (f32, f32, f32, f32),
                     owner: PlayerId) -> Vec<EntityId>;
/// Nearest own unit whose sprite centre is within 22 px of the screen point (ties by EntityId).
pub fn unit_at_point(world: &World, cam: &Camera, vp: (f32, f32), pt: (f32, f32), owner: PlayerId) -> Option<EntityId>;
```
Unit tests (`#[cfg(test)]` in `selection.rs`): click/shift-toggle/add cap/dedupe/retain_alive; box select
with a camera at a known position returns the expected ids; point pick hits the nearest; empty results.

### Parent glue

`app.rs` / `main.rs`:
- `App` now owns `Option<LocalSession>` (only in `--demo match`), a `Selection`, a `Positions`, `anim_ms`
  and the `FixedClock`. New CLI: `--demo match`, `--fixed-dt <ms>` (when set the clock advances by that
  many ms per frame instead of real frame time; makes screenshots/tests deterministic).
- Selection input (real window, any demo): left click selects the own unit under the cursor (through
  `unit_at_point`), left-drag draws a rectangle (draw it while dragging, 1 px white) and on release
  box-selects through `units_in_rect`; shift adds/toggles; click on empty ground clears. Right click with
  a non-empty selection: compute the position under the cursor (`camera.iso_of_screen` → `iso_to_pos` →
  clamp to the map bounds) and call `session.submit(vec![Command::Move { units: sel.units.clone(), to,
  queue: false }])`.
- `--demo match`: `World::new(7)`; spawn for PlayerId(0) at tiles (20..24, 20..24): 6 `settler`,
  4 `levy`, 2 `bowman`, 2 `outrider`, 1 `knight` (positions deterministic, e.g. a 4-wide grid starting
  tile (20,20)); wrap in `Game::from_world` + `LocalSession::new(game, PlayerId(0))`. Scripted, no real
  input: at the first tick of turn 0 box-select the 6 settlers (their ids), submit one Move to
  `Pos::new(25_000, 22_500)`, at turn 3 submit a second Move of the same 6 to `Pos::new(28_500, 26_500)`.
  Print once at the end: `demo match: units 15 selected 6 ticks <tick> moved <n>` where `<n>` counts
  settlers whose position differs from their spawn position.
- HUD line (top-left, under the FPS line): `tick <tick> turn <turn> selected <k>`.
- `--demo terrain` and `--demo sprites` keep working; `--demo match` draws terrain (the 64×64 demo map),
  units, minimap, HUD.

## Acceptance (run, paste output)

```
./check.sh; echo "check rc=$?"
cargo test -p hf_net 2>&1 | tail -12
cargo test -p hf_sim 2>&1 | tail -12
cargo test -p hf_client 2>&1 | tail -15
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo match --frames 150 --fixed-dt 50 --screenshot docs/screenshots/phase05.png
ls -l docs/screenshots/phase05.png
```

`docs/screenshots/phase05.png` is committed by Hermes. In the report paste the `demo match:` line.

## Report

Format from `docs/RULES.md`; list child → files.
