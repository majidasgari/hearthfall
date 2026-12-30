# Phase 08 — M7 Building (tasks 7.1, 7.2, 7.3, 7.4)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.1, 5.3, 5.4
(From column, train times), 9 (HUD/command grid).** Every message of this session. No git commit/push.

Scope: 7.1 placement ghost and validity; 7.2 construction and repair; 7.3 training queues, rally points;
7.4 population limit. Eras/techs (M8) are not here: every player has `era = 1` and only Era-I buildings
are placeable; techs are not implemented (research is phase 09). `Build`, `Repair`, `Train`, `CancelQueue`,
`SetRally` commands already exist in the pinned `Command` enum.

## Subagent split

Round 1 (batch): `construct` → `crates/hf_sim/src/systems/construct.rs` + `crates/hf_sim/tests/construct.rs`;
`production` → `crates/hf_sim/src/systems/production.rs` + `crates/hf_sim/tests/production.rs`.
Round 2 (batch): `client-panel` → `crates/hf_client/src/ui/command_panel.rs`, `crates/hf_client/src/placement.rs`.
Parent: `entity.rs` (BuildingState, Order::Build), `player.rs` (era, pop_limit), `world.rs` (can_place,
spawn_point, step wiring), `apply.rs` (Build/Repair/Train/CancelQueue/SetRally), `event.rs`
(`Trained { player, def }`), client `app.rs`/`main.rs` glue, docs, final check.

## Closed contract

`player.rs`: `Player { ..., pub era: u8 /*1*/, pub pop_limit: u16 /*200*/, pub pop_used: u16? no — computed */ }`.

`entity.rs`:
```rust
pub struct QueueItem { pub def: DefId, pub ticks_left: u32 }
pub struct BuildingState {
    pub build_ticks_left: u32,  // 0 = complete
    pub build_acc: u16,         // builder-speed remainder accumulator
    pub queue: Vec<QueueItem>,  // front = currently training
    pub rally: Option<Target>,
}
pub enum Order { Idle, Move { to: Pos }, Gather { target: EntityId }, Build { site: EntityId }, Repair { site: EntityId } }
```
`event.rs`: add `Trained { player: PlayerId, def: DefId }`.

`world.rs`:
```rust
pub fn can_place(&self, def: DefId, tile: Tile) -> bool;   // BuildingDef; footprint in bounds; every footprint tile
    // passable in the Land PassGrid (terrain and not blocked by any building/node); no overlap with any existing building.
pub fn building_at(&self, tile: Tile) -> Option<EntityId>;  // building whose footprint covers tile
pub fn spawn_point_for(&self, id: EntityId) -> Option<Pos>; // centre of the tile directly below the footprint
    // centre: tile (x + w/2, y + h) clamped into the map; used for trained units and rally
pub fn pop_used(&self, player: PlayerId) -> u16;            // own entities with unit: Some and no resource (animals excluded)
pub fn pop_cap(&self, player: PlayerId) -> u16;             // min(pop_limit, sum of pop of own COMPLETE buildings)
```
`apply.rs`:
- `Build { units, def, tile, .. }`: def must be a BuildingDef with `era <= player.era`; `needs` all present
  (an own complete building with that def); `can_place`; `player.resources >= cost`; at least one unit in
  `units` is an owned unit with special `build`. On success: deduct cost, spawn the building incomplete
  (`build_ticks_left = def.build_ticks`, hp = max(1, def.hp / 10)), every valid builder unit gets
  `order = Order::Build { site }`, `dest = building pos`, `moving = true`, `route = None`, `path.clear()`.
- `Repair { units, target }`: target must be an own building with hp < def.hp; every owned unit with special
  `repair` gets `order = Order::Repair { site: target }`, dest = building pos, moving = true.
- `Train { building, def, count }`: building must exist, be complete, own, `def.from == Some(building def)`,
  `def.era <= player.era`; for each of `count` (cap the resulting queue length at 5 per building): require
  `pop_used + queued_units < pop_cap` and resources >= cost → deduct and push `QueueItem { def, ticks_left:
  def.train_ticks }` to the FRONT item only if the queue was empty (a new item starts with full time and
  counts down only while it is at the front; store ticks_left = train_ticks for each and count down only
  index 0).
- `CancelQueue { building, slot }`: slot indexes the queue; refund the item's cost fully and remove it.
- `SetRally { building, target }`: store on an own building.
`apply` returns true when something changed; invalid → false, nothing changes, no panic.

