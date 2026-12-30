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
- 2026-12-29 — tasks 8.1–8.3 — tech data is the fourth data file `assets/data/techs.toml`:
  `load_from_str(units, buildings, resources, techs)`, and `load_from_dir`/`load_default` read it.
  `GameData` gains `tech_ids`, `Def::Tech` and `tech_key/tech/techs/tech_count`; DefId order stays
  units, buildings, nodes, then techs (tech ids 74..117) so earlier ids are unchanged. The closed
  `TechDef` is extended with `requires_any`, `requires_any_n`, `requires_any_alt`, `requires_any_alt_n`
  for era requirements (era_4 = 2 of {engine_works, abbey, academy} OR 1 keep). `UnitDef`/`BuildingDef`
  gain `requires_tech: Option<DefId>` from raw `requires_tech = "<tech id>"`; gunner and bombard
  require black_powder and bombard_tower requires tower_bombards. Build/Train reject without the tech
  and the command panel hides those Train buttons. Tech ids collide with unit/building ids (node ids
  keep their existing separate namespace). Validator rules: stat/op vocabulary, era 1..=4, building is
  a BuildingDef, requires are techs, era kind has no effects, requires_any/alt name buildings with
  duplicate-free lists and n <= len, and effect tags: gather_permille tags are node ids, all other stat
  tags are unit tags or unit ids. The contract's `"settler"` effect tag therefore matches the unit key;
  lookup matches a unit when a tag equals its key or any of its `tags`.
