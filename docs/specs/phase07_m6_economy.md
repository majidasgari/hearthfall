# Phase 07 — M6 Economy (tasks 6.1, 6.2, 6.3, 6.4)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC
sections 4.2, 4.4, 5.1, 5.2, 5.3 (Field, Granary, Sawpit, Quarry Post) and 6 (pathfinding interface).**
Applies to every message of this session. No git commit/push. Integers only.

## Scope

- 6.1 Resource nodes and HUD totals. 6.2 Gather and drop-off cycle. 6.3 Fields and reseeding. 6.4
  Hunting, herding.

Buildings first appear here as passive entities (drop-off targets) with `BuildingState { build_ticks_left }`
— placement, construction, training and population are phase 08. Combat is phase 10; the minimal animal
fight needed for hunting lives in `systems/herd.rs` / `systems/gather.rs` now and will be replaced.

## Parallel split with subagents

Round 1 (one batch):
| child | owns (only these files) |
|---|---|
| `nodes-data` | `assets/data/resources.toml`, `crates/hf_data/src/{lib,defs_node,load,validate,hash}.rs`, `crates/hf_data/tests/*.rs` |
| `sim-entities` | `crates/hf_sim/src/{entity,world}.rs` (spawns, pass grid, step wiring), `crates/hf_sim/src/systems/mod.rs` |

Round 2 (one batch, after round 1 is green):
| child | owns (only these files) |
|---|---|
| `systems-gather` | `crates/hf_sim/src/systems/gather.rs`, `crates/hf_sim/tests/gather.rs` |
| `systems-herd` | `crates/hf_sim/src/systems/herd.rs`, `crates/hf_sim/tests/herd.rs` |
| `client-hud` | `crates/hf_client/src/ui/mod.rs`, `crates/hf_client/src/ui/hud.rs` |

Parent (you): `apply.rs` (`Gather` command), `systems/movement.rs` (animal speeds + moving flag for gather),
`world.rs`/`lib.rs` after the children, `hf_client` `--demo economy` glue, `docs/DECISIONS.md`,
`PROGRESS.md`, final `./check.sh`.

## 6.1 Data — `assets/data/resources.toml` + `hf_data`

```toml
[[node]]
id = "berry_bush"
name = "Berry Bush"
yields = "food"        # food | timber | gold | stone
amount = 130           # whole units -> amount_milli = amount * 1000
rate = 320             # thousandths per second; must be a multiple of 20 -> rate_per_tick = rate / 20
blocks = false         # blocks land movement while present
speed = 0              # position units per second for animals (multiple of 20); 0 = does not walk
```

| id | yields | amount | rate | blocks | speed |
|---|---|---|---|---|---|
| `berry_bush` | food | 130 | 320 | false | 0 |
| `goat` | food | 100 | 340 | false | 900 |
| `elk` | food | 140 | 400 | false | 1000 |
| `tusker` | food | 340 | 400 | false | 800 |
| `field` | food | 200 | 360 | false | 0 |
| `shore_fish` | food | 220 | 400 | false | 0 |
| `deep_fish` | food | 220 | 300 | false | 0 |
| `fish_trap` | food | 700 | 300 | true | 0 |
| `tree` | timber | 100 | 380 | true | 0 |
| `gold` | gold | 800 | 360 | true | 0 |
| `stone` | stone | 350 | 340 | true | 0 |

```rust
// defs_node.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDef {
    pub def_id: DefId, pub key: String, pub name: String, pub yields: Resource,
    pub amount_milli: i64, pub rate_per_tick: u32, pub blocks: bool, pub speed: i32,
}
impl NodeDef { pub fn is_animal(&self) -> bool; }   // goat | elk | tusker
```
`GameData` gains `Def::Node(NodeDef)` (defs order: units, buildings, nodes), `node_key(&str) -> Option<DefId>`,
`node(&self, DefId) -> Option<&NodeDef>`, `node_count()`, `nodes()` iterator. `load_default`,
`load_from_dir` and **`load_from_str(units: &str, buildings: &str, resources: &str)`** now take three inputs
(update the existing hf_data tests for the new signature; record it in DECISIONS). Validator rules for
nodes: id unique in the shared namespace, `rate > 0 && rate % 20 == 0`, `amount > 0`, `speed >= 0 &&
speed % 20 == 0`, `yields` a valid resource; an animal (`goat`/`elk`/`tusker`) must have `speed > 0`
and `blocks == false`. Tests: the 11 nodes load, `tree.rate_per_tick == 19`, `berry_bush.amount_milli ==
130_000`, `node_count() == 11`, data_hash changes when a node number changes.

