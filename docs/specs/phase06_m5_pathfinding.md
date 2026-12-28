# Phase 06 — M5 Pathfinding (tasks 5.1, 5.2, 5.3, 5.4)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC
sections 4.4 (step order), 5.10 (terrain), 6 (movement and pathfinding) and 11 (tests).** Applies to every
message of this session. No git commit/push. Integer only, everything is serialized state or rebuilt
deterministically.

## Scope

- 5.1 A* with obstacle tests. 5.2 Path queue and budget. 5.3 Separation and stuck detection. 5.4 Flow
  fields. **Done when** 100 units cross a choke point without freezing.

## Parallel split with subagents

Round 1 — one child while you do the integration:

| child | owns (only these files) |
|---|---|
| `pathing` | `crates/hf_sim/src/path/{mod,astar,queue,flowfield}.rs` |

Round 2 — after `pathing` is merged and `./check.sh` is green:

| child | owns (only these files) |
|---|---|
| `sim-stress` | `crates/hf_sim/tests/pathing.rs` |

Parent (you): `crates/hf_sim/src/lib.rs` (add `pub mod path;`), `entity.rs` (UnitState route fields),
`systems/movement.rs` (rewrite: plan, follow, separate, stuck), `world.rs` (`path_queue`, `flows`,
step order), `hf_client` `--demo pathing` glue, `docs/DECISIONS.md`, `PROGRESS.md`, final `./check.sh`.
Update the phase-05 `hf_net/tests/local_session.rs` test only where phase-05's moving straight line is
replaced by path following (its delay/arrival/determinism assertions stay).

## Closed contract

### Passability grid and layers — `path/mod.rs`

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MoveLayer { Land = 0, Water = 1, Amphibious = 2 }

/// Land: Grass, Dirt, Sand, Snow, Road. Water: Shallows, DeepWater. Amphibious: everything except Cliff.
pub fn terrain_passable(t: Terrain, layer: MoveLayer) -> bool;
pub fn layer_for(def: &hf_data::UnitDef) -> MoveLayer;   // tag "ship" -> Water; special "amphibious" -> Amphibious; else Land

/// A passability grid for one layer: 1 = passable, 0 = blocked (out of bounds is always blocked).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassGrid { pub w: u16, pub h: u16, pub cell: Vec<u8> }
impl PassGrid {
    pub fn from_map(map: &Map, layer: MoveLayer) -> Self;   // terrain only (M7 adds entity blocking on top)
    pub fn get(&self, t: Tile) -> bool;
    pub fn set(&mut self, t: Tile, passable: bool);
    pub fn index(&self, t: Tile) -> Option<usize>;          // y*w + x when in bounds
}
```
Every path function below takes `&PassGrid` (not `&Map`), so M7 can hand in grids with building/tree
blocking without touching the path API. Functions: `AstarSearch::new(grid: &PassGrid, start: Tile, goal:
Tile)`, `astar(grid: &PassGrid, start: Tile, goal: Tile, budget: u32)`, `PathQueue::process(grid:
&PassGrid, budget_nodes: u32, out: &mut Vec<(EntityId, Vec<Tile>, bool)>)`, `compute(grid: &PassGrid,
goal: Tile)`. The parent builds the grid per tick with `PassGrid::from_map(&self.map, layer)` for the
layers it needs (one per distinct layer among pending requests).

### A* — `path/astar.rs`

Neighbours in fixed order: E, SE, S, SW, W, NW, N, NE. Costs `COST_STRAIGHT = 10`, `COST_DIAGONAL = 14`.
Diagonal steps allowed only when **both** orthogonal neighbours are passable (no corner cutting).
Heuristic `octile(a, b) = 10 * (max(dx,dy) - min(dx,dy)) + 14 * min(dx,dy)`.

```rust
pub const COST_STRAIGHT: u32 = 10;
pub const COST_DIAGONAL: u32 = 14;
pub fn octile(a: Tile, b: Tile) -> u32;

