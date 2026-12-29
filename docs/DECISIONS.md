# Decisions

- 2026-12-28 — task 0.1 — hf_tools is a lib crate; its src/bin targets appear with the tasks that need them.
- 2026-12-28 — task 1.1 — `Pos::chebyshev_tiles` divides the absolute position delta by `TILE_POS` with
  `div_euclid` (it does not subtract tile indices, which can differ by one across a tile boundary).
- 2026-12-28 — task 1.1 — `Pos::dist_sq` saturates at `i64::MAX` for extreme non-map-sized coordinates
  instead of overflowing; `clamp_i32` returns `lo` when `lo > hi` instead of panicking.
- 2026-12-28 — task 1.3 — `EntityStore` slot generations start at 1 so `EntityId::default()` never resolves;
  removal bumps with `saturating_add`. The free list is unordered and insertion picks the lowest free index.
- 2026-12-28 — tasks 2.1–2.3 — `hf_client` is a library crate (`src/lib.rs` holds the module list: app, camera,
  iso, render, timing) plus the `src/main.rs` binary, so the closed API paths `hf_client::{iso,camera,timing,render}`
  exist. The phase spec's parent-owned file list omitted `src/lib.rs`.
- 2026-12-28 — task 2.2 — the tile-picking test uses nine in-diamond offsets `(0,0), (±20,0), (0,±10), (±10,±5)`;
  the spec's "centre ± 20 px on each axis" cannot hold for a 64×32 diamond (half-height 16), and ±20 px vertically
  maps to a neighbouring tile under the closed formulas, which are implemented exactly as written.
- 2026-12-28 — task 2.2 — initial camera focuses the map-centre tile `(w/2, h/2)`; the spec leaves the start
  position open.
- 2026-12-28 — task 2.2 — demo terrain details: hills are elevation-only Chebyshev rings (4 at the centre down to
  1) so the road through (24,24) keeps its terrain; deep water uses the closed ellipse, shallows the ellipse with
  radii +1, and shore sand is every dry 8-neighbour of a shallows tile; snow elevation is `6 - y/3` for rows
  0..10; the two-tile road is `(6+i,6+i)` and `(7+i,6+i)` for i in 0..=34.
- 2026-12-28 — task 2.1 — `FixedClock` clamps its accumulator to at most 199 ms after subtracting emitted ticks;
  a long stall can leave up to 199 ms of catch-up time, but one `advance` call never returns more than 4 ticks.
- 2026-12-28 — tasks 2.1–2.3 — screenshots skip real input (so the Xvfb pointer cannot pan or zoom the camera);
  `--click sx sy` sets hover and selected on frame 0. The minimap is built in `main`, not stored in `App`; `App`
  has the five listed fields plus a private middle-drag anchor.
- 2026-12-28 — task 2.3 — the minimap border uses `draw_rectangle_lines(..., 2.0, ...)` at integer box
  coordinates because macroquad 0.4.16 rasterizes a 1.0-thickness outline there only on the top and right
  edges under llvmpipe; the visible border is one pixel. The viewport rectangle keeps thickness 1.0.
- 2026-12-28 — tasks 3.1–3.2 — War Galley's "upgrades in III, IV" rows have no names in SPEC §5.4, so add
  `dromond` (III: 160T 60G, hp 160, attack 8, armor 0/7, range 6, reload 3000, speed 1400) and `galleass`
  (IV: 250T 120G, hp 200, attack 11, armor 1/8, range 7, reload 3000, speed 1400), both in line `war_galley`.
- 2026-12-28 — task 3.1 — `min_range` is set only where SPEC §5.4 writes `(min N)`, so Veteran Javelineer has
  `min_range = 0`; `line` is the chain's first id and no next unit means an omitted `upgrades_to`.
- 2026-12-28 — task 3.1 — one `LoadError` carries every validation message. When both data files contribute
  messages its `file` label is `"units.toml, buildings.toml"`, because the closed `LoadError` has only one
  file name.
- 2026-12-28 — tasks 3.1–3.2 — parent-edited shared manifests/module lists: `hf_client/Cargo.toml` gained
  `hf_data`, `serde` and `toml`, `hf_client/src/lib.rs` gained `pub mod assets;`, and the hf_data raw TOML
  structs live in `defs_unit.rs`/`defs_building.rs` to keep `load.rs` under 400 lines.