## `hf_sim` state and spawns (child `sim-entities`)

```rust
// entity.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceState {
    pub node: DefId, pub remaining: i64, pub max: i64, pub variant: u8,
    pub owner: Option<PlayerId>,   // claimed by (goats) / the builder's player (fields)
    pub animal: bool,              // true while a live animal (goat/elk/tusker) — false = carcass or plain node
    pub decay_acc: i64,            // thousandths remainder accumulator for carcass decay
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingState { pub build_ticks_left: u32 }
impl BuildingState { pub fn complete() -> Self; pub fn is_complete(&self) -> bool; }

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GatherPhase { ToNode, Working, ToDropoff, BackToNode }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatherState { pub target: EntityId, pub carrying: i64, pub res: Resource, pub phase: GatherPhase }

pub struct Entity { pub id: EntityId, pub def: DefId, pub owner: PlayerId, pub pos: Pos, pub hp: i32,
                    pub unit: Option<UnitState>, pub building: Option<BuildingState>, pub resource: Option<ResourceState> }
pub struct UnitState { /* phase 06 fields */ pub gather: Option<GatherState> }
```
`world.rs`:
```rust
pub fn spawn_resource(&mut self, node: DefId, tile: Tile) -> Option<EntityId>;
// None unless node is a NodeDef and tile in bounds. pos = Pos::tile_center(tile); hp = 1;
// remaining = max = amount_milli; variant = ((tile.x + tile.y) % 4) as u8; owner None; animal = is_animal();
// when animal: unit = Some(UnitState::idle()) so it can walk (speed comes from the node def).
pub fn spawn_building(&mut self, def: DefId, owner: PlayerId, tile: Tile) -> Option<EntityId>;
// None unless def is a BuildingDef whose w×h footprint at (tile.x..tile.x+w, tile.y..tile.y+h) is in bounds.
// pos = Pos::new(tile.x*1000 + w*500, tile.y*1000 + h*500); hp = def.hp; building = Some(BuildingState::complete());
// owner = the player; for the `field` building also resource = Some(ResourceState { node: field node def,
// remaining: 200_000, max: 200_000, owner: Some(owner), animal: false, .. }).
pub fn building_footprint(def: &BuildingDef, tile: Tile) -> (Tile, Tile);  // inclusive top-left, bottom-right
pub fn speed_of(&self, entity: EntityId) -> i32;   // unit -> def.speed; animal node -> node def.speed; else 0
pub fn pass_grid(&self, layer: MoveLayer) -> PassGrid;
// terrain (PassGrid::from_map) then block: every entity with resource where node.blocks (all layers),
// every building footprint (Land and Amphibious only), out-of-bounds stays blocked.
```
`world.rs` step order becomes: apply commands → movement `plan` → movement `run` → `systems::gather::run(self, events)`
→ `systems::herd::run(self, events)` → `tick += 1`. Both systems have signature
`pub fn run(world: &mut World, events: &mut Vec<SimEvent>)`.
`systems/movement.rs`: take the per-tick step from `world.speed_of(entity)` instead of the unit def, so
animals walk; nothing else changes. `apply.rs`: `Command::Gather { units, target, queue }` → for each owned
unit: target must exist and have `resource: Some(r)`; if the target node is the `field` node and another
unit already has `order == Order::Gather { target }` → ignore (one worker per field); else
`order = Order::Gather { target }`, `gather = Some(GatherState { target, carrying: 0, res:
node_def.yields, phase: GatherPhase::ToNode })`, `dest = node pos`, `moving = true`, `route = Route::None`,
`path.clear()`. `Command::Stop` also clears `gather = None` and resets to idle. `UnitState::idle()` gets
`gather: None`. The `queue` flag stays ignored.