- 2026-12-29 — tasks 8.1–8.3 — tech content: 44 techs; all 13 economy techs are era 1 and no
  non-era tech has `requires`. Forge is 5 lines × eras 2/3/4, costs F100 / F150+G100 / F250+G200 and
  30/45/60 s; names are Sharpened Blades I–III, Gambeson I–III, Barding I–III, Fletched Arrows I–III,
  Archer Padding I–III. Economy costs/times: shoulder_packs F100 30 s; pull_carts F150 T50 40 s;
  thick_cloaks F150 G50 40 s; honed_axes F100 30 s; felling_wedges F150 T50 40 s; water_sawmill
  F200 T100 50 s; iron_picks F100 30 s; deep_shafts F150 T50 40 s; wedge_splitting F100 T50 30 s;
  lift_cranes F150 T100 40 s; ox_yoke F100 30 s; iron_ploughshare F150 G50 40 s; three_field_cycle
  F200 G100 50 s. Academy (era 3): trajectory F200 G100 60 s; siegecraft F200 G100 60 s; masonry
  F150 T150 45 s; black_powder F300 G250 70 s; arrow_slits F150 G50 45 s; field_surgery F200 G100
  60 s; cartography F100 G50 30 s; tower_bombards F250 G150 70 s. Abbey (era 3): fervent_preaching
  G150 45 s; long_faith G150 45 s; siege_conversion G100 30 s; building_conversion G200 60 s;
  steadfast_heart G100 30 s. Era techs use the SPEC costs/times (era_2 F450 100 s; era_3 F700 G300
  135 s; era_4 F1000 G750 165 s). Effect encoding: pull_carts speed_permille is `mul_permille 1100`
  (900→990; the spec's printed 110 would give 99 under stat*v/1000); gather bonuses are `mul_permille`
  1150/1200/1100; masonry is building_hp_permille ×1200; conversion/faith are ×800/×700 (read as
  duration/recharge permille, i.e. faster when lower). Flag-only techs (effects = []) are trajectory,
  black_powder, field_surgery, cartography, tower_bombards, siege_conversion, building_conversion,
  steadfast_heart; siegecraft is Attack +1 ["siege"]; masonry is the only building-hp effect.
  Conversion/faith effects are data-only until M14.
- 2026-12-29 — tasks 8.1–8.3 — simulation: Player.techs is stored sorted by DefId and effects are
  applied in that order; the shipped data has no stat with both Add and Mul effects, so research order
  is unobservable. unit_stat bases: remaining def stats as-is, ReloadPermille = reload_ticks*50,
  SpeedPermille = def.speed, Carry = def.carry, SightTiles = def.sight, Gather/Build/BuildingHp/
  Conversion/FaithRecharge/Train = 1000, ArrowRangeTiles = 0; Add saturates and MulPermille uses i64
  then clamps to i32. gather_permille matches node-key tags; building_hp_max matches "building" or
  empty tags. tech_available requires a valid player/tech, Normal era <= player.era and not owned or
  Era at exactly tech.era (era techs are not stored in Player.techs), all `requires` owned, a complete
  own building of tech.building, primary requires_any met over distinct complete owned building defs
  (alt is an OR when both are configured), and affordable cost. Command::Research additionally
  requires the named building to be own, complete, of tech.building, with an empty training queue and
  no resident research; it deducts the full cost into new `BuildingState.research: Option<(DefId,u32)>`.
  systems::research runs after production in World::step, decrements one tick per tick and on zero
  clears research, either inserts the normal tech sorted or increments player.era (max 4) for era
  techs, raises existing matching owned units' current hp by each Hp Add effect capped at the new max,
  and emits ResearchDone in both cases. CancelQueue{slot:0} with an empty queue and active research
  cancels the research and refunds its full cost; otherwise it cancels the queue item. Spawning uses
  unit_stat Hp / building_hp_max; movement uses unit_stat SpeedPermille/20 with a minimum step of 1;
  gather uses Carry*1000 and node.rate_per_tick*GatherPermille/1000 (min 1); construction scales each
  builder's speed by BuildPermille; completion and repair cap at building_hp_max; train ticks scale by
  TrainPermille at queue time; Build/Train enforce requires_tech.
- 2026-12-29 — tasks 8.1–8.3 — client: command_panel returns Vec<PanelAction> for a single own
  complete selected building (Train for units with from == building and satisfied requires_tech,
  Research for building/era/not-researched with unavailable or busy buttons greyed, CancelQueue(0)
  when a queue item or research is active) or for any own unit selection (4 stances + Stop; the
  11-building Era-I palette only when a selected unit has the `build` special). Palette (11) + stances
  (4) + Stop = 16 slots, so 3×5 slots hold 0..14 and slot 15 (hotkey H) sits on a fourth row; hotkeys
  are Q..H. The parent selects an own building by clicking it when no unit is under the cursor and
  passes it as `App.selected_building`. ui/tooltip.rs draws a dark box, 1 px border, 42-character word
  wrap, 16 px white text, clamped on screen. Parent glue lives in app_tech.rs (demo script and
  PanelAction→Command), app_build.rs (building click selection and panel pointer blocking), and
  app_summary.rs (`demo tech: era <e> techs <n> food <f> research <key|none>`). `--demo tech` uses the
  48×48 build map with hall, granary, sawpit, barracks, six settlers and 3000 of each resource; it
  submits era_2 at turn 0, shoulder_packs at turn 250, and (only when era == 2) era_3 at turn 300, all
  with the standard 2-turn input delay. At the acceptance 700 frames × 50 ms = 700 ticks = 175 turns
  only the turn-0 command has executed, so the run ends with era_2 still in progress and prints
  `demo tech: era 1 techs 0 food 2550 research era_2`; headless tests cover era-2 completion
  (`demo tech: era 2 techs 0 food 2550 research none`). To keep the 400-line rule, apply tests moved
  to `hf_sim/src/apply_tests.rs`, panel tests to ui/command_panel_tests.rs and
  ui/command_panel_actions_tests.rs, and `convert_building`/`convert_tech` moved to defs_building.rs /
  defs_tech.rs; `Kind`/`Report` live in validate_tech.rs.
- 2026-12-29 — tasks 8.3 — `Command::SetStance` now updates `unit.stance` for every owned live unit
  (unknown/stale/other-owner/non-unit ids ignored), so the panel's stance buttons have an effect
  immediately instead of waiting for M19; the apply unit tests live in `hf_sim/src/apply_tests.rs`.
- 2026-12-29 — tasks 8.2/8.3 (integration) — the HUD top bar now ends with the current era
  (`Era I Founding` … `Era IV Dominion`), matching SPEC 9's HUD list and making era advances visible.
  Action buttons use short names rather than single initials (units take the first three letters of
  their name, stances `Agg`/`Def`/`Hol`/`NoA` + `Stop`, research takes the initials of its words or
  `E2`/`E3`/`E4` for era advances) because the phase-09 contract says "name (short) in the centre";
  the phase-08 building palette keeps its one-letter icon. Longer labels are drawn six pixels smaller
  so they fit the 56 px button. The panel greys a Train button whose unit era is above the player's
  era, and greys every Research button while a training queue is non-empty or a research is active
  (the simulation rejects both cases), in addition to `tech_available`. `hf_sim/tests/stat_wiring.rs`
  covers the system wiring that the research tests do not: BuildPermille (one and three builders with
  the accumulator remainder), BuildingHpPermille at completion, TrainPermille queue ticks, the
  black_powder and tower_bombards training/building gates, and SetStance ownership filtering.
  Forge tiers are gated by era only (`requires` is empty for every shipped normal tech); the generic
  `requires` validation and lookup remain for later data.
- 2026-12-29 — tasks 8.1–8.3 (phase 09 review fixes) — `tech_available` now refuses a tech that is
  already in progress at any owned building, and refuses an era tech while any owned building has an
  active era-kind research. A completion whose `def.era` no longer matches `player.era` (only reachable
  from state saved before this fix or hand-edited state) is dropped without advancing the era and
  without emitting `ResearchDone`. Regression tests live in `hf_sim/tests/research_concurrency.rs`.
- 2026-12-29 — tasks 8.1–8.3 (phase 09 review fixes round 3) — `arrow_slits` now carries the real
  effect `ArrowRangeTiles +1` tagged `["building"]` (matching phase 13's "+1 range towers" and the
  pinned `Stat`), instead of being flag-only. It is a data-only effect until M12 adds the tower range
  consumer; `unit_stat` resolves it for a def tagged `building` and leaves untagged units unchanged.
  The client tooltip now derives from the effect summary (`Arrow Range +1 (building)`), and
  `flag_text` no longer names `arrow_slits`.
- 2026-12-29 — tasks 8.1–8.3 (phase 09 review fixes round 4) — the round-4 finding repeats round 3's
  stale review: `arrow_slits` already has `ArrowRangeTiles +1` `["building"]` in `techs.toml`, is absent
  from the flag-only list above and from `flag_text`. Round 4 only added regression guards: `techs.rs`
  asserts `arrow_slits` is the only `ArrowRangeTiles` producer, `mods_tests.rs` asserts a non-arrow_slits
  tech grants none and that a mutated loaded effect value resolves through `unit_stat`, and the client
  test asserts `flag_text("arrow_slits")` is `None` while flag-only techs still resolve. `field_surgery`,
  `cartography` and `tower_bombards` remain legitimate flags: no matching `Stat` or unlock-gate stat
  exists (their contracts are fixed healing, allied vision and the `bombard_tower` tech gate).
- 2026-12-29 — tasks 9.1–9.5 — auto-acquired targets are stored only in `UnitState.target`; `Order::Attack` is reserved for explicit `Command::Attack` orders. The phase spec's `target.rs` line that would set `order = Attack` for auto-acquisition is deliberately not followed: keeping the order lets `AttackMove { to }` remember its destination, lets Defensive units know they were reacting and return to `home`, and makes `attack_cd` matter without locking HoldGround units onto a target forever. Combat processes `target` for units whose order is `Order::Attack`, `Order::Idle` or `Order::AttackMove`.
- 2026-12-29 — tasks 9.1/9.4 — building attacks are not implemented in M9: only entities with a real `UnitDef` run `combat::run`; the Watchtower/Keep/Bombard Tower attack stats are consumed by M12 (towers and keep). The battle demo's watchtower is a passive target. Buildings still deal/take combat damage and are selected as auto-targets (lowest priority).
- 2026-12-29 — tasks 9.1/9.4 — for a target below `min_range`, combat does not fire and does not walk closer or away (`moving = false`, `dest = pos`); the spec's "same (walk away is not required: just don't fire)" is read as "just don't fire". Chasing only happens when `d > reach` and the stance is Aggressive or Defensive (`stance::may_chase`); HoldGround and NoAttack units hold fire without moving.
- 2026-12-29 — tasks 9.1/9.4 — attack cooldown is `(unit_stat(owner, def, ReloadPermille) / 50).max(1)` ticks (the M8 reload modifiers therefore apply). Melee splash (`special` contains "splash", War Beast) deals `(damage / 2).max(1)` to every other hostile real unit within 700 of the primary target's position and emits `Dealt` for each victim. `Attacked` is emitted only for the primary melee hit.
- 2026-12-29 — tasks 9.2 — projectiles carry no attacker `EntityId`, so `World::compute_damage(EntityId, ...)` cannot be used at hit time; `World::damage_from_def(DefId, Pos, EntityId, base_attack, ranged)` (same formula, bonuses from the shooter's definition and elevation from the launch position) is used instead. Every projectile uses pierce armor except Boulder, which uses melee armor; this is the recorded "all projectiles pierce armor except Boulder" choice. `ProjectileHit` is emitted on every arrival (hit or not); projectile damage emits `Dealt` but no `Attacked`, because there is no attacker entity id to put in `by`.
- 2026-12-29 — tasks 9.2 — projectile kind mapping: `self_destruct` (Powder Raft) → PowderBurst; `splash_area`/`friendly_fire` (Boulder Engine) → Boulder; `pierce_line` (Bolt Thrower) → Bolt; `great_sling`/`deploy` → Stone; `fireship` → Fire; `gunner`/`bombard` → Bullet; every other ranged unit/building → Arrow. Hit resolution: primary is the nearest eligible entity within `splash_radius.max(250)` of the aim point (tie: EntityId). Stone, Boulder, Fire and PowderBurst then damage every other eligible entity within `splash_radius` for half damage (min 1); Bolt pierces every other hostile entity in a 600-wide line from `from` to the aim point for full damage. Boulder is the friendly-fire case and hits every combatant regardless of owner, including the firing player's own units and buildings; only PowderBurst excludes the projectile owner's own entities (`owner != projectile.owner`); the other kinds hit only `World::hostile` owners. Powder Raft is resolved by combat firing a speed-0 PowderBurst at the raft's position and then setting the raft's hp to 0.
- 2026-12-29 — tasks 9.2 — Trajectory lead: for a target that moved since the previous tick (`World::last_pos`, updated at the end of every step) and whose owner has researched `trajectory`, the aim point is `target.pos + velocity * travel_ticks` with `travel_ticks = ceil(distance / (speed / 20))`; lead is computed before the accuracy scatter. Accuracy always rolls `rng.below(1000) < accuracy_permille` at fire time; a miss then scatters the aim point by `(rng.range(-1, 1) * 300, rng.range(-1, 1) * 300)` in that order.
- 2026-12-29 — tasks 9.1/9.3 — `UnitState.home` is the stance post. It is set at spawn, on `Stop`, and whenever a movement trip arrives (`move_unit` Arrived branch); Defensive units walk back to it while Idle (dest = home, order stays Idle) when no hostile is in sight, so a hostile appearing during the walk interrupts the return. Auto-acquired targets are dropped when they leave `sight * 1000` for Idle units; AttackMove keeps pursuing its target until it dies. `Command::SetStance` to NoAttack clears the target of units that are not on an explicit Attack order; an explicit Attack still fires.
- 2026-12-29 — tasks 9.1/9.4 — death removes every entity with `hp <= 0` except animal carcasses, which phase 6 represents as entities of an animal node with `resource.animal == false` and `hp == 0` that stay in the world to be harvested/decayed by gather/herd. Carcasses are skipped so the existing herd/gather tests keep their semantics; live animals, units, buildings, fields and plain resource nodes at hp <= 0 are removed and get exactly one `Died`. Remaining units whose `target` points at a removed/stale entity have the link cleared; an `Order::Attack` on such an id becomes Idle.
- 2026-12-29 — task 9.5 — `Alerts` flashes for 20 simulation ticks (1 s) and therefore has an extra `set_tick` method called by the client frame loop before `draw`; `draw` never calls `get_time`, so alerts are testable headless. `Sounds::play` uses macroquad `get_time` for the 80 ms per-name throttle. `sound_for_event` maps `Attacked`→attack_sword, `Dealt`→hit_melee, ProjectileFired Arrow/Bullet→attack_arrow else attack_siege, ProjectileHit Arrow/Bullet→hit_melee else hit_building, Died→unit_die, Built→build_done, Trained→train_done, ResearchDone→research_done; the parent additionally plays `alert_attack` when an event hits one of the local player's entities.
- 2026-12-29 — task 9.5 — `--demo battle` is a 48x48 grass map with a two-tile dirt road on rows 23–24. Player 0's 11 units spawn on tiles x 13..=16, y 21..=23 (starting further east than the example so that the 500-tick run already produces a death); player 1's 8 units on x 37..=40, y 21..=22 and a watchtower at (38,24). The scripted `AttackMove` destination is the centre of tile (33,24). Summary `damage` sums the `amount` of every `Dealt` event and `projectiles` counts every `ProjectileFired` event over the run.
- 2026-12-29 — tasks 9.1–9.5 — new parent files: `hf_sim/src/world_combat.rs` (damage formula, hostility, last-position snapshot), `hf_sim/src/apply_combat.rs` (Attack/AttackMove handlers, moved out of apply.rs), `hf_client/src/app_battle_glue.rs` (battle counters/script/alerts) and `hf_client/src/battle_map.rs`; `Order` animation mapping in render/entities.rs gained Attack/AttackMove, and `order_move` moved from app.rs to app_build.rs to keep app.rs under 400 lines.
- 2026-12-29 — tasks 9.2/9.5 (phase 10 review fixes round 1) — Boulder's `can_hit` arm is now `true` (all combatants including the firing player's own), while PowderBurst alone keeps `owner != projectile.owner`. `World::step` runs `death::run` before the client receives a tick's events, so `App::sim_tick` takes a pre-step `TargetSnapshot` via `Alerts::begin_tick` and `Alerts::push_from_event` / `Alerts::event_hits_player` fall back to it when an event target is gone from the post-step world. This keeps the 9.5 minimap flash and `alert_attack` sound for lethal `Attacked`/`Dealt` hits.
- 2026-12-29 — tasks 10.1 — vision lives on `Player.vision` and starts empty. `systems::vision::run` allocates a zero `w*h` grid for every active player on its first pass (and `reveal_owner_tiles` on first use), so replacing the map cannot leave a stale-sized grid. `World::step` calls vision after `death::run` when the pre-increment tick is divisible by 4 (ticks 0, 4, 8, …) and before the tick bump. Active players are processed in player order; inactive players are skipped and keep an empty grid. Each pass downgrades the player's `2` cells to `1`, then every owned entity with sight > 0 marks its Chebyshev square as `2` without downgrading anything: units use `unit_stat(owner, def, SightTiles)`, buildings `def.sight`, resource nodes 0.
- 2026-12-29 — tasks 10.1 — fields carry both a building definition (data sight 3) and a player-owned `ResourceState`; following the phase contract's "resource nodes owned by the player like fields" and "node → 0" they are treated as resource nodes and reveal nothing. An unfinished building still reveals its `def.sight` (no special case). `World::is_visible` / `is_explored` are false for an unknown player, an empty or wrongly sized grid and an off-map tile. `reveal_owner_tiles` sets cells to `2`, never downgrades, treats `radius <= 0` as 0 (centre only) and ignores an unknown player id. Vision helpers live in `hf_sim/src/world_vision.rs`, keeping `world.rs` under 400 lines.
- 2026-12-29 — tasks 10.2 — map fog: `render/fog.rs` draws two triangles per fogged visible tile using the exact `render/terrain.rs` diamond geometry; unexplored `(0.02, 0.02, 0.03, 1.0)`, explored `(0.02, 0.02, 0.03, 0.55)`, visible nothing. `fog::entity_visible` shows own entities unconditionally and every other owner only when its tile is currently visible; `render/objects.rs` and `render/entities.rs` skip entities it hides. Fog is drawn after `terrain::draw_world` (so it also covers hover/selection outlines on fogged tiles) and before objects/units.
- 2026-12-29 — tasks 10.2 — `render/last_seen.rs`: `LastSeen` keeps a `BTreeMap<EntityId, (DefId, Pos)>` of enemy buildings seen on a visible tile. A remembered building is drawn dimmed (`Color::new(1.0, 1.0, 1.0, 0.4)`) only while its tile is explored and not visible, with the finished stage-2 frame (`building/<key>/2/0`), the same 16 px footprint-centre offset and camera zoom as `render/objects.rs`. When its tile is visible again the entry is refreshed if the building is alive and removed if it is gone; visible enemy buildings are drawn normally by objects, own buildings are never recorded. Last-seen is refreshed in `App::sim_tick` after each stepped tick and drawn between objects and units.
- 2026-12-29 — tasks 10.2 — minimap: `Minimap::draw` (map-only demos) is unchanged; `draw_world(world, me, cam, vp)` draws texture → fog → border → viewport (fog never covers the viewport rectangle and never leaves the box), `draw_fog` is the public fog-only layer, and `draw_pings(&[Pos])` draws white 4 px rings (radius 4.0 px, 1.5 px thick) at `pos / (map_tiles * 1000)` clamped into the box, deriving the box from the current screen size. Fog colours: unexplored opaque black, explored black at alpha 0.55 (terrain × 0.45), visible unchanged; explored row runs merge into one rectangle; an empty or wrongly sized vision grid treats every tile as unexplored.
- 2026-12-30 — phase 18 review fixes (round 4) — the AI's fog-aware passability grid (`fog_view::pass_grid`) uses the neutral placement blocking rules (all known non-field buildings block Land/Amphibious, known water buildings block Water, known blocking resources block every layer) while omitting hidden non-own entities; this matches `World::pass_grid` / `can_place` without leaking hidden footprints. Home-ring patrol waypoints additionally require `World::is_explored` so the outrider only chooses ways it has actually seen. Defense reaction windows expire at `since > reaction + 200`, and `handle_defense` clears `attacked_at` both at expiry and when defense ends early for lack of a threat. `scout_queries` holds the query/enemy-mix helpers split out of `scout.rs` to satisfy the 400-line rule.
- 2026-12-29 — tasks 10.2 — pings live for 1.5 s = 30 simulation ticks; a ping stamped at `t` is active while `now - t <= 30` (age 0..=30 inclusive, matching the 20-tick inclusive window of `Alerts`), `Pings::add` prunes entries older than 30 ticks relative to the new ping, and `active(tick)` returns positions in insertion order. `P` places a ping at the hovered tile (current world tick) via `App::place_ping`; the frame loop draws `app.pings.active(tick)` with `minimap.draw_pings` after the minimap. `P` is also the command-panel hotkey for slot 9 (palisade when a builder is selected); the spec assigns `P` to pings without saying how to resolve the overlap, so `place_ping` asks the panel which buttons it currently shows: while an enabled slot-9 button is present the key belongs to the panel (a ping press never issues a build/train/research command), otherwise it places a ping. During placement mode `P` was already consumed by the placement input and places no ping.
- 2026-12-29 — tasks 10.2 — `--demo fog`: 48x48 grass map, seed 0; player 0 has a hall at top-left (8,8), settlers at (10,12), (11,12), (10,13) and outriders at (12,11), (13,11); player 1 has a hall at (34,34), levy at (33,33), (34,33) and a watchtower at (24,24). On the first tick of turn 0 the app submits `Command::Move` for both outriders to `FOG_MOVE = (22_500, 24_500)` (tile (22,24)); the 2-turn input delay with TURN_TICKS = 4 executes it on the first tick of turn 2 (pre-tick 8). Camera focus is pos (17_000, 17_000) at zoom 1.2. The summary counts `is_visible` tiles as `visible` and `is_explored` tiles as `explored` (explored includes visible), total `w*h`; the 600-frame run prints `demo fog: visible 566 explored 746 total 2304` and takes `docs/screenshots/phase11.png`.
- 2026-12-29 — tasks 10.1/10.2 — structural changes to stay under the 400-line limit: vision helpers moved to `hf_sim/src/world_vision.rs`; `hf_client/src/app_select.rs` holds click/box selection (moved out of `app.rs`); `hf_client/src/app_fog.rs` holds ping input, the fog script and the fog-demo constructor tuple; `render/entities.rs` tests moved verbatim to `render/entities_tests.rs` (included by `mod tests`) and `draw_units` takes a `UnitFrame { me, atlas, cam, vp, selection, positions, anim_ms }` struct instead of eight arguments. Tests: `hf_sim/tests/vision.rs`, `vision_sight.rs`, `vision_world.rs`, `hf_client/tests/app_fog.rs`, plus unit tests in `render/fog.rs`, `render/minimap.rs`, `render/last_seen.rs`, `pings.rs` and `fog_demo.rs`.
- 2026-12-29 — tasks 11.1–11.6 — framing/protocol: `frame` exposes `encode_frame`/`decode_frame` (incremental:
  `Ok(None)` until a whole frame is buffered)/`read_frame`/`write_frame` with
  `FrameError::{Io, TooLarge, Truncated, Postcard}`; a clean EOF at a frame boundary is `Truncated` too.
  Protocol types derive `Clone, Debug, PartialEq, Eq, Serialize, Deserialize`; helper additions
  `MIN_INPUT_DELAY`/`DEFAULT_INPUT_DELAY`/`is_valid_input_delay`, `LobbyState::new(host)` and
  `LobbySlot::empty(team, colour)` were added without touching the closed enums. Postcard enum order is
  part of the wire format (docs/PROTOCOL.md).