pub struct AstarSearch { /* BinaryHeap open, g: Vec<u32>, parent: Vec<u32>, closed bitvec, best node */ }
impl AstarSearch {
    pub fn new(map: &Map, layer: MoveLayer, start: Tile, goal: Tile) -> Option<AstarSearch>;  // None if start not passable
    pub fn step(&mut self, budget_nodes: u32) -> AstarStatus;  // expands at most budget_nodes nodes
    pub fn take_path(self) -> Vec<Tile>;   // start-exclusive, ends at the goal (Found) or at the closest reachable tile (Failed); empty when Found on start==goal
}
pub enum AstarStatus { Found, Partial, Failed }   // Partial = budget used up, call step again
pub struct AstarResult { pub path: Vec<Tile>, pub complete: bool }  // complete = goal reached
pub fn astar(map: &Map, layer: MoveLayer, start: Tile, goal: Tile, budget: u32) -> AstarResult;  // budget 0 = run to the end
```
Tie-breaking in the heap so the order is total and deterministic: lowest `f`, then **highest** `g`, then
lowest tile index. Goal not passable, or unreachable: the search still runs; when open is exhausted the
result is the path to the expanded node with the lowest octile distance to the goal (`complete: false`)
— the closest reachable tile. `start == goal` → `AstarResult { path: vec![], complete: true }`.

### Path queue — `path/queue.rs`

```rust
pub const NODE_BUDGET_PER_TICK: u32 = 4000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathRequest { pub entity: EntityId, pub start: Tile, pub goal: Tile, pub layer: MoveLayer }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PathQueue { /* pending: Vec<PathRequest>, active: Option<(PathRequest, AstarSearch)> */ }
impl PathQueue {
    pub fn push(&mut self, req: PathRequest);        // a newer request for the same entity replaces the pending one (keeps FIFO order of the others)
    pub fn is_empty(&self) -> bool;
    pub fn len(&self) -> usize;                      // pending + active
    pub fn clear(&mut self);
    /// Consumes `budget_nodes` from the queue (continuing the active search first, then FIFO).
    /// Results: (entity, path, complete). Paths are tile sequences, start-exclusive.
    pub fn process(&mut self, map: &Map, budget_nodes: u32, out: &mut Vec<(EntityId, Vec<Tile>, bool)>);
}
```

### Flow fields — `path/flowfield.rs`

```rust
pub const FLOW_MIN_GROUP: usize = 8;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowField { pub goal: Tile, pub layer: MoveLayer, pub dir: Vec<u8> }  // w*h bytes; 0..=7 = DIRS index, 255 = no direction
pub fn compute(map: &Map, layer: MoveLayer, goal: Tile) -> FlowField;
impl FlowField {
    pub fn dir_at(&self, t: Tile) -> Option<u8>;   // DIRS index (E, SE, S, SW, W, NW, N, NE) reducing cost; None on non-passable/unreachable
    pub fn size_bytes(&self) -> usize;
}
```
`compute`: a bucket/Dijkstra sweep outward from `goal` with 10/14 costs (same no-corner-cutting rule) and
then `dir[t]` = the neighbour with the lowest cost (tie: lowest DIRS index). Deterministic, integer.

### `UnitState` routing fields — `entity.rs`

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route { None, Pending(Tile), Path, Flow(Tile) }

pub struct UnitState {
    pub stance: Stance, pub facing: u8, pub order: Order,
    pub dest: Pos,             // where the unit is currently walking to (movement is driven by dest, not by the order)
    pub moving: bool,          // true while it wants to reach `dest`
    pub route: Route,          // idle -> None
    pub path: Vec<Pos>,        // remaining waypoints (tile centres)
    pub wait_ticks: u16,       // stuck detector
    pub repaths: u8,           // repath attempts for the current trip
}
```
`UnitState::idle()`: Route::None, `dest = pos`, moving false, empty path, wait 0, repaths 0.
A `Move` order sets `order = Order::Move { to }`, `dest = to`, `moving = true`, resets path/wait/repaths,
`route = Route::None`. `Stop` resets the unit to idle. Any later phase that needs a unit to walk somewhere
(e.g. gather trips) simply sets `dest`/`moving`/`route` — the movement machinery below never looks at the
order kind except to clear it on arrival.

### World routing state and step order — `world.rs`