## 6.2 Gather and drop-off — `systems/gather.rs` (child `systems-gather`)

Constants: `CARRY_CAP: i64 = 10_000` (10 units), `DROP_REACH: i32 = 1_000` (position units beyond the
building footprint), `NODE_REACH_TILES: i32 = 1` (Chebyshev tile distance unit↔node tile).
Per unit with `order == Order::Gather { target }` in slot order:
- target gone or has no `resource` → `order = Idle`, `gather = None`, `moving = false`.
- **kill resolution for live animals** (`resource.animal == true`): when the unit is within
  `NODE_REACH_TILES` of the animal's tile: goat/elk die at once (carcass: `animal = false`, `hp = 0`, emit
  `SimEvent::Died`); tusker has `hp = 20`: every 40 ticks of contact the unit deals `def.attack`
  (settler 3) and takes 4 damage from the tusker (if the unit dies: emit Died, remove the entity, the
  gather state dies with it). When the tusker's hp reaches 0 → `animal = false`, `hp = 0`, emit Died.
  While the animal is alive the unit keeps walking to it (`dest = animal pos`, `moving = true` if it is
  farther than one tile).
- `GatherPhase::ToNode` and `BackToNode`: if within `NODE_REACH_TILES` of the node tile → `Working`;
  otherwise `dest = node pos`, `moving = true`, and if `route == Route::None` leave it to the next plan
  step (do not force routes here).
- `GatherPhase::Working`: `rate = node_def.rate_per_tick`; `take = min(rate, remaining, CARRY_CAP -
  carrying)`; `remaining -= take; carrying += take`. When the node's `remaining == 0`:
  - field node: if `player.resources[Timber] >= 70_000` → deduct 70_000, `remaining = max` (auto-reseed,
    the unit stays Working); otherwise → `order = Idle`, `gather = None`, `moving = false`.
  - other nodes: remove the node entity (`SimEvent::Died`); find the nearest entity that has a resource
    whose node def has the same `key`, within 8 tiles (Chebyshev, tie by EntityId) → if found retarget
    (`target = that id`, `phase = ToNode`) else Idle.
  When `carrying >= CARRY_CAP`: find the nearest own building whose `dropoff` contains `res` (distance
  from the unit pos to the footprint rectangle; tie by EntityId); if none → Idle; else `phase = ToDropoff`,
  `dest = building pos`, `moving = true`, `route = Route::None`, `path.clear()`.
- `GatherPhase::ToDropoff`: if the unit is within `DROP_REACH` of the footprint → deposit:
  `player.resources[res.index()] += carrying`, `carrying = 0`, `phase = BackToNode`, `dest = node pos`,
  `moving = true`, `route = Route::None`. If the building disappeared → phase = ToNode (re-search next tick).
`crates/hf_sim/tests/gather.rs`: bush at 16 thousandths/tick (320/20) fills 10_000 in 625 ticks; deposit adds
exactly 10_000 to the player's food; the settler goes back to the node; the bush is removed after 130_000
gathered and the settler retargets the nearest bush within 8 tiles or goes Idle; drop-off choice picks a
Granary over a farther Hall for food but never a Sawpit for food; a field accepts only one gatherer; field
auto-reseed deducts 70_000 timber and refills to 200_000, and with less timber the settler goes Idle.

## 6.3 Fields — covered by the same gather rules above

`spawn_building(field, owner, tile)` gives the field its 200_000 food resource; building placement
(`Command::Build`) is phase 08. Test: a field spawned complete yields 200 food to its owner's gatherer and
auto-reseeds (see above).

## 6.4 Hunting and herding — `systems/herd.rs` (child `systems-herd`)

