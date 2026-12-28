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