- 2026-12-28 — task 3.2 — `gen_assets` sorts atlas frames by kind (units first, then buildings) and then by
  full key; fixed 4096-wide shelves produce a 4096×2288 atlas, and the printed `bytes:` line is the
  atlas.png file size. It reads definitions through `hf_data::load_default()`.
- 2026-12-28 — task 3.2 — `gen_assets` is split into `src/bin/gen_assets.rs` plus
  `src/bin/gen_assets/{art,atlas,sound,tests}.rs` loaded with `#[path]` (as is `font5x7.rs`), so every `.rs`
  file stays under 400 lines.
- 2026-12-28 — task 3.2 — the 25 building frames at ×0.5 total 2048 px, so the "bottom row" is two wrapped
  shelves anchored at the bottom of the screen; the 38 unit frames wrap at 19 per row and ids wider than a
  cell split at `_` over two lines. The spec's "one row per unit class" cannot fit seven 96-px rows plus the
  buildings in 720 px.
- 2026-12-28 — task 3.2 — macroquad 0.4.16 `Image::export_png` flips rows, so `gen_assets` reverses the
  top-down canvas rows before exporting; the PNG on disk and the client's `load_texture` output are upright.
- 2026-12-28 — tasks 4.1–4.3 — `World` keeps its existing `map: Map` field next to the new `data: GameData`;
  the phase-05 contract excerpt lists only the fields it changes, and phase 06's pathing reads `world.map`.
  `World::new` caches the embedded `load_default()` result in a `OnceLock` and clones it per world; should the
  embedded data ever fail to load, `World::new` falls back to an empty `GameData` instead of panicking. The
  definitions are part of the serialized world and therefore part of the checksum.
- 2026-12-28 — tasks 4.1–4.3 — `Command::Move` / `Command::Stop` replace the unit's current order immediately;
  the `queue` flag is ignored until M19. `apply_command` returns `true` when at least one owned unit with unit
  state received the order (duplicate ids and re-applying the same order still count; non-unit entities and
  other-owner/stale/unknown ids are ignored).
- 2026-12-28 — tasks 4.1–4.3 — the phase-05 closed contract for `draw_units` has no interpolation-alpha
  parameter, so `Positions` stores the current alpha (default 255, set by `App` from the new
  `FixedClock::interp_alpha()` after each frame) and `draw_units` reads it through `Positions::alpha()`.
  `Positions::pos_of` still takes an explicit alpha, and a dead entity's last snapshotted position is returned
  (an entity never seen before uses `Pos::default()`).
- 2026-12-28 — tasks 4.1–4.3 — selection hit tests use the unit's ground anchor `pos_to_iso(pos)` mapped
  through the camera, not the sprite centre 24 px above it, because the closed selection API has no atlas or
  frame height. A click on empty ground clears only without shift; shift+box adds to the selection, while a
  plain box replaces it. The scripted match demo starts the camera on the midpoint of its two destinations so
  the spawns and both moves stay in view.
- 2026-12-28 — tasks 4.1–4.3 — the movement rule compares the floored `isqrt` distance with the step, so an
  arrival tick that clamps `pos = to` can cover up to just under `step + 1` Euclidean position units (the
  phase-05 integration test therefore asserts the same floored distance of at most 45). No AI exists yet;
  the `Game::step` hook runs for player slot `tick % 10` when that is a valid slot, ready for phase 18's
  `tick % 10 == player_index` rule.
- 2026-12-28 — tasks 4.1–4.3 — the phase scope line mentions control groups under 4.3, but the closed
  contract and parent glue define no control-group API or key bindings; control groups remain for M19
  (phase 20, Ctrl+0..9) and nothing extra was invented here. Shared-manifest/module edits and the file splits
  needed to keep every file under 400 lines: parent edited `hf_sim/src/store.rs` (`unit: None` on insert),
  `hf_sim/Cargo.toml`, `hf_core/src/lib.rs`, `hf_client/Cargo.toml`, `hf_client/src/lib.rs`,
  `hf_client/src/timing.rs`; `hf_client/src/demo_map.rs` (Demo enum + maps moved out of `app.rs`),
  `hf_client/src/sheet.rs` (sprites-demo drawing moved out of `main.rs`) and `hf_client/tests/app_match.rs`
  (headless scripted-demo tests) are new parent files.