Per animal entity (`resource.animal == true`, slot order):
- **goat** (speed 900): claim = the player of the nearest unit within 3 tiles (tie: lower EntityId);
  none → `owner = None`. While claimed: if the nearest unit of the owner is within 4 tiles and farther than
  1.5 tiles → `dest = that unit's pos`, `moving = true`; if within 1.5 tiles → `moving = false`
  (herd by walking). Any other player's unit coming within 2 tiles flips the claim (stealable).
- **elk** (speed 1000): the nearest unit of any player within 3 tiles → set `dest = pos +
  away_from(unit) * 4000` (away = the normalised sign vector of the delta, integer, axis steps), `moving
  = true`, `route = Route::None`; when no unit is within 3 tiles → `moving = false`. Flee re-evaluated
  every tick (the movement system's separation/stuck rules already protect it).
- **tusker** (speed 800, hp 20): the nearest unit within 2 tiles → `dest = that unit's pos`, `moving =
  true` (chases — this is what makes kiting it to the Hall work); no unit → `moving = false`. Every 40
  ticks of being within 1 tile of a unit it deals 4 damage to that unit (a unit that dies emits
  `SimEvent::Died` and is removed).
- **carcass decay**: for an entity with `resource.animal == false` whose node is `elk`: each tick
  `decay_acc += 250; let d = decay_acc / 20; decay_acc %= 20; remaining = max(0, remaining - d)`; at
  `remaining == 0` remove the entity (no event).
`crates/hf_sim/tests/herd.rs`: an approaching unit makes an elk move away (position delta opposite to the
unit); a goat followed by its claimer walks toward it; a second player's unit within 2 tiles steals the
claim; a tusker next to a settler damages it every 40 ticks (hp 30 → 26 after 40 ticks); an elk carcass
loses 250 thousandths per second (after 200 ticks: 2500 thousandths gone) and is removed when empty.

## HUD — `hf_client/src/ui/hud.rs` (child `client-hud`)

```rust
pub fn gatherer_counts(world: &World, player: PlayerId) -> [u16; 4];   // own units whose gather is Some and order is Gather, by res.index()
pub fn draw_hud(world: &World, player: PlayerId, sel: &Selection);
```
`draw_hud` paints a 36 px tall top bar (colour (0.08, 0.09, 0.12, 0.92)) across the screen with, left to
right: `Food <n>` `<k>`, `Timber <n>` `<k>`, `Gold <n>` `<k>`, `Stone <n>` `<k>` where `<n>` is
`resources[i] / 1000` and `<k>` the gatherer count for that resource, plus `Idle <n>` (own units with
`order == Idle` that are not animals); text 20 px, white, y = 24. Unit tests for `gatherer_counts`
(spawn settlers with Gather orders and check the counts per resource).

## Parent glue: `--demo economy`

Build a 48×48 grass map with dirt patches; `World::new(11)`; for PlayerId(0): a `hall` at (10,10), a
`granary` at (16,12), a `sawpit` at (10,18); resources near the hall: 3 `berry_bush`, 2 `tree`, 1 `gold`,
1 `stone`, 2 `field` buildings at (20,10) and (24,10); 12 settlers at spawn tiles around the hall.
Script: 4 settlers → Gather bush[0], 3 → Gather field[0], 2 → Gather tree[0], 2 → Gather gold[0], 1 →
Gather stone[0]; run `--frames` frames with `--fixed-dt 50` (50 ms per tick). HUD shows the totals.
Print at the end: `demo economy: food <f> timber <t> gold <g> stone <s> gatherers <a>/<b>/<c>/<d>`.
Acceptance screenshot: 900 frames (~45 s sim) → `docs/screenshots/phase07.png`.

## Acceptance (run, paste output)

```
./check.sh; echo "check rc=$?"
cargo test -p hf_data 2>&1 | tail -8
cargo test -p hf_sim 2>&1 | tail -20
cargo test -p hf_client 2>&1 | tail -8
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo economy --frames 900 --fixed-dt 50 --screenshot docs/screenshots/phase07.png
ls -l docs/screenshots/phase07.png
```

## Report

Format from `docs/RULES.md`; list child → files.
