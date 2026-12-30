# Phase 13 — M12 Fortifications and siege (tasks 12.1–12.4)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.3 (walls, gates,
watchtower, keep, bombard tower), 5.4 (Ram, Boulder Engine, Bolt Thrower, Great Sling, Bombard), 5.5
(garrison, Town Bell).** Every message. No git commit/push.

Scope: 12.1 walls and gates; 12.2 towers and Keep; 12.3 garrison and Town Bell; 12.4 all siege units.

## Subagent split
Round 1 (batch): `walls-gates` → gate/wall passability in `crates/hf_sim/src/{world.rs? no}` — owns
`crates/hf_sim/src/systems/gate.rs` + `tests/gate.rs`; `garrison` → `crates/hf_sim/src/systems/garrison.rs`
+ `tests/garrison.rs`; `siege` → `crates/hf_sim/src/systems/siege.rs` + `tests/siege.rs`.
Round 2 (batch): `towers` → `crates/hf_sim/src/systems/tower.rs` + `tests/tower.rs`; `client-walls` →
`crates/hf_client/src/placement.rs` (drag), `src/app.rs`? no — `crates/hf_client/src/drag_build.rs`.
Parent: `entity.rs` (garrisoned, deploy, locked), `world.rs` (pass_grid per player, step order, hooks),
`apply.rs` (Garrison, Ungarrison, TownBell, Deploy), `hf_net` (multiplayer unaffected), client glue + demo,
docs, final check.

## Closed contract

### 12.1 Walls and gates
- `world.rs`: `pub fn pass_grid_for(&self, player: PlayerId, layer: MoveLayer) -> PassGrid` (replaces the
  per-layer grid): terrain + node blocks + building footprints, EXCEPT that a `gate` building's footprint is
  **passable for its owner and for players allied to the owner** (`World::allied(a, b)` — same team for now;
  diplomacy arrives in phase 15) and blocked for everyone else; walls always block. Gates have 1×4 (timber)
  / 1×4 (stone) footprints (`w = 1, h = 4` in the data) and can be walked through only along the wall line
  (their whole footprint is passable to friends).
- Path planning/queue/flow use `pass_grid_for(owner_of_unit, layer)`.
- Client (`drag_build.rs`): while placing a wall (`special` has `wall`) dragging with the left button lays a
  straight line of segments from the press tile to the release tile (axis with the larger delta; one
  `Command::Build` per tile, all with the same `units` list) — the sim validates each; a gate is placed by a
  single click (4 tiles). Record in DECISIONS: the pinned `Command` enum has no gate-lock command, so gates
  are always open to owner+allies and blocked to others; locking is deferred.

### 12.2 Towers and Keep — `systems/tower.rs`
`pub fn run(world: &mut World, events: &mut Vec<SimEvent>)`: every complete building with `def.attack > 0`
(watchtower 5/range 8, keep 11/range 8, bombard tower 100/range 8, plus any future one) fires every
`reload_ticks` at the nearest hostile entity within `range * 1000` (priority: units before buildings; tie
nearest then EntityId): `BuildingState.attack_cd` counts down; on fire, spawn a projectile (phase 10's
`Projectile` table: watchtower/keep `Arrow`, bombard tower `Boulder`-like `Bullet` with splash 500) aimed
at the target; damage = `def.attack + arrows_from_garrison` where every garrisoned archer (tags contain
`archer`) or settler adds 1 arrow (an extra projectile each, same target, attack 4). Garrisoned units also
shoot only through the building. Techs: `arrow_slits` (+1 range towers) and `tower_bombards` (enables
bombard tower) come from phase 09's data — the tower must check them (`building_hp_max`-style lookup is
not needed; use `unit_stat`-like helper `world.building_stat(owner, def, Stat::Attack|RangeTiles)` that
applies techs).

