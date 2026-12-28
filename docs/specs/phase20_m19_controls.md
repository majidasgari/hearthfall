# Phase 20 — M19 Controls (tasks 19.1–19.4)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 5.5 (formations),
5.5/9 (controls, QoL), SPEC 4.4 (Command enum).** Every message. No git commit/push.

Scope: 19.1 formations; 19.2 patrol, guard, follow, waypoints; 19.3 hotkey editor; 19.4 quality-of-life list.

## Subagent split
Round 1: `sim-orders` → `crates/hf_sim/src/systems/{formation,patrol}.rs` (new files) + `tests/orders.rs`.
Round 2 (batch): `client-hotkeys` → `crates/hf_client/src/hotkeys.rs` + `screens/options.rs` hotkey page +
`tests/hotkeys.rs`; `client-qol` → `crates/hf_client/src/ui/queue_panel.rs` (global production queue overlay)
+ range outlines in `render/entities.rs`.
Parent: `entity.rs` (formation, speed_cap, order queue), `apply.rs` (queue flag for every order, SetFormation,
Patrol, Guard, Follow), `movement.rs` (speed_cap), `world.rs` step order, client wiring, docs, final check.

## Closed contract

`UnitState` gains `pub formation: Formation`, `pub speed_cap: i32` (0 = none), `pub order_queue:
Vec<Order>` (FIFO of queued orders).
`Order` gains `Patrol { a: Pos, b: Pos, going_to_b: bool }`, `Guard { target: EntityId }`,
`Follow { target: EntityId }`, `Rally`-free.
- **Waypoints**: for any command with a `queue` flag (Move, AttackMove, Attack, Gather, Build, Repair):
  `queue == true` → the new order is pushed to `order_queue` instead of replacing the current order; when
  the current order finishes (arrival, target gone, Idle) the next queued order starts. `queue == false`
  clears the queue. `Stop` clears the queue too.
- **SetFormation { units, formation }**: stored per unit. Group Move (`Move`, `AttackMove`) with
  `units.len() >= 2`: compute formation slots around `to` sorted by EntityId (slot 0 at the centre front):
  Line: a line perpendicular to the group's travel direction (spacing 900 units); Box: a square ring;
  Staggered: alternating ±450 offsets along the line; Flank: two wings of half the units each, offset
  left/right. Each unit's `dest` = its slot; `speed_cap` = the slowest speed among the group (from
  `speed_of`); `speed_cap` is cleared when the unit arrives. Movement uses
  `min(speed/20, speed_cap/20).max(1)`.
- **Patrol { units, to }**: `order = Patrol { a: start pos, b: to, going_to_b: true }`, dest = b, moving;
  arrival at b flips `going_to_b` and sends it back to a; repeat until another order.
- **Guard { units, target }**: stay within 2 tiles of the target; auto-target only hostiles within 3 tiles
  of the guarded entity; return to the target's side when the fight ends.
- **Follow { units, target }**: move to stay within 1.5 tiles of the target (re-path when the target moves
  more than 2 tiles away).
`apply.rs` handles Patrol/Guard/Follow/SetFormation; `systems/patrol.rs` advances patrol flips and guard/
follow repositioning; `formation.rs` holds the slot math (pure, tested).
Tests (`orders.rs`): 6 units in each formation produce distinct in-bounds slots with the minimum pairwise
spacing 900 for Line/Box/Staggered; a group with a slow unit moves at the slow unit's speed; queue of 3
moves executes in order; patrol flips at both ends (2 flips in 2 legs); guard stays near its charge and
returns after the fight; follow tracks a moving target.

## 19.3 Hotkey editor — `hotkeys.rs` + options page
`hotkeys.rs`: `pub struct Hotkeys { pub bindings: BTreeMap<String, KeyChord> }` with defaults for every
SPEC 9 control (idle settler `.`, idle military `,`, go to Hall `H`, jump to last alert `Space`, chat
`Enter`, pause `F3`, attack-move `A`, patrol, guard, follow, stop `S`, control groups `Ctrl+0..9`, command
grid hotkeys `Q W E R T Y U I O P A S D F G H`, build placement cancel `Escape`), load/save TOML at
`~/.config/hearthfall/hotkeys.toml` (created with defaults when missing; a bad file falls back to defaults
with an error string, never a panic), `pub fn chord_for(&self, action: &str) -> Option<KeyChord>`,
`pub fn set(&mut self, action: &str, chord: KeyChord) -> Result<(), String>` (rejects duplicates with a
message naming the conflicting action). `screens/options.rs`: a hotkey page listing actions in a scrollable
column with their current key; clicking an action enters "press a key" capture mode and rebinds (Escape
cancels); a Reset to defaults button. Tests: default table covers every action id used by the app; save +
load round trip in a temp dir; duplicate rejection.
Parent: the app reads all bindings through `Hotkeys` (replace hard-coded KeyCodes; the existing `.`, `,`,
`H`, `Space`, `Enter`, `F3` work through the table).

## 19.4 Quality of life — `client-qol`
- `ui/queue_panel.rs`: a global production queue overlay (toggle `Tab`): every own building with a queue
  or research in progress listed with its items and remaining ticks (from `BuildingState`).
- Multi-building training: `Command::Train` on a building with the same def as other selected buildings —
  the client spreads a shift-click train across selected buildings of the same type (round-robin by queue
  length); the sim keeps its per-building validation.
- Range outlines: when exactly one own ranged unit (range > 0) is selected, draw a circle (polyline of 48
  segments) at radius `unit_stat(RangeTiles) * 1000 * zoom` around it; towers when selected too.
- `--demo qol` screenshot with a selection showing the range circle, the queue panel and the command grid.
## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -20
cargo test -p hf_client 2>&1 | tail -15
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo qol --frames 60 --fixed-dt 50 --screenshot docs/screenshots/phase20.png
```