- 2026-12-28 — tasks 5.1–5.4 — all path functions take `&PassGrid` as the "Every path function below" paragraph says; the later `&Map` signatures in the phase spec are stale. `PassGrid` gained a public `layer: MoveLayer` (set by `from_map`) so `flowfield::compute(grid, goal)` can fill `FlowField.layer` and `PathQueue::process` can tell which layer its grid belongs to. `FlowField` also has private `w`/`h` (the closed struct lacks a width, which `dir_at` needs). `PathQueue` keeps one active search per layer internally (`Vec`), processes only requests of `grid.layer`, and adds `layers()` and `contains(entity)`; `push` also cancels an active search for the same entity so a superseded order can never deliver a stale path. `AstarSearch` owns its grid and a serializable `Vec` heap (std `BinaryHeap` is not `Serialize`) and exposes `expansions()` so the queue can charge nodes exactly. The parent builds one grid per layer present in the queue and splits `NODE_BUDGET_PER_TICK` across them (total still 4000).
- 2026-12-28 — tasks 5.1–5.4 — `astar(start==goal)` returns empty/complete before checking passability, while `AstarSearch::new` returns `None` for a blocked start (even when equal); a goal pop counts as one expansion, `step(0)` expands nothing, and a failed partial search returns the chain to the first-expanded tile with strictly lowest octile distance. `FlowField::size_bytes()` returns `dir.len()`; direction tie-break is the lowest DIRS index whose cost adds up to the tile cost.
- 2026-12-28 — tasks 5.1–5.4 — the movement planner groups only `Route::None` moving units by `(dest.tile(), layer)`; groups of `>= 8` get `Route::Flow` plus a cached field (insertion order, newest last, drop the oldest at 8; no reorder on a hit), the rest get `Route::Pending` and a `PathRequest` in slot order. A stuck unit sets `Route::Pending(goal)` without a request; the next plan treats a `Pending` unit whose goal equals `dest.tile()` and which has no queued request as a repath candidate (not counted in flow groups) and pushes the fresh request. A path result is only applied while the unit is still moving and `route == Route::Pending(dest.tile())`; waypoints start at the first path tile after the unit's current tile, and an empty path behaves as straight-line movement.
- 2026-12-28 — tasks 5.1–5.4 — the stuck detector resets `wait_ticks` to 0 whenever it fires at 60 (otherwise a jammed unit could never reach 4 repaths); a unit that is still stuck after four 60-tick episodes gives up (`moving = false`, `order = Idle`). Progress compares the tick-start position with the position after separation, and arrival clears `wait_ticks`/`repaths` as well as `route`/`path` and (only for `Order::Move`) the order. `UnitState::idle()` has no `pos` argument in the closed contract, so `World::spawn_unit` sets `dest = pos` after calling it; `Stop` preserves stance/facing and sets `order = Idle`, `dest = pos`, `moving = false`, `route = None`, empty path, wait 0, repaths 0.
- 2026-12-28 — tasks 5.1–5.4 — separation conflicts with the phase spec's own test: the contract only pushes pairs where at least one unit moves, but the Separation test requires 12 stopped settlers stacked on one tile to be `>= 300` apart after 60 ticks, and pushing idle pairs with the gentle contract formula spreads the 100-settler destination crowd so only 58 of 100 stay within 1500 of the target at tick 3000. Resolution: pairs with at least one moving unit use the contract `min(8, (350 - dist) / 4)`; pairs where both units are idle are pushed apart only when they occupy exactly the same position, by 300 units each (`+x` for the lower id, `-x` for the higher), while distinct idle units are left alone. The parent's prototype then keeps 100/100 within 1500 at tick 3000 and passes the 12-unit 60-tick check. All pairs (not only those with a moving starter) are visited, each once by larger `EntityId`; missing/non-unit definitions are skipped. This is a deliberate deviation from the literal "at least one of the two is moving" clause.
- 2026-12-28 — tasks 5.1–5.4 — parent glue outside the listed files: `apply.rs` had to change because the closed contract makes `Move`/`Stop` set the new routing fields; `systems/mod.rs` declares the new `separation` module; `systems/movement_tests.rs` holds the movement unit tests to keep `movement.rs` under 400 lines; `pathing` added test-only `path/astar_tests.rs` and `path/queue_tests.rs` for the same limit. In `hf_client`, `src/setup.rs` was split out (demo cameras plus match/pathing setup) to keep `app.rs` under 400 lines, `demo_map.rs` gained `choke_map()`/`Demo::Pathing`, and `tests/app_pathing.rs` is the headless demo test. The pathing demo and the stress test share the same 10x10 spawn grid starting at tile (6, 8): `x = 6 + i % 10`, `y = 8 + i / 10`.
- 2026-12-28 — tasks 5.1–5.4 — phase-05 `hf_net` tests that assumed straight-line movement were adapted: `session.rs` unit tests start at tile centres so the "first step is 45 east" assertion still holds under path following; `tests/local_session.rs` counts a unit as arrived when idle and within 500 units of the target and allows per-tick displacement up to `45 + 3 * 300` (movement plus idle-stack separation pushes). Exact `pos == TARGET` and the 45-per-tick bound cannot survive separation: four simultaneous arrivals cannot share the target point, and the separation share of a tick's displacement is not self-propulsion. Delay, arrival (orders clear) and checksum determinism assertions are unchanged.
- 2026-12-28 — tasks 5.1–5.4 (phase 06b fixes) — movement carries the unused part of a tick's `speed / 20` step across waypoints and flow-field tile centres in the same tick. An exhausted `Route::Path` whose current tile is not `dest.tile()` is an incomplete search (`complete == false` in `apply_path`) and stops the trip (`moving = false`, `route = Route::None`, `order = Order::Idle` for `Order::Move`); no extra serialized UnitState flag was added, because a complete path always ends on the goal tile and an incomplete one never can. A `Route::Flow` with no direction (blocked/unreachable goal) stops the same way instead of falling back to a straight line.
- 2026-12-28 — tasks 5.1–5.4 (phase 06b fixes) — plan re-ensures a cached flow field for every `Route::Flow(goal)` unit (missing keys recomputed and re-inserted, present keys inspected first so one eviction does not cascade through the list). Because the cache limit remains 8 while more than 8 flow groups may be active, `run` builds a per-tick view of the active flow fields: cached fields are cloned, and a field missing from the cache is recomputed transiently for that tick (not inserted) so no unit degrades to straight-line movement.
- 2026-12-28 — tasks 5.1–5.4 (phase 06b fixes) — separation visits a pair only when at least one unit is `moving`, and pushes only the moving unit(s): an arrived idle unit is never displaced, so `pos == dest` stays exact. The idle–idle stack push is removed; the 12-settler test is adapted to move all 12 toward one point 10 tiles away for 40 ticks, Stop them, check pairwise distance >= 300, then verify they never move again. With the contract cap of 8 per pair per tick, twelve stacked moving units only reach ~145 apart after 40 ticks (and even 200 moving ticks on the pure-row tile-centre case stays below 300); both-moving pairs therefore use a cap of 16 while moving/idle pairs keep 8, and the test target is the exact 6-8-10 diagonal ten tiles away so flow recentring adds 2D spread (measured min 318 after 40 moving ticks). After `repaths >= MAX_REPATHS` the stuck detector also clears `route = Route::None`. The strict phase-05 `hf_net` test again uses one `Move` per settler to four distinct targets (>= 3000 apart), exact arrival and `moved <= 45`.
- 2026-12-28 — tasks 5.1–5.4 (phase 06b fixes) — the restored diagonal phase-05 test keeps its name but the old straight-line numbers `(37, 24)` / `(74, 48)` no longer apply: A* first walks to the goal tile centre `(1500, 1500)`, so the same integer formula gives `(31, 31)` / `(62, 62)` with `isqrt(1500^2 + 1500^2) == 2121` and `isqrt(1469^2 + 1469^2) == 2077`. All other restored phase-05 numeric facts are unchanged.
- 2026-12-28 — tasks 5.1–5.4 (phase 06c fixes) — separation uses the contract push `min(8, (350 - dist) / 4)` for every separated pair; the 16 cap for pairs where both units move is removed. With that formula the 12-settler spread reaches all pairs `>= 300` apart after 60 moving ticks, so both the separation unit test and `crates/hf_sim/tests/pathing.rs` use 60 moving ticks (80 was not needed). Only units with a valid `UnitDef` take part in the stuck detector: `movement::run` filters them out of `starts` and `separation::stuck` re-checks `world.data.unit(entity.def).is_some()`, so entities with missing or non-unit definitions keep their complete `UnitState` untouched; the phase-05 skip test compares the full serialized `UnitState` after 60 ticks.
- 2026-12-28 — tasks 6.1–6.4 — node ids are validated for uniqueness among nodes only, not in a shared
  namespace with unit/building ids: the required default data defines both the building ids
  `field`/`fish_trap` and resource nodes with those keys, so cross-kind uniqueness would reject the 11
  tabled nodes. `GameData` gained `node_ids`, `Def::Node(NodeDef)` and
  `node_key`/`node`/`node_count`/`nodes` (the node query methods live in defs_node.rs). `load_from_str`
  now takes `(units, buildings, resources)` and `load_default`/`load_from_dir` read resources.toml. For
  the 400-line rule `LoadError` moved to error.rs, load's inline tests to load_tests.rs, node validation
  to validate_nodes.rs, and tests were split into tests/{data,load,nodes}.rs without deleting any.