- 2026-12-29 — task 11.2 — relay: host = lowest occupied slot (the first connection gets slot 0 and its
  `Welcome` is sent before the first `Lobby` broadcast); tokens are non-zero monotonic per-seat values kept
  for reconnects; Hello validation runs Version → DataHash → Token → Starting → NameTaken → Full, duplicate
  names compare case-insensitively and empty names count as names. `SetSlot` can never move a connection: a
  different seat yields `Reject(BadSlot)` and keeps the connection open; a bad token yields `Reject(Token)`
  and closes. The relay picks the match seed from its own non-deterministic source (clock + counter) and
  only has to send the same value to everyone. `drop_slot(slot, turn)` frees the lobby seat, broadcasts
  `Dropped`, excludes the seat from `turn` onward (future drops still require earlier submissions) and
  re-runs bundle release. In-progress disconnect/`Leave` sends `Waiting` and keeps the seat required until
  `drop_slot`; there is no 60 s auto-drop in the server (the grace clock is host/UI-side;
  `DISCONNECT_GRACE_SECONDS` is a UI constant). Bundle release stops rather than emitting empty bundles
  when no active seats remain. `PauseRequest` is accepted from the host and ignored (pause = host stops
  submitting); `Chat` scope Spectators is dropped because v1 has no spectator seats;
  `LobbySlot::ping_ms` stays 0 because the relay does not time round trips (clients measure RTT with
  `NetClient::ping_ms`). The server is split into server.rs + server/{state,turns}.rs, tests into
  tests/{server,server_turns,lan}.rs + tests/server_support/mod.rs, and hf_server gained the hf_net
  dependency.