`systems/construct.rs` (`pub fn run(world: &mut World, events: &mut Vec<SimEvent>)`):
- For each incomplete building in slot order: builders = own units with `Order::Build { site }` whose tile is
  within Chebyshev 1 of any footprint tile. `n = builders.len()`; if `n == 0` continue (no progress); else
  `acc += 100 + 35 * (n - 1); let d = acc / 100; acc %= 100; build_ticks_left = build_ticks_left.saturating_sub(d)`.
  When it reaches 0: complete → hp = def.hp, emit `SimEvent::Built { id }`; if the def has a non-empty
  `dropoff`, each builder (still within reach) starts gathering automatically: gather order on the nearest
  resource node whose `yields` is one of the building's dropoff resources, within 12 tiles (tie EntityId),
  else Idle.
- For each unit with `Order::Repair { site }`: if the building is gone or hp == def.hp → Idle. If within
  reach (same Chebyshev rule): heal `min(2, def.hp - hp)` per tick; each healed hp costs
  `cost_milli / def.hp` of each resource component (thousandths; precompute per hp with integer division);
  a player who cannot pay → the repair stops (Idle). Reach is the same Chebyshev 1 of any footprint tile.
`systems/production.rs`: for each building in slot order with a non-empty queue: decrement the front
item's `ticks_left` by 1 (only when `build_ticks_left == 0`); at 0: spawn the unit at `spawn_point_for`,
emit `SimEvent::Trained { player, def }`, pop the item, start the next item (its ticks_left already holds
its full time). A unit that cannot be spawned (no spawn point) stays queued. If the owner has a rally
(`SetRally`): `Target::Pos(p)` → Move order to p; `Target::Entity(e)` → if e has a resource → Gather on e,
else Move to e's pos. The new unit is owned by the building's owner.
`World::step` order: apply → movement plan → movement run → gather → herd → **construct → production** → tick++.

## Client (child `client-panel` + parent glue)

`placement.rs`:
```rust
pub struct Placement { pub def: Option<DefId>, pub tile: Tile, pub valid: bool }
impl Placement { pub fn start(def: DefId); pub fn update(&mut self, world: &World, tile: Tile); }
pub fn draw_ghost(world: &World, data: &GameData, def: DefId, tile: Tile, valid: bool, cam: &Camera, vp: (f32, f32));
```
Ghost: every footprint tile drawn as a diamond outline + 25% fill — green (0.2, 0.9, 0.3, 0.45) when valid,
red (0.95, 0.2, 0.2, 0.45) when not; 2 px lines.

`ui/command_panel.rs`: bottom-left 3×5 grid of 56×56 px buttons (starting 12 px from the left and bottom,
8 px gaps), drawn only when the selection is non-empty. For a selection of own settlers (or nothing but
build-capable units): the 11 Era-I buildings in `buildings.toml` order (`palisade`, `timber_gate` included)
labelled with the first letter of their name + a hotkey letter `Q W E R T Y U I O P A`; clicking or the
hotkey calls back with the chosen `DefId` (returned as `Option<DefId>` from `draw_and_input(...) -> Option<DefId>`).
A tooltip box shows the building name and its cost when hovered (name + `cost` numbers from the def).
Parent glue in `app.rs`: while `Placement.def` is Some: ghost at the tile under the cursor, left click →
`session.submit(vec![Command::Build { units: sel.units.clone(), def, tile, queue: false }])` and exit
placement mode; right click / Escape cancels. New demo `--demo build`: 48×48 map, hall + 6 settlers near
(12,12); script: at turn 0 submit Build of a `barracks` at tile (16,14) with 3 settlers; at turn 60 submit
Train `settler` ×2 at the hall; at turn 200 submit Build of `cottage` at (12,18) with 2 settlers; run with
`--fixed-dt 50`. Print at the end:
`demo build: buildings <n> complete <m> units <u> pop <p>/<c> queue <q>` (n = total buildings in the world,
m = complete ones, u = units, p = pop_used, c = pop_cap, q = the hall's queue length).

## Acceptance

```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -25
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo build --frames 900 --fixed-dt 50 --screenshot docs/screenshots/phase08.png
```
Tests to write: `construct.rs` unit/integration: 1 builder completes a barracks in 1000 ticks (50 s × 20);
3 builders are faster by the 1 + 0.35×(n−1) rule (check the exact tick count); repair restores hp and deducts
cost; `production.rs`: queue of 2 settlers trains them back to back (22 s × 20 each), pop cap blocks a
train when `pop_used == pop_cap`, cancel refunds, rally `Target::Pos` gives the new unit a Move order and a
rally onto a resource node gives a Gather order; `can_place` rejects overlaps/water/out-of-bounds.
Report with the `demo build:` line.