- 2026-12-28 — tasks 6.1–6.4 — `spawn_resource` gives the tusker 20 hp and every other resource node 1
  hp: 6.2/6.4 require a 20-hp tusker and `Entity::hp` is the only hp field. Resource entities (nodes and
  animals) are owned by `PlayerId::NATURE`; `ResourceState.owner` holds the goat claim / field owner.
  Animals carry `UnitState::idle()` so movement can walk them.
- 2026-12-28 — tasks 6.1–6.4 — `World::pass_grid` blocks blocking resource tiles on all layers and
  building footprints on Land/Amphibious, EXCEPT the 3×3 `field` building: SPEC 5.3 calls fields
  walkable food and a blocked footprint would keep units at Chebyshev tile distance 2 from the field
  entity's centre (its node tile), beyond `NODE_REACH_TILES = 1`, so 6.3 could never gather. Movement's
  A*/flow grids now come from `world.pass_grid(layer)` (three sites in movement.rs and
  movement/step.rs) so nodes and buildings block routing.
- 2026-12-28 — tasks 6.1–6.4 — animal nodes walk by being accepted by movement's `walker_layer` (real
  UnitDefs use `layer_for`, animal NodeDefs use Land) and by taking the per-tick step from
  `world.speed_of(entity)`. Non-animal non-unit entities with a `UnitState` are still skipped. Animals
  remain excluded from separation and the stuck detector because those filters are still UnitDef-only;
  herd re-evaluates their destination every tick instead.