- 2026-12-29 — tasks 11.3–11.5 — `NetClient::connect` performs Hello/Welcome synchronously (`Reject` →
  `io::Error`), sets TCP_NODELAY, then runs reader/writer threads; `poll` drains queued `ServerMsg`s and
  sends an automatic `Ping` about once per second (ids start at `1 << 31` so manual ids cannot collide);
  `ping_ms` is the last matching `Pong`'s RTT; `Drop` shuts the socket down so both threads exit; `send`
  returns `BrokenPipe` after EOF and `connect_with_token` supports reconnect. `NetSession` clamps delay to
  2..=6, sends empty `TurnCommands` for turns `0..D` in `new`, queues submitted commands by target turn
  `T+D`, sends `TurnCommands{T+D}` (empty allowed) and `Checksum{T}` (when `T % 20 == 0`) as turn `T`
  completes, executes only buffered bundles (first bundle per turn wins, stale ones ignored); status is
  Desync > Ended > Waiting > Running; `Waiting` remembers the latest slot and any `TurnBundle` clears it;
  `Dropped{slot == local}` → Ended; `Catchup` bundles are buffered. The parent wraps both session kinds in
  `ClientSession` and keeps the `LocalSession` API intact; the inline LocalSession tests moved verbatim to
  `src/session_tests.rs`. The app pumps the NetClient in `App::sim_tick`, records chat lines (log capped at
  200), writes `logs/desync_<turn>_slot<slot>.txt` (Debug World + checksum) and freezes the simulation on
  `Desync`, shows WAITING for a `Waiting` slot, and has in-game chat (Enter focus, Escape close, Enter
  send, All scope). Reconnect/Catchup exists in protocol/server/NetClient but the app does not
  auto-reconnect; no UI key was specified for it. The protocol's `Start` carries no delay field, so each peer picks its own delay locally; the GUI uses the default 2 (and `NetSession::new` accepts any 2..=6, which the network test and smoke runs set to 2).
- 2026-12-29 — tasks 11.3–11.6 — headless flags run before any window is created: `--demo net` starts an
  in-process relay and two loopback clients and prints `demo net: turn 500 checksum <h>`; `--net-host
  <port>` starts a relay plus local host client and `--net-connect <addr>` joins it, both auto-ready, the
  host sends `SetSettings`/`StartRequest` once two occupied humans are ready, both play the same
  500-turn scripted match (a Move for the local player's own units every 10 turns) and print
  `net match: turn 500 checksum <h>`; the host keeps the relay up 2 s after reaching turn 500 so the guest
  can finish. Every peer builds the shared start world from the seed alone (`net_game(seed)`: a hall and
  two settlers for each of the 8 slots on the 64x64 default map), so both sides are identical regardless
  of lobby size. Headless modes do not create the macroquad window; the normal launch shows the menu and
  `--demo <name>` still opens a demo directly. `--net-*` are smoke modes only; real play uses the menu
  (Host advertises the actual port on LAN, Join uses the typed address or a LAN row, Refresh LAN calls
  `browse` for 400 ms). Setup Start launches the existing match demo at the chosen speed; Setup is
  otherwise a placeholder. Lobby slot clicks send `SetSlot`; the resulting server `BadSlot` rejection is
  ignored in the lobby chat. The host tries `DEFAULT_PORT` and falls back to an ephemeral port.
- 2026-12-29 — task 11.6 — LAN discovery payload `HEARTHFALL|<PROTOCOL_VERSION>|<port>|<name>`; names are
  sanitised (`|` and control chars → space, at most 64 chars); parsers reject wrong prefix/protocol, port
  0, empty or overlong names; browse results are deduped and sorted by (name, port, addr) and a bind
  failure returns an empty list. `advertise`/`advertise_to` spawn a thread that sends immediately then
  every second (20 ms stop slices; send errors are retried; `set_broadcast` errors are ignored so a
  machine with no network still gets a live handle); `DiscoveryHandle::drop` stops and joins the thread.
  `browse_on`/`advertise_to` are public loopback test hooks; tests/lan.rs covers payload/dedupe on
  127.0.0.1. The menu's LAN list is populated only on Refresh LAN, and a hosting client advertises its
  actual port.
- 2026-12-29 — tasks 12.1–12.4 — `Player` gains `pub team: u8` (default: the slot index) and
  `World::allied(a, b)` is true for the same player or two active players with the same team; full
  diplomacy still arrives in phase 15. `World::pass_grid(layer)` remains as the neutral (NATURE) grid
  used by placement and the phase-06 tests and now equals `pass_grid_for(PlayerId::NATURE, layer)`
  (all gates closed); pathing uses `pass_grid_for(owner, layer)`. `PathRequest` gained
  `player: PlayerId`, `PathQueue` keyed its active search and `process` by `(player, layer)` with the
  added `keys()`/`process_for(player, grid, budget, out)` (`process` stays as a player-0 wrapper for
  the phase-05 unit tests), and `FlowField` gained `player: PlayerId`; the public
  `World::flows: Vec<(Tile, u8, FlowField)>` tuple shape is unchanged, so the flow cache matches on
  `field.player`. The per-tick node budget is split across `(player, layer)` keys, total still 4000.
- 2026-12-29 — task 12.1 — the pinned `Command` enum has no gate-lock command, so gates are always open
  to their owner and that owner's allies and blocked for everyone else; locking (and the corresponding
  client control) is deferred. Wall placement drags along the axis with the larger tile delta, ties go
  horizontal, endpoints inclusive; a gate or any non-wall building is a single click. The client submits
  one `Command::Build` per wall tile with the same `units` list and lets the simulation validate each;
  no client-side cost/placement pre-check is done for the other tiles of a drag.
- 2026-12-29 — task 12.2 — `World::building_stat(owner, def, stat)` mirrors `unit_stat` for buildings
  (building-tagged effects). `Stat::RangeTiles` for a building starts at `def.range`, applies
  `RangeTiles` effects and then also adds building-tagged `ArrowRangeTiles` effects: the phase-09
  `arrow_slits` data is encoded as `arrow_range_tiles +1`, so this is its M12 consumer. Towers fire
  every `def.reload_ticks` (already ticks), use `building_stat(Attack|RangeTiles)`, check
  `def.requires_tech` (the `tower_bombards` gate) at fire time, target the nearest hostile unit before
  any hostile building (nearest, then `EntityId`) within `range * 1000`, skip garrisoned units and
  resources, and fire a primary `Arrow` (watchtower/keep/any future attack building) or a `Bullet`
  with `splash_radius = 500` for `bombard_tower`. Every garrisoned unit whose def tags contain
  `archer`, or whose key is `settler`, adds one extra `Arrow` projectile at the same target with
  attack 4 and its own def as `built_from_def`; the primary attack is not increased. `tower::run`
  executes before `combat::run` and `projectile::run`, so a tower projectile advances 75/125 units in
  the tick it is fired (the tower tests assert `from`, not the post-step `pos`). `BuildingState.attack_cd`
  counts down only while positive and is reset to the reload on firing.
- 2026-12-29 — task 12.3 — `BuildingState` gained `garrison: Vec<EntityId>`, `attack_cd: u32` and
  `heal_acc: u8`; `UnitState` gained `garrisoned`, `saved_order`, `deployed` and `deploy_ticks`.
  Garrison targets must be own, complete and `def.garrison > 0`; only own real units within 2 tiles of
  the footprint enter, and units whose def `special` contains `carry_infantry` (the Ram) never do.
  Entering saves the previous order, clears the active order/route/target, moves the unit to the
  building position and preserves its `GatherState` only when the saved order was `Gather` (so
  `TownBell` unringing resumes gathering). TownBell takes own civilian-tagged units with `Gather` or
  `Idle` orders within 12 tiles of the hall footprint, up to capacity; unringing ungarrisons the hall
  and restores the saved orders. Ejection places units in a deterministic 3-wide formation 300 units
  apart around `spawn_point_for`, clamped on-map. Healing is 1 HP per 10 ticks (2 HP/s) for every live
  listed occupant of a complete building, with stale entries pruned; `death::run` calls
  `garrison::eject_before_death` before removing a dead building so occupants survive with no `Died`
  event. Garrisoned units are skipped as actors by target, movement, combat, gather, herd, separation
  and deploy movement/fire checks.