### 12.3 Garrison and Town Bell — `systems/garrison.rs`
`entity.rs`: `UnitState { ..., pub garrisoned: Option<EntityId>, pub saved_order: Option<Order> }`;
`BuildingState { ..., pub garrison: Vec<EntityId>, pub attack_cd: u32 }`.
`apply.rs`:
- `Garrison { units, target }`: target must be an own complete building with `def.garrison > 0`; each owned
  unit within 2 tiles of the footprint (and with `garrisoned == None`, not a building) enters while
  `garrison.len() < def.garrison`: push to `garrison`, set `garrisoned = Some(building)`, `moving = false`,
  clear route/path/order (`saved_order = Some(previous order)`), and its position is set to the building pos.
- `Ungarrison { building }`: eject all: place each at the building's spawn point (clamped/spread), clear
  `garrisoned`, restore `saved_order` (default Idle), empty the list.
- `TownBell { hall, ring }`: ring true → every own unit with `Order::Gather` or `Idle` (settlers, i.e.
  civilian tag) whose tile is within 12 tiles of the hall's footprint and that is not garrisoned gets a
  Garrison into the hall (ignoring which building it is as long as `garrison` capacity remains; if the hall
  is full, the rest stay); ring false → ungarrison the hall (restoring their previous gather orders).
`systems/garrison.rs::run`: healed units inside (`hp = min(max_hp, hp + 2)`) every tick (2 HP/s = 40
thousandths? no: hp is integer; heal 1 hp per 10 ticks → track `heal_acc` in BuildingState; 2 HP/s = 1 hp
per 10 ticks); garrisoned units do not tidy; they are skipped by movement/target/combat systems.
`systems/death.rs`: before removing a building with `hp <= 0`, eject its garrison to the spawn point with
`SimEvent::Died`-free state (they survive), then the building dies.

### 12.4 Siege — `systems/siege.rs`
- `apply.rs` `Deploy { units, deployed }`: only units whose def `special` contains `deploy` (great_sling);
  sets `UnitState.deployed = deployed`; a deploying unit takes 6 s (120 ticks) — `UnitState.deploy_ticks`
  counts down in `siege.rs` while `deployed` is true and the unit is not moving; it cannot move or fire
  until `deploy_ticks == 0`.
- Ram: `special` contains `carry_infantry` → `BuildingState`-free: the Ram is a unit; `Command::Garrison`
  on a Ram is not allowed; instead the ram just fights (no infantry carrying in this phase: record in
  DECISIONS as deferred to M19 QoL if not implemented).
- Boulder Engine splash and friendly fire, Bolt Thrower pierce line: covered by phase 10's projectile
  table (splash_radius / pierce); `siege.rs` only handles `deploy`, the ram's building bonus comes from
  `def.bonuses` (already in the damage formula), and the "hurts allies" rule (Boulder already friendly-fires).
- Powder Raft self-destruct arrives with naval (phase 14).

## Tests
`gate.rs`: a gate's footprint is passable for the owner and an ally, blocked for another player (A* paths
through for the owner, around for the enemy); walls always block; `pass_grid_for` differs per player.
`tower.rs`: a watchtower fires an arrow at a hostile in range 8 and not at one at range 9; damage 5; keep
11; bombard tower 100 after `tower_bombards`; a garrisoned archer adds a projectile; reload ticks respected.
`garrison.rs`: 3 settlers garrison into a hall, heal 1 hp/10 ticks, are ejected before the hall dies
(survive), TownBell ring/unring returns them to gathering; capacity respected.
`siege.rs`: great sling cannot fire until deployed 120 ticks; deploy + undeploy; boulder splash hurts allies;
bolt pierce hits two units in a line.
`hf_client`: wall drag produces one command per tile (unit test on the drag-to-tiles helper).
Demo `--demo siege`: 48×48 map, player 0: hall, 4 settlers, 2 rams, 1 boulder engine, 1 great sling, 1
watchtower; player 1: barricade wall + gate + 3 levy behind it; AttackMove through the gate; print
`demo siege: p0 <u> p1 <v> buildings <b> deployed <d>`; screenshot `docs/screenshots/phase13.png`.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -30
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo siege --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase13.png
```