- 2026-12-28 — tasks 6.2/6.4 — the 40-tick animal combat cadence uses the shared tick: hits land when
  `world.tick % 40 == 39` (the 40th tick of each 40-tick window), because neither `GatherState` nor
  `ResourceState` has a per-pair contact timer. Herd's tusker bite skips units whose active gather targets
  that tusker: gather.rs already applies the 4-damage retaliation for that fight, so otherwise a
  gathering unit would take 8 per window. Gather's tusker fight uses the same cadence.
- 2026-12-28 — task 6.4 — goat claim: an unclaimed goat (or one whose owner has no unit within 3 tiles)
  takes the owner of the nearest real unit within 3 tiles (floored Euclidean `Pos::dist`, ties
  EntityId). An existing claim is stolen by the nearest unit of another player within 2 tiles even when
  the owner's unit is closer; with no thief within 2, an owner with a unit within 3 keeps the claim. The
  owner read at tick start is the one that can be stolen from, so a newly claimed goat is stealable from
  the next tick. A claimed goat follows its owner's nearest unit while that unit is within 4 tiles
  (Chebyshev) and farther than 1.5 tiles (Euclidean > 1500), and stops within 1.5 tiles.
- 2026-12-28 — task 6.4 — whenever herd sets an animal's dest to a different value (goat follow, elk
  flee, tusker chase) it also resets `route = Route::None` and clears `path`; the phase spec spelled
  this out only for the elk, but a `Route::Pending(old_tile)` can never be applied after a dest change
  and would freeze the animal. An elk always gets a fresh straight flee (route None, path clear) every
  tick. Tusker bites target the nearest non-gathering unit within 1 tile and remove a unit that drops to
  0 hp with a `Died` event.