- 2026-12-29 — task 12.4 — `Deploy` applies only to units whose `special` contains `deploy` (Great
  Sling): deploying sets `deployed = true`, `deploy_ticks = 120` and stops movement; an explicit
  `Attack` order/target survives so the sling fires once ready, while a `Move` order becomes `Idle`
  (an `AttackMove` keeps its destination). Undeploying is immediate (`deployed = false`,
  `deploy_ticks = 0`). A deployable unit fires only with `deployed && deploy_ticks == 0`, and no unit
  with `deploy_ticks > 0` may move or fire. The Ram's `carry_infantry` (4 infantry) is deferred to M19
  QoL: it cannot be garrisoned and simply fights with its data `+120 building` bonus. Boulder friendly
  fire and Bolt piercing needed no new code (phase 10); Powder Raft self-destruct stays with naval
  (phase 14). `--demo siege` is a 48x48 map with a full-height palisade wall at x=30 and a 1x4 timber
  gate at (30,24): player 0 has a hall, 4 settlers, 2 rams, a boulder engine, a great sling and a
  watchtower; player 1 has the wall, gate and 3 levy behind it. Turn 0 deploys the sling, turn 1
  AttackMoves every player-0 unit to (36.5, 24.5). Its summary prints
  `demo siege: p0 <living p0 units> p1 <living p1 units> buildings <living buildings of both players> deployed <units with deployed true>`.