```rust
pub struct World { /* ... as before ... */
    pub path_queue: PathQueue,
    pub flows: Vec<(Tile, u8, FlowField)>,     // cache, (goal, layer as u8, field); newest last; at most 8, oldest dropped
    #[serde(skip)] pub sep_grid: Vec<Vec<EntityId>>,   // rebuilt every tick, never part of the checksum
}
```
`step`: 1) apply commands; 2) **plan** — for every unit with `moving == true` and `route == Route::None`
   group by `(goal tile = dest.tile(), layer)`; a group with `>= FLOW_MIN_GROUP` units gets
   `route = Route::Flow(goal)` and its flow field ensured in `flows` (computed if missing); the rest get
   `route = Route::Pending(goal)` and a `PathRequest` pushed with `start = pos.tile()`.
   Then `path_queue.process(map, NODE_BUDGET_PER_TICK, &mut results)` and for each result whose entity
   still exists with `route == Route::Pending(goal)`: `path` = waypoints (`Pos::tile_center` of every tile
   after the unit's current tile), `route = Route::Path` (an empty path → straight to `to`);
3) **move** — each unit with `moving == true`:
   - `Route::Path`: walk `path[0]`; reaching it pops it (then `route = Route::None` when empty, which means
     "walk straight to `dest`" for the last leg);
   - `Route::Flow(goal)`: if `pos.tile() == goal` walk straight to `dest`, else look up `dir_at(pos.tile())`;
     target = centre of the neighbouring tile in that direction; no direction → `route = Route::None`
     (straight to `dest`);
   - `Route::None`/`Pending`: walk straight toward `dest`;
   - movement per tick is at most `def.speed / 20` position units (integer math as in phase 05, facing
     updated by `facing_from_delta`); arriving at `dest` (distance `<= step`) sets `pos = dest`,
     `moving = false`, `route = Route::None`, and when the order is `Order::Move` also `order = Order::Idle`;
   - **separation** after all units moved: rebuild `sep_grid` (one cell per tile, `w*h` cells, entities in
     slot order), then for each moving unit in slot order check the 3×3 neighbouring cells; for each other
     unit with a larger `EntityId` (pairs once, deterministic) whose distance is `< 350` position units and
     where at least one of the two is moving: push both apart (integer, along the delta, `by = min(8, (350 -
     dist) / 4)` units; zero delta → use +x for the lower id, -x for the higher), then clamp both into the
     map (`0 .. w*1000 - 1`, same for y);
   - **stuck detector**: a unit with `moving == true` whose position moved `< 5` units this tick (and is
     not at `dest`) increments `wait_ticks`, else resets to 0. At `wait_ticks == 60`: clear path, `route =
     Route::Pending(goal)` with a fresh request (the next plan picks the `Pending` up and pushes it),
     `repaths += 1`, and when `repaths >= 4` set `moving = false`, `order = Order::Idle` (give up — a unit
     must never freeze in a repath loop). No RNG use here, so stuck behaviour stays deterministic per seed.
4) `tick += 1`.

### Tests

`crates/hf_sim/src/path/astar.rs` (unit tests): straight line = 10 per tile; diagonal = 14 per tile;
octile values (`octile((0,0),(3,4)) == 10*1+14*3 == 52`); obstacle wall with a gap routes through the gap;
diagonal corner-cutting is refused (two cliffs touching diagonally); unreachable island gives
`complete == false` and the path ends on the closest passable tile; water vs land layers; budgeted
`step(10)` loops equal a single full run; same input twice → same path.

`path/flowfield.rs`: on an open map every passable reachable tile has a direction; following directions
from any tile reaches the goal in <= cost/10 steps; a wall with a gap funnels through the gap; a ship field
never points onto land.

`crates/hf_sim/tests/pathing.rs` (child `sim-stress`):
- **Choke point (the 5.4 "Done when")**: a 60×40 grass map with a Cliff wall at column 30 from row 0 to
  row 17 and from row 23 to row 39 (gap rows 18..22). 100 settlers (def `settler`) on tiles x 6..16,
  y 8..32 (deterministic grid) owned by PlayerId(0); one `Command::Move` of all 100 to
  `Pos::new(50_500, 20_500)`. Simulate up to 3000 ticks: every unit ends with `pos.x > 31_000` (crossed
  the wall through the gap), at least 90 of them within 1500 units of the target, no unit with an active
  Move order that has not moved for 200 consecutive ticks, and a second identical run has the same
  checksum. Print nothing on success; keep the run under ~10 s in debug.
- **Separation**: 12 settlers spawned on the same tile with `Stop` orders end up at least 300 units apart
  pairwise (measured after 60 ticks), and two units walking into each other never end on the same Pos.
- Determinism: run the choke scenario twice and compare checksums every 100 ticks.

## Parent glue: `--demo pathing` in `hf_client`

New demo: build the 60×40 choke map (same layout as the test), spawn the 100 settlers, `Game::from_world`
+ `LocalSession::new(game, PlayerId(0))`, select all 100 and submit one `Move` to `Pos::new(50_500,
20_500)` at turn 0; draw terrain + units + minimap + the HUD line (`tick`, `turn`, `selected`, plus
`units across: <n>` counting units with x > 31_000). Print at the end
`demo pathing: units 100 across <n> ticks <tick>`.

## Acceptance (run, paste output)

```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -25
cargo test -p hf_net 2>&1 | tail -8
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo pathing --frames 700 --fixed-dt 50 --screenshot docs/screenshots/phase06.png
ls -l docs/screenshots/phase06.png
```

## Report

Format from `docs/RULES.md`; list child → files.