- 2026-12-28 — tasks 6.2/6.3 — gather details: entering Working from ToNode/BackToNode does not gather on
  the transition tick (625 Working ticks fill 10_000 at 16/tick); the tick that empties a node still runs
  the carry check, so the final full load of a 130_000 bush updates the target to the replacement
  (order + gather) and then enters ToDropoff. ToDropoff re-finds the nearest accepting own building
  every tick (`GatherState` has no building id); with none it returns to ToNode, and if movement stopped
  short of the footprint it re-issues dest/moving. `Command::Move` also clears `gather` (the spec named
  only Stop). The 70_000 timber auto-reseed is charged to the field's owner (`ResourceState.owner`),
  falling back to the gatherer's owner for an unowned field; both are the same player in the required
  scenarios.
- 2026-12-28 — tasks 6.1–6.4 — parent glue beyond the listed files: `hf_sim/src/lib.rs` re-exports the
  new entity types and `building_footprint`; `systems/gather_helpers.rs` holds gather's lookup helpers
  (400-line rule); `hf_client/src/app_summary.rs` takes the summary methods out of app.rs so app stays
  under 400 lines. `Demo::Economy` adds the 48×48 `economy_map` (dirt at x 8..=16/y 9..=15, x 19..=26/y
  9..=13 and x 5..=8/y 10..=16), `economy_setup()` returns an `EconomySetup` struct (hall 10,10;
  granary 16,12; sawpit 10,18; berry bushes 14,7 / 15,6 / 13,8; trees 6,11 / 6,14; gold 17,7; stone
  16,17; fields 20,10 and 24,10; twelve settlers on row y=14 x=9..=14, column x=9 y=13..=9, and
  (10,9)), and the five scripted Gather commands are submitted on the first tick of turn 0 (executed on
  turn 2). `main.rs` loads the atlas for the economy demo, draws `ui::hud::draw_hud` for every session
  demo and moves its debug text below the 36 px bar. `render/entities.rs` maps `Order::Gather` to the
  atlas `gather` animation; `render/objects.rs` draws finished building frames and coloured node/animal
  markers so the economy screenshot shows the nodes and buildings (nodes had no atlas frames). New
  integration tests: `hf_sim/tests/apply_gather.rs` and `hf_client/tests/app_economy.rs`.
- 2026-12-29 — tasks 6.1–6.4 (phase 07b fixes) — tusker contact timing uses a per-pair counter
  `World::tusk_contacts: Vec<(tusker, unit, ticks)>` (serialized, insertion order deterministic). A
  dedicated `systems::contact` pass prunes pairs that are gone or more than one tile apart at the start
  of gather and herd, and `contact::strike` advances one pair by a tick; the counter resets to 0 when it
  reaches 40, so hits land on the 40th, 80th, 120th … contact tick. Gather's tusker fight and herd's
  bite share the same counters; herd now bites every adjacent non-gathering unit whose own timer is due
  instead of only the nearest one, because the counter is per pair.
- 2026-12-29 — tasks 6.1–6.4 (phase 07b fixes) — killing an animal (goat/elk in gather, tusker in the
  gather fight) goes through `gather_helpers::kill_animal`, which sets hp 0, `resource.animal = false`,
  `unit.moving = false`, `route = Route::None` and clears `path`. `movement::walker_layer` now takes the
  entity and only accepts a node as a walker while `resource.animal` is true; `World::speed_of` returns
  0 for a carcass. Separation already visits only entities with a `UnitDef`, so node entities (live
  animals and carcasses) never take part in it and no extra filter was needed there.
- 2026-12-29 — tasks 6.1–6.4 (phase 07b fixes) — `gather::set_destination` resets `route`/`path`
  whenever `dest` changes; `deliver` now uses it for both the drop-off walk and the return-to-node walk.
  The cliff-chase test asserts, every tick, that a `Route::Path` ends on the current `dest` tile and a
  `Route::Pending(goal)` names the current `dest` tile, which fails on the pre-fix stale route.