- 2026-12-29 — tasks 12.1–12.4 (phase 13 review fixes round 13) — `projectile::resolve` applies splash to a `Bullet` only when its `splash_radius` exceeds `ProjectileKind::Bullet.splash_radius()` (250), so the bombard tower's 500-radius Bullet splashes for half damage while gunner/bombard bullets stay single-target. `siege::run` forces any deployed unit with `deploy_ticks > 0` stationary (`moving = false`, `dest = pos`, `route = Route::None`, `path.clear()`) before decrementing, so a Move/Gather/AttackMove issued mid-deploy cannot freeze the countdown; the movement order is cancelled instead of resuming after deployment.
- 2026-12-29 — tasks 13.1–13.4 (phase 14 naval) — `shore_only` building placement requires an all-water footprint with no blocking resource/building and at least one passable land tile in the footprint's 8-neighbour ring; `spawn_point_for` scans the expanded ring clockwise starting at the NE corner (NE corner, E edge, SE corner, S edge, SW corner, W edge, NW corner, N edge) and returns the first passable-water tile centre. Water-special buildings (`fish_trap`) place on passable water and are built by units with `build_trap`; Harbor data gains `dropoff = ["food"]` so fishing ships deliver food there. `systems::naval::run` handles fish-tagged `fishing` ships gathering `deep_fish`/`fish_trap` with a 1-tile node reach, while `gather::run` skips ship-tagged units and land gatherers keep `shore_fish`; finished Fish Trap buildings get a 700_000-food `fish_trap` resource node at construction completion (and via `spawn_building`), and deplete with the ordinary `Died` event. Ferries are transport targets stored in a new serialized `UnitState.garrison: Vec<EntityId>` occupant list; Garrison reach is 1 tile and capacity 10, Ungarrison ejects to the nearest player-land-passable tile scanned in Chebyshev rings row-major, and death ejects transport passengers too. Ship combat: Fire speed is 1200 (splash 600, 250 ms reload from data); Gun Carrack fires a 500-splash Bullet; PowderBurst `can_hit` uses `!world.allied(owner, target)` (spares owner and same-team allies); a `self_destruct` unit ordered `Move` within 1 tile of a hostile ship detonates through the normal projectile path in the same tick; units with Attack stat 0 never auto-acquire and never deal melee/projectile damage. `--demo naval` is a 48x48 shallow-rimmed lake map with player 0's Harbor, 2 skiffs, War Galley and ferry with 4 levies already aboard, and player 1's Harbor and War Galley; the summary counts living ships per player and player-0 food.
- 2026-12-29 — tasks 13.1–13.4 (phase 14 review fixes round 1) — the phase-14 closed contract line "a `fireship` deals 110 damage on contact" conflicts with SPEC §5.4 and `assets/data/units.toml` (`fireship`: attack 3, `+2` against `ship`; the `110` attack belongs to the `powder_raft`). The SPEC unit data is kept as the source of truth: a fireship's Fire projectile uses base attack 3 plus its `+2` ship bonus minus the target's pierce armor (2 damage on a `powder_raft` with pierce armor 3), and the test was renamed to `fireship_fire_projectile_uses_spec_data_damage` to state that honestly. Transport ejection is detected by `is_transport_unit` (no `hp > 0` check), so `garrison::eject_before_death` unloads a dying ferry, and `Command::Delete` calls `eject_before_death` before removing any entity so deleting a ferry also unloads its passengers onto land.
- 2026-12-29 — tasks 13.1–13.4 (phase 14 review fixes round 3) — `spawn_point_for` for a `shore_only` building delegates directly to `shore_spawn_tile` and returns `None` when no passable-water tile exists on the footprint ring, instead of falling through to the generic land tile below the footprint. A harbor placed on a fully land-ringed 3×3 pond is placeable but has no water spawn point.
- 2026-12-29 — tasks 13.1–13.4 (phase 14 review fixes round 14d) — water-special (`fish_trap`) building footprints block `MoveLayer::Water` from site spawn, and `Command::Build` is rejected when any real non-garrisoned unit stands on the footprint (the alternative "reject" branch of the review's reject/relocate choice). Gather eligibility is centralized in `hf_sim::gather_rules`: water nodes (`deep_fish`, `fish_trap`) need a `ship` def with `fishing`, all other nodes reject ships; an ineligible rally target falls back to the existing `Move` order instead of a dead `Gather` order. Finished Fish Trap resource amounts come from `fish_trap` node `amount_milli`.
- 2026-12-29 — tasks 14.1–14.5 (phase 15 support) — the `relic` node is the 12th `resources.toml` node with `yields = "gold"`, `amount = 0`, `rate = 20`, `blocks = false`; the node validator allows `amount = 0` only for the key `relic` (all other nodes still require > 0). Relics are stored per owner in `Player.relics: u8` and per Abbey in `BuildingState.relics: u8`; gold income is `Player.relics * 25` thousandths per tick, and when an Abbey dies or is deleted its stored relics are lost and subtracted from the owner's count (the relic entity is not respawned). A chaplain that has picked up a relic and is idle auto-walks to the nearest own complete Abbey; pick-up reach is Chebyshev 1 tile, deposit reach is 1 tile from the Abbey footprint.
- 2026-12-29 — tasks 14.1–14.5 (phase 15 support) — `trade_wagon` data gained `special = ["trade"]` (it was empty while `trade_barge` already had it) so both trade units share the `trade` special as the contract states. Conversion applies the existing `conversion_permille` and `faith_recharge_permille` Abbey techs on top of the base 4000..=10000 ms roll and 1200-tick cooldown; with no techs the base values are exact. Immunity/resistance failures consume the faith cooldown without consuming an RNG roll.
- 2026-12-29 — tasks 14.1–14.5 (phase 15 support) — `World.diplomacy` starts with `Ally` on the diagonal and `Enemy` off-diagonal; `World::allied` still treats two active players on the same `Player.team` as allied so the phase-13 gate/naval tests that set `team` keep passing, while `SetDiplomacy` reads/writes both matrix entries. `World::hostile` checks the matrix (Enemy only; Neutral is neither hostile nor allied). Cartography vision sharing is directional per the 14.5 contract: a source owner with `cartography` shares its sight with allies, while an ally without it reveals only to itself (see round 1 review fix below).
- 2026-12-29 — tasks 14.1–14.5 (phase 15 support) — there is no `chapel` building definition in `assets/data/buildings.toml`, so `--demo support` uses a player-0 `hall` as the chapel alongside the Abbey, two Markets (so the Trade Wagon has a far own market), two Chaplains, five relics (one near the fetching Chaplain, scattered across the map), one Trade Wagon and a passive enemy levy for the conversion demonstration. The summary prints gold in whole units (`resources[gold] / 1000`) and price as the raw thousandths value.
- 2026-12-29 — tasks 14.1–14.5 (phase 15 review fixes round 1) — `gather_rules::can_gather` rejects `relic` nodes so rally points and gather orders fall back to `Move`/idle and only the `apply.rs` `is_relic` branch plus `systems/relic.rs` can consume a relic. Chaplain `valid_target` requires a defined unit or building, so explicit `Attack` orders on trees, gold nodes, animals or relics never start conversions. Cartography sharing follows the pinned directional contract: `shares = owner == me || (allied(me, owner) && has_cartography(owner))`; an ally with the tech shares its sight, an ally without it does not.
- 2026-12-29 — tasks 15.1–15.9 — phase 16 faction data table (data-driven, no sim special cases for bonuses): Aldermere = archer range +1 at era>=3 and +1 again at era>=4, Fields cost ×750 permille; team Archery Yards train ×870 permille; unit Mere Longbow (range 9) / IV (range 10); techs Yew Staves (range +1 archers) / Volley Drill (attack +2 archers). Korvash = Stables units cost ×900, hunt (+15% gather on goat/elk/tusker); team Outrider sight +3; Steppe Lasso / IV with `slow`; Remount (cavalry speed ×1100) / Endless Herds (cavalry hp +20). Durnholt = buildings hp ×1200 (`building_hp_permille` tags building), stone gather ×1150; team watchtower/bombard_tower sight +2; Shieldbreaker / IV (+25/+35 vs building); Deep Foundations / Iron Gates (building hp ×1100 each). Saltreach = ships cost ×850, trade gold ×1200 (`trade_gold_permille`); team Harbor sight +4; Reef Corsair / IV `amphibious`; Tar Hulls (ship pierce armor +1) / Free Ports (ship train ×860). Vaelmark = Levy line cost ×800, infantry speed ×1100 at era>=2; team Barracks train ×870; Oathsworn / IV (140/170 hp); War Songs (infantry attack +1) / Last Stand (infantry hp ×1150). Sunmarch = Chaplain hp ×1500, free first Abbey tech; team relic gold ×1250; Sun Lancer / IV `charge`; Pilgrim Roads (cleric speed ×1100) / Radiant Order (cleric hp ×1200). Thornwood = timber gather ×1150, Sawpit techs cost 0 food (`res = "food"` cost ×0); team Outposts cost 0 stone; Briar Stalker / IV `stealth_forest`; Snares (archer range +1) / Living Walls (building hp ×1100). Ashfeld = siege cost ×850, Forge techs cost 0.75 food; team Engine Works build rate ×1200; Ember Cannoneer / IV range 7/8 `splash`; Fine Powder (siege attack +1) / Long Barrels (siege range +1). Unique units are Keep era 3 (upgrade IV costs 1.5×, train 30–38 s, cost 160–230 res); unique techs are Keep era 3/4, 200–500 res, 45–80 s. `Stat` gained CostPermille, RelicGoldPermille, HpPermille, FreeFirstAbbeyTech and TradeGoldPermille appended after the existing 16 variants (existing order unchanged); `Effect` gained `era` (0 = any) and `res` (empty = all resources). The closed-contract Aldermere example's 870 train permille is read as duration permille (15% faster), while `build_permille` multiplies constructor progress rate (Ashfeld 1200 = 20% faster).
- 2026-12-29 — tasks 15.1–15.9 — phase 16 fifth data file `assets/data/factions.toml`: `load_from_str` takes a fifth argument; `load_default` embeds it and `load_from_dir` reads `FACTION_FILE`; DefId order remains units → buildings → nodes → techs → factions (factions appended after techs, earlier category order unchanged). Validator adds Kind::Faction/faction_messages/factions.toml label and checks unique ids, referenced unique unit/upgrade and techs exist, `unit.from == keep`, both techs' building == keep, era 3/4, effect stat/op/era/res/tag vocabulary. `GameData` gains `faction_ids`, `Def::Faction`, `faction()`, `faction_key()`, `factions()`, `faction_count()`; data hash includes faction defs, effect era and res.
- 2026-12-29 — tasks 15.1–15.9 — phase 16 bonus resolution in `hf_sim/src/mods.rs`: faction effects apply first, then every active teammate's team_effects in player order (team = `World::team_of(player)` from `Player.team`, default player index), then researched techs in DefId order; effect era applies when player era >= era; unit tag matching includes unit key, line, unit tags and from-building key; building tag matching includes `"building"` or building key. `unit_cost`/`building_cost`/`tech_cost` apply cost_permille with optional res scoping and allow value 0 to mean free; Build/Train/Research use these and store `QueueItem.paid` / `BuildingState.research_paid` for refunds; `build_permille` multiplies constructor progress rate; Sunmarch free first Abbey tech is tracked by `Player.free_abbey_tech_used`; relic income multiplies `RELIC_GOLD_PER_TICK` by `relic_gold_permille`; trade income multiplies by `trade_gold_permille`; building vision uses `building_stat(SightTiles)`. Unique-unit behaviors: Steppe Lasso applies a 100-tick 700-permille slow through combat/projectile hits (`systems/faction.rs`); Sun Lancer charge multiplies melee damage ×3/2 when the target is ≥900 units away within reach; Ember Cannoneer fires a 500-radius splash Bullet; Briar Stalker `is_stationary_stealthed` is skipped by auto-target acquisition when stationary next to any tree node; Reef Corsair uses the existing Amphibious path layer; Shieldbreaker anti-building is the data bonus.
- 2026-12-29 — tasks 15.1–15.9 — phase 16 client: `Demo::Factions` (`--demo factions`) is a 48×48 grass map with Aldermere player 0 (Mere Longbow) and Durnholt player 1 (Shieldbreaker) and prints `demo factions: p0 <key> p1 <key> checksum <c>`; setup screen gained a Faction row cycling the eight SPEC 5.7 names; `docs/screenshots/phase16.png` is the acceptance screenshot.
- 2026-12-29 — tasks 15.1–15.9 (phase 16 review fixes round 2) — split the over-400-line files without behavior changes: `world.rs` faction queries moved to `world_faction.rs`; `mods.rs` cost resolution moved to `mods_cost.rs` (and the unused `GameData` import/stub removed); `construct.rs` repair helpers moved to `systems/construct_repair.rs` with `WorkArea`/`reset_idle` crate-visible; setup-screen tests moved from `tests/screens.rs` to `tests/setup_screen.rs`. All are under 400 lines.
- 2026-12-29 — tasks 15.1–15.9 (phase 16 review fixes round 3) — `combat::process_unit` now derives weapon range from `world.unit_stat(owner, def, Stat::RangeTiles).max(0)` so Aldermere era bonuses and yew_staves/snares/long_barrels affect real firing reach; `world_combat::damage_inner` reads target armor through `unit_stat(target_owner, def, ArmorPierce|ArmorMelee)` so `tar_hulls` reduces real projectile damage; `tower::pick_target` skips `World::is_stationary_stealthed(entity.id)` like `target::acquire`. Behavioral regression tests live in `tests/faction_range_fix.rs`, `tests/faction_tar_hulls_fix.rs`, and `tests/faction_stealth_tower_fix.rs`; scratch root file `-f` was removed.
- 2026-12-29 — tasks 15.1–15.9 (phase 16 review fixes round 16d) — `BuildingState` gained `research_free` (serde default false) recording that the active research consumed Sunmarch's free-first-Abbey-tech bonus; `release_free_abbey_research` clears `Player.free_abbey_tech_used` on research cancel and on entity delete/death before removal, while successful completion keeps it consumed. The saved sprite atlas is regenerated and guarded by a test that every `UnitDef` has at least one idle frame; `docs/screenshots/phase16.png` is regenerated with both unique units visible.
- 2026-12-29 — tasks 15.1–15.9 (phase 16 review fixes round 16e) — ranged versus melee classification uses the base unit definition (`def.range > 0`), not the stat-modified `RangeTiles`; modified range only sets firing reach for units that are already ranged, while melee units keep base reach 800, so Long Barrels never turns the Ram into a projectile unit.
- 2026-12-29 — polish (camera controls) — the edge-scroll gate and `H` focus helper live in `app_input.rs` with its test in `app_input_tests.rs` (included from `app.rs`) so `app.rs` stays under 400 lines. The demo camera is clamped immediately in `App::new` with viewport `(0, 0)` (strict map bounds, since no viewport exists headlessly), then `handle_input` reclamps with the real viewport after every pan and zoom.
- 2026-12-29 — polish 2 (fog gate, camera overscroll, minimap drag, debug hint) — `fog::draw_fog` and the minimap fog are rendered only when `app.demo == Demo::Fog`; all other demos and the skirmish match use the unfogged minimap `draw` path. Minimap clicks/drags are routed through `App::handle_minimap_click` in `app_input.rs` and the minimap hit-test is `render::minimap::minimap_tile_at`. Minimap tests moved to `render/minimap_tests.rs` (included from `minimap.rs`) to keep both files under 400 lines.
- 2026-12-29 — tasks 16.1–16.9 (phase 17 maps) — `GeneratedMap` gained an additive `extra_nodes: Vec<(&'static str, Tile)>` field for decorative forests (`tree` nodes placed by open_plains, deepwood, great_lake, walled_holds, highlands, coastline); `spawn_world` spawns them, fairness ignores them except land/duplicate-tile checks. The closed-contract fields (`map`, `starts`, `relics`) are unchanged.
- 2026-12-29 — tasks 16.1–16.9 (phase 17 maps) — the fairness invariant "pairwise start distances within ±15 %" is checked on nearest-neighbour start distances (and equal radius from map centre): on an evenly spaced circle of 4+ starts, adjacent chords are equal while opposite pairs are necessarily farther apart, so a literal all-pairs bound is mathematically impossible. `fairness::starts_spaced` and `tests/fairness.rs` implement the nearest-neighbour reading.
- 2026-12-29 — tasks 16.1–16.9 (phase 17 maps) — starting-set patch/woodline semantics: 2 gold patches = 2 adjacent pairs (4 gold nodes), 2 stone patches = 2 adjacent pairs (4 stone nodes), 3 woodlines = 3 separate straight lines of 6 trees (18 tree nodes); every start therefore has 40 nodes. `fairness::validate_start` and both test suites enforce that reading.
- 2026-12-29 — tasks 16.1–16.9 (phase 17 maps) — client `--size <n>` keeps accepting `WxH` for window dimensions and also accepts a bare integer as the map side length for `--demo maps`; the maps demo reveals all world objects to player 0 in the renderer (`reveal_all`) so the screenshot shows every start and forest, while fog behaviour in other demos is unchanged.
- 2026-12-29 — tasks 16.1–16.9 (phase 17 review fixes round 1) — all eight maps place starts through the shared `placement::populate_valid_starts` retry helper; `start_set::place_shape` keeps gold/stone patches at least Chebyshev 2 apart (a new tile must not touch an existing same-kind node outside the current patch), so each start has two non-touching gold components of size 2 and two non-touching stone components of size 2; `tests/fairness.rs` enforces exactly two components `[2, 2]` and calls `fairness::validate_start`. `open_plains::pick_spot` uses unsigned modulo before casting hash words to `i32`, fixing out-of-bounds wrapped tiles that dropped dirt/forest clusters for some seeds.

- 2026-12-30 — tasks 17.1–17.6 (phase 18 AI) — `AiState` keeps the closed-contract fields and adds two implementation fields (`resign_since` for the 60 s resign rule, `enemy_base` as a fog-aware memory of a seen hostile building); `AiState::new` initializes them. Build orders are stored in the SPEC `steps = [...]` table form (`{ build = "..." }` / `{ research = "..." }`, `at` threshold) and the parser also accepts the earlier `[[plan.step]]` spelling. Early Era-II buildings (Archery Yard, Stables, Forge, Market) are placed after the `era_2` research step in the TOML plans because the data marks them Era II; Standard's plan uses the same `standard_fast_iii` id with thresholds that fit the 20 s/tick economy so it reliably reaches Era III and attacks inside the default `ai_match` budget (44,000 ticks). AI building placement requires a workable ring, open training spawn tiles and never covers an existing spawn tile (a spawn inside another footprint cannot path out); fields are exempt from the ring requirement because they are walkable. Gatherers and placements avoid live tuskers, and military clears tuskers near home, because wandering tuskers otherwise kill builders and drain the economy. Easy/Novice have smaller army caps so they skip the late wave (difficulty behaviour), while Hard's cap and early barracks let it win most `ai_match` runs. Brutal's `harvest_bonus_permille = 1200` is stored on `Player` (default 1000, serde default) and multiplies carried deposits in `systems/gather.rs` and systems/naval.rs; by contract only Brutal ignores fog and gets the bonus, to be noted in UI text later.
- 2026-12-30 — tasks 17.1–17.6 (phase 18 review fixes round 1) — `standard_fast_iii` is restored to the closed-contract steps and thresholds (`cottage/2, granary/3, sawpit/4, barracks/5, archery_yard/8, stables/10, era_2/12, forge/14, market/16, era_3/20`), with the single documented minimal move of `era_2` ahead of `archery_yard` because Archery Yard and Stables are Era II in data; `RawPlan.settler_target` is optional with default 20 so the exact spec snippet parses. Field steps were added only to the novice/easy/hard/brutal plans and `try_field` builds a field only when the plan contains a `build = "field"` step. `try_dropoffs` replaces destroyed Granary/Sawpit/Quarry Post based on existing gatherer counts and no longer bails out while a Hall stands. Gather node scoring is own-drop-off aware (`dist(settler,node) + dist(node,nearest own drop-off)`), and tusker checks plus reserved spawn tiles are fog-aware (`near_tusker` takes player/use_fog; hidden tuskers are ignored except on Brutal). `AiState` records `attacked_by`/`attacked_target`/`attacked_settler_near_hall` from `SimEvent::Attacked`; defense targets the recorded attacker after `reaction_ticks`, TownBell rings only for an attacked own settler near the Hall (legacy `attacked_at`-only states keep the old fallback), and all military/scout/naval/economy modules filter units already claimed by earlier commands in the same tick. Resign uses exactly the spec condition (the low-food extra condition was removed), scout/naval/Game skip `AiPhase::Resigned`, and Engine Works trains rams/siege through `preferences`. `BuildPlan.cursor` is `u32` (no usize in serialized state).
- 2026-12-30 — tasks 17.1–17.6 (phase 18 review fixes round 2) — `issue_build` accepts any unclaimed settler, sorting Idle/is_idle first, then active gatherers, then other orders, while skipping Build/Repair; `Game::step` snapshots `events.len()` before `world.step` and processes only newly appended events; defense validates the recorded `attacked_by` with `is_known` under fog and otherwise falls back to `nearest_hostile`; `refresh_enemy_seen` replaces counts for defs currently visible while retaining unseen defs sorted by `DefId`; `build_place` takes `player`/`use_fog` into `unit_on_footprint` and `has_clearance`, ignoring non-owned units and buildings whose entity tile is not visible under fog (including hidden building footprints in the pass grid for clearance/spawn checks).
- 2026-12-30 — tasks 17.1–17.6 (phase 18 review fixes round 3) — housing ignores the plan-step reserve (`state::affordable` for the cottage alone), research-step settler training uses `plan.settler_target` rather than `threshold + 4`, the outrider patrols the eight-tile home resource ring until tick 16,000 before the map perimeter loop so fog-aware Standard sees its whole starting food set, and the economy issues `MarketBuy { res: Food }` at a complete Market when the current research step is short of food (Standard builds a Market before `era_3`). `military_ops` and `economy_gather` tusker handling are unchanged; Standard reaches Era III and emits `AttackMove` inside the default 44,000-tick budget (seed 1 report: `era_reached 3 attack_tick 38761`).

- 2026-12-30 — tasks 18.1–18.3 (phase 19 victory and modes) — `PlayerStats::score` sums the closed-contract weights exactly: military = kills*20 + damage_dealt/50, economy = sum(resources_gathered)/2000 + buildings_built*30, technology = techs*40, society = pop_peak*2 + relics*50; the four component methods (`military/economy/technology/society`) are public for the post-game table. `VictoryState::default()` keeps derived zeros per the closed contract, while `World::new` and `apply_settings` install the spec hold timers (Monument 12 000, Relics 12 000, Hilltop 3 600 ticks), hill radius 4, hill centre at `map.width()/2, map.height()/2`, and `time_limit_ticks = time_limit_minutes * 1 200`, `treaty_ticks_left = treaty_minutes * 1 200`. Hold counters advance by 20 ticks per 20-tick evaluation (win at `>= threshold`).
- 2026-12-30 — tasks 18.1–18.3 — Abundance/Head Start/Cheat resource amounts use the SPEC whole-unit wording converted to thousandths: Abundance 100 000 units = 100 000 000, Head Start 1 000 units = 1 000 000, Cheat 1 adds 1 000 units = 1 000 000 per resource. Cheat 3 adds every `TechKind::Normal` tech whose `era` equals the issuer's current era and is allowed by their faction (era-advance techs are not auto-researched); Cheat 4 ends the match using `world.victory.condition`. Cheat table: 1 resources, 2 reveal map, 3 era techs, 4 win; all ignored unless `settings.cheats`.
- 2026-12-30 — tasks 18.1–18.3 — a `monarch` unit definition (tags `monarch` + `civilian`, no `from`, immune to conversion by the existing monarch-tag check) was appended to `assets/data/units.toml` for Crown mode; this shifts all later DefIds by one (hall 54→55, etc.), so the data-order count assertions and regenerated atlas frame count (6555→6675) were updated. `VictoryState.hold` is shared per-player; Hilltop uses only `hold[holder]` and resets it to zero when contested or absent. Conquest ignores inactive slots, silently skips elimination while no player has a force (preserving existing empty-world tests), and suppresses the all-empty case; players eliminated or resigned are marked `Player.active = false`.
- 2026-12-30 — tasks 18.1–18.3 — `World::dead_owners` is a serde-skipped per-tick `(EntityId, PlayerId, DefId)` record filled by `death::run`/delete before entities are removed, allowing `systems::stats::run(world, &events)` (called after deaths with only the current tick's slice) to count losses/buildings_lost and attribute kills from `Attacked`/`Dealt` pairs. `SimEvent::Deposited` carries the actual credited amount (after harvest bonus) and is emitted by both land gather and naval fishing deposits. `treaty_ticks_left` decrements every `World::step` after systems run; `World::hostile` returns false while positive.
- 2026-12-30 — tasks 18.1–18.3 — post-game `layout(data, width)` returns exactly 9 `(line, x, y)` entries (one header + eight player rows, y spacing 30 px) so headless tests can check non-overlapping rows; `draw` renders the winner banner, table, 8-line colour timeline graph and placeholder Save replay / Back to menu buttons. App records timeline samples every 200 ticks while `Running`, switches to the post-game screen once `GameState::Ended`, and `--demo postgame` loads deterministic synthetic 8-player data.

- 2026-12-30 — tasks 18.1–18.3 (phase 19 review fixes round 1) — `World.participants: [bool; 8]` records slots that have ever spawned a unit/building (serde default false); Conquest only evaluates once at least two slots participate (preserving single-player and empty-world tests), eliminates every active player without a force, ends with `winner: None` when all remaining forces are wiped simultaneously, and Hilltop treats only non-allied inside players as contesting while allied occupants share the hill. Hold timers advance 0 ticks on the tick-0 evaluation and 20 ticks on each later 20-tick evaluation so Monument/Relics/Hilltop win after exactly 12 000/12 000/3 600 elapsed ticks. `SimEvent::Dealt` carries `by: PlayerId` (the attacker owner, also set for splash and projectile hits) so `stats::run` credits every `Dealt` to its true owner and `Died` kills follow the last `Dealt`/`Attacked`; Cheat 3 grants techs through `research::apply_normal` (HP delta) and emits `ResearchDone`; `PostGameData::draw(&self, hover)` is the contract method (the free `draw(data, hover)` remains the implementation).
- 2026-12-30 — tasks 18.1–18.3 (phase 19 review fixes round 2) — kept every `.rs` file under 400 lines with no behavior change: victory integration tests split into `tests/victory.rs`, `tests/victory_conquest.rs` and shared helpers in `tests/victory_support/mod.rs` (all 15 tests preserved); `building_footprint`/`building_origin` moved from `world.rs` to `world_default.rs` and re-exported from `world.rs`; `within_pierce_line`/`apply_damage` moved to `systems/projectile_helpers.rs`; removed the dead `_player_id` stub and unused `PlayerId` import from `app_postgame.rs`.
- 2026-12-30 — tasks 18.1–18.3 (phase 19 review fixes round 3) — the tusker-death removal paths in `systems/gather.rs` (helper `remove_recording_dead_owner` in `gather_helpers.rs`) and `systems/herd.rs` now record `(id, owner, def)` in `World::dead_owners` before removing the unit, matching `death::run`/`apply::delete_entity`, so `stats::run` counts `losses` for player-owned units killed by tuskers. Regression tests: `tests/herd.rs::lethal_tusker_bite_counts_a_unit_loss_in_stats` and `tests/hunt.rs::gather_retaliation_death_counts_a_unit_loss_in_stats`.
- 2026-12-30 — tasks 19.1–19.2 (phase 20 controls) — formation slots are integer-only and travel direction is quantized to the dominant cardinal axis so Line/Box/Staggered spacing is exactly 900 position units; slot 0 is at/near the centre front. Group moves use the first sorted unit's stored formation and set `speed_cap` to the slowest `speed_of` in the group; `speed_cap` clears on arrival/Stop/any new non-group order. Queued orders are stored as `Order` values and activate at the start of the next tick after the current order becomes `Idle` (arrival, target gone, Stop); `Stop` and non-queued commands clear the queue. Guard auto-acquisition only considers hostiles within 3 tiles of the guarded entity, and returning stops within 2 tiles; Follow stops within 1.5 tiles and re-paths when the target moves more than 2 tiles from the stored destination.
- 2026-12-30 — task 19.3 (phase 20 hotkeys) — default hotkeys follow the contract, with patrol/guard/follow bound to V/B/N (unused by the command grid); intentional contract overlaps `attack_move`/`grid_10` both on A and `stop`/`grid_11` both on S are kept in defaults, while `Hotkeys::set` rejects a duplicate against any other action and lists every conflicting action id. `KeyChord` stores canonical macroquad key names (with `.`/`,` aliases) and persists as TOML; a missing file is created, a malformed file falls back to defaults with an error string. Options capture cancels on Escape.
- 2026-12-30 — task 19.4 (phase 20 QoL) — `--demo qol` is a 48×48 grass map with a player-0 hall training three settlers and a selected player-0 bowman near the camera centre; the queue panel starts open for that demo and Tab toggles it. Multi-building training is client-side only via `spread_train_commands` (round-robin among selected same-def buildings by queue length), while the sim keeps per-building validation. Range outlines use 48-segment circles in position space projected through `pos_to_iso`/`camera.screen_of` (so zoom scales them), drawn for exactly one selected own ranged unit and for a selected own ranged tower.
- 2026-12-30 — tasks 19.1–19.4 (phase 20 test adaptations) — existing sim/client tests that intentionally needed multiple units to share one destination (flow-field stress, separation, garrison saved move, pathing demo) now submit one `Move` per unit; the fog demo's explored-tile expectation changes from 746 to 749 because the two outriders move in M19 formation slots. The `--demo pathing` script submits per-unit moves for the same reason.
- 2026-12-30 — tasks 19.1–19.4 (phase 20 review fixes round 1) — `UnitState.queued_speed_caps: Vec<i32>` (serde default, parallel to `order_queue`) carries a queued group move's slowest-unit cap and is applied when `order_flow::progress` activates a queued `Move`/`AttackMove`; queue pushes/clears/pops go through `push_queued_order`/`clear_queued_orders`/`pop_queued_order`. `progress` skips garrisoned, deployed and deploying units. Entering a garrison or transport clears both the queue and `speed_cap` (the saved active order still restores on ejection). The field one-worker check lives in `order_flow::has_other_gatherer` and covers both active and queued `Gather { target }` entries, shared by `apply::gather_units` and `order_flow::gather_setup`. Guard acquisition checks `stance::may_acquire`, clears targets under `NoAttack`, and `combat::process_unit` only accepts a stored target for non-`Attack` orders when the stance allows acquisition (explicit `Attack` orders still fire under `NoAttack`). Lobby chat send uses `hotkeys.pressed("chat")` via `LobbyView.hotkeys`.
- 2026-12-30 — tasks 20.1–20.4 (phase 21 persistence) — `Replay::verify` and the client replay viewer rebuild the canonical match world with `hf_net::replay::build_world(settings, seed, teams)`: the standard network start (one hall and two settlers at fixed tiles for slots 0..8), then `apply_settings` and `apply_mode`; `net_play::net_game` now calls the same builder so multiplayer replays verify against the live run. Replay files use magic `HFRP` + u16 LE version + postcard `Replay`; save files use `HFSV` + u16 LE version + postcard `SaveFile`.
- 2026-12-30 — task 20.4 (spectators) — spectators connect after `Start` without a token and receive `Welcome { slot: 200 + n }` then `Catchup` with the full history; the relay sends every subsequent `TurnBundle` to spectators immediately (delay offset 0, they may lag in display) and ignores their `TurnCommands`/`SetSlot`/`SetSettings`/checksums. Reconnecting clients fast-forward contiguous `Catchup` bundles without emitting old submissions/checksums, then submit empty turns for `current..current+delay` to unblock lockstep. The old server test that expected `RejectReason::Starting` for a late newcomer now asserts the spectator Welcome + Catchup contract.
- 2026-12-30 — tasks 20.2/20.1 client glue — the client records every session's consumed turn bundles (and checksums every 20 turns) and writes `replays/<timestamp>.hfr` once a match ends; pause screen Save writes `saves/<timestamp>.hfsave`; `--demo replay` opens the replay browser/viewer (with a deterministic sample replay when `replays/` is empty) and `--replay <file>` opens a specific file.
- 2026-12-30 — tasks 20.1–20.4 (phase 21 review fixes round 1) — replay auto-recording is enabled only for canonical `build_world` matches (`ReplayMeta::can_record`); single-player custom demo worlds (custom maps/rosters not rebuilt by `Replay`'s closed `settings/seed/teams` fields) and sessions resumed from a save are marked non-recordable, write no replay and are not advanced by the persistence path. `ReplayMeta`/`SaveFile.seed` now carry each demo's real world seed (7/11/13/17/29/31/41/51/61 or the generated map seed; the fog demo genuinely uses 0) instead of a hardcoded 0. Canonical matches complete the turn in which `GameState::Ended` occurred on the live session before truncating recorded turns to completed turns (`world.tick / TURN_TICKS`) and adding a final checksum for the last completed turn, so mid-turn endings keep the live world and replay checksums equal and tampering in the last <20 turns still fails verification naming the final turn.
- 2026-12-30 — tasks 20.1–20.4 (phase 21 review fixes round 1) — replay checksum mismatches are formatted as `<turn> <got> != <want>` so `replay_verify` prints the pinned `replay FAIL <turn> <got> != <want>` line.
- 2026-12-30 — tasks 20.1–20.4 (phase 21 review fixes round 1) — a socket disconnect during a match keeps the seat required and broadcasts `Waiting`, stalling lockstep until the client reconnects with its token (`Catchup` fast-forward) or the host calls `drop_slot` (which permanently frees the seat and token); this keeps the accepted phase-12 `disconnect_reconnect_and_drop_slot` stall contract. The spec scenario "client B drops; A continues; B reconnects at turn 60" is deliberately not implemented (no AI/empty-bundle relay takeover for a disconnected seat); `tests/network_reconnect.rs` now tests the actual documented stall-then-reconnect flow instead of pre-submitting turns for the dropped client.