- 2026-12-29 — tasks 6.1–6.4 (phase 07b fixes) — `gather_helpers::footprint_dist_sq` uses
  `saturating_mul`/`saturating_add` like `Pos::dist_sq`. New integration tests live in
  `hf_sim/tests/hunt.rs`; `hf_client/tests/app_economy.rs` now asserts the exact economy summary line
  `demo economy: food 200 timber 200 gold 100 stone 200 gatherers 5/2/2/1` after tick 9.
- 2026-12-29 — tasks 7.1–7.4 — parent glue beyond the listed files: the five new `World` queries
  (`can_place`, `building_at`, `spawn_point_for`, `pop_used`, `pop_cap`) live in a new
  `hf_sim/src/world_build.rs` `impl World` block and `world::building_origin` became `pub(crate)`, so
  `world.rs` stays under 400 lines. The new command handlers live in `hf_sim/src/apply_build.rs`
  (`apply.rs` only dispatches), with a shared `gather_state_for` helper used by construction's
  auto-gather and production's rally. Under-construction `field` buildings carry their 200-food
  `ResourceState` from the Build tick onward so completion needs no extra state.
- 2026-12-29 — task 7.3 — `Train`'s `queued_units` in `pop_used + queued_units < pop_cap` counts every
  queued item in all of the player's building queues, not just the training building's queue: population
  is player-wide, so two buildings must not each be allowed to reserve the same free pop.
- 2026-12-29 — task 7.2 — when a site completes, every owned unit still holding `Order::Build { site }`
  is cleaned up, not only those inside reach: in reach with a non-empty `dropoff` and a qualifying
  resource node within 12 Chebyshev tiles (`remaining > 0`, node `yields` in the dropoff list, ties by
  `EntityId`) → auto-gather, otherwise `Idle`. Out-of-reach builders would otherwise keep a Build order
  toward a finished building forever. A drop-off building with no qualifying node also idles its builders.
- 2026-12-29 — task 7.2 — a repairer checks it can pay for the whole `min(2, def.hp - hp)` heal before
  healing; if any component is short it goes Idle without healing and without a partial heal. Per-hp cost
  is `cost_component / def.hp` (integer division, thousandths) times healed hp, paid by the unit's owner.
  An under-construction target is allowed (only `hp < def.hp` is required, per contract).
- 2026-12-29 — tasks 7.1/7.3 (client) — the closed `Placement::start(def)` signature has no receiver, so
  it is the constructor `Placement::start(def) -> Self`; `update` sets `tile` and `valid = can_place`,
  `cancel` clears `def`/`valid`. The ghost fill is the contract RGB at alpha 0.25 and the 2 px outline uses
  the contract colours at alpha 0.45. The command grid is 3 rows × 5 columns with row 0 at the bottom
  (11 buttons: hall Q, cottage W, granary E, sawpit R, quarry_post T, field Y, harbor U, barracks I,
  outpost O, palisade P, timber_gate A) and adds `panel_applies`/`button_at` helpers so the parent can
  stop a panel click from also starting a ground selection. `panel_applies` additionally requires
  `hp > 0`.
- 2026-12-29 — tasks 7.1–7.4 — client glue: `app_build.rs` holds placement input and the build demo
  script (keeps `app.rs` under 400 lines); `main.rs` draws/handles the command panel at the end of the
  frame after the world, suppresses panel clicks in selection input while the pointer is over a button,
  and draws the ghost before the panel. Incomplete buildings draw atlas stage 0 (up to half done) or 1
  (over half), complete ones stage 2; the top HUD gained `Pop <used>/<cap>`.
- 2026-12-29 — tasks 7.1–7.4 — the `--demo build` script is followed literally. Its turn-60 `Train`
  settler ×2 is rejected by the closed population contract: the complete hall provides only 5 pop while
  the demo starts with 6 settlers, so the run reports `pop 6/5` and the hall queue stays 0; the cottage
  is still under construction at tick 900, so it adds no pop before the run ends. The resulting summary
  line is `demo build: buildings 3 complete 2 units 6 pop 6/5 queue 0`. This is intended closed-contract
  behavior (7.4 blocks 7.3's training), not a bug; the queue and rally mechanics are covered headless by
  `hf_sim/tests/production.rs`.
