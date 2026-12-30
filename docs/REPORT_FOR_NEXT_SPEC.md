# Hearthfall — build report after phase 23, and a request for the next (graphics) phase instructions

**To:** the author of `docs/SPEC.md` (the original build specification)
**From:** the supervising agent that ran the 23-phase build, on behalf of the project owner
**Date:** 2026-12-30
**Repo:** `github.com/majidasgari/hearthfall` (public) · branch `main` · HEAD `2929e30` (phase 23 body `1219160`)
**Docs:** `docs/SPEC.md` (the contract), `docs/PHASES.md` (phase table with commit hashes), `docs/specs/phase01_m0.md … phase23_m22_finish.md` (the closed contract of every phase), `docs/DECISIONS.md` (every deviation), `README.md`, `docs/RUNNING.md`, `docs/PROTOCOL.md`

---

## 0. In one paragraph

All 23 task groups of SPEC §12 (M0 – M22) are implemented, independently reviewed, tested and pushed:
23/23 phases, 941 tests passing, 79,500 lines of Rust, clippy `-D warnings` clean, determinism tests
intact. The build boots into a complete main menu (skirmish setup, multiplayer host/join/LAN, a tutorial
and a 5-mission campaign, a scenario editor with triggers and test-play, load, replays, options) and
every system named in the SPEC exists in code with tests (economy, 4 eras, 60 techs, 55 units, 25
buildings, 8 factions, 8 generated maps, AI with 5 difficulties, deterministic lockstep multiplayer up
to 8 players, victory conditions and modes, save/replay/reconnect/spectators, editor/triggers/campaign,
options/accessibility, packaging).

**The one thing that is not "as good as possible" yet is the visuals.** Every sprite, tile, panel, sound
and font is a deterministic *placeholder* produced by `gen_assets`: flat-colour diamond tiles, 32×48
letter-stamped unit frames in 8 directions, blue prisms for buildings, rectangles + macroquad's default
font for all UI, no shadows, no water animation, no particles, no music. One extra phase (24, skirmish
wiring) is in flight right now.

We are asking you to write the next numbered phase instructions for **graphics**. This report is
everything you need for that: how the existing phases were written and verified, exactly what the
render baseline is today (file by file), a detailed list of concrete graphics work items (so the next
contracts say *what to draw, at what size, from what file, proven how* — not "make it better"), and the
constraints any new phase must respect.

---

## 1. Snapshot (facts as of 2026-12-30 13:20)

| item | value |
|---|---|
| phases complete | 23 / 23 (SPEC §12 M0 – M22) + 1 extra (phase 24, skirmish wiring, in progress) |
| `./check.sh` | `cargo fmt --all` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo test --workspace`: **941 passed, 0 failed** |
| Rust | 79,500 lines in 368 `.rs` files; 667 tracked files |
| commits | 44 on `main` |
| crates | `hf_core` 791 · `hf_data` 5,462 · `hf_sim` 33,267 · `hf_mapgen` 4,002 · `hf_ai` 6,097 · `hf_net` 5,023 · `hf_client` 22,965 · `hf_server` 51 · `hf_tools` 2,015 |
| game data | `units.toml` 1,247 lines (55 units), `techs.toml` 703 (60 techs), `buildings.toml` 422 (25 buildings), `factions.toml` 122 (8 factions), `resources.toml` 114, `build_orders.toml`, `lang/en.toml` 54 |
| scenarios | `assets/scenarios/{tutorial, m1_first_hearth, m2_embers_at_dusk, m3_relic_road, m4_saltwind_crossing, m5_the_last_keep}.toml` |
| assets today | `assets/sprites/atlas.png` (3.2 MB) + `atlas.toml` (40,051 lines, **6,675 frames**: 6,600 `unit/<key>/<anim>/<dir>/<frame>` + 75 `building/<key>/<variant>/<frame>`), 24 synthesized WAV in `assets/sounds/`, no music files, no textures, no fonts |
| screenshots | 20 PNG proofs `docs/screenshots/phase03.png … phase23.png` (+ `phase22_editor.png`, `phase22_campaign.png`), 1280×720 RGBA from the headless path |
| voice/tools | `hf_tools` binaries: `gen_assets`, `sim_bench`, `replay_verify`, `ai_match`; client has 20 `--demo <name>` scenes |
| perf | release `sim_bench` 8 players / 1,600 units: **avg 4.7 ms, p95 5.0 ms** per tick (target < 10 ms; was 49.5 ms before the phase 23 pass) |
| packaging | `packaging/package.sh` / `package.ps1`, `dist/hearthfall-linux.tar.gz` (Linux; the Windows script exists but no Windows artifact was produced on this Linux box) |
| reviews | 56 independent review reports: 19 `APPROVE`, 37 `CHANGES REQUIRED` |

---

## 2. How the build was run (so the next instructions fit the pipeline)

Every phase was a **closed contract** written in `docs/specs/phaseNN_*.md` before any code, and the same
loop was used 23 times:

1. **Contract** — `docs/specs/phaseNN_*.md`: the exact files to touch/create, exact type and function
   signatures, pinned constants (palette numbers, frame sizes, costs, orderings), the test file and test
   names, the exact stdout line a headless demo must print, the screenshot path, and a
   **Done when** list. Plus the standing rules (`docs/RULES.md`: determinism, files < 400 lines, no
   `unwrap` on IO, no `todo!()`, no dependency changes, never weaken a test, data comes from TOML).
2. **Implement** — one session on the DeepSeek harness (later the opencode CLI with
   `deepseek/deepseek-flash` after the model quota ran out) with sub-agents allowed to split the work
   into file-disjoint parts.
3. **Gate** — `./check.sh` (fmt + clippy `-D warnings` + workspace tests) must be green.
4. **Independent review** — a fresh read-only model session gets `docs/RULES.md`, `docs/SPEC.md`, the
   phase spec and the uncommitted diff, and must answer with a fixed report format:
   `## VERDICT` = `APPROVE` | `CHANGES REQUIRED`, `## BLOCKING` (file:line — what is wrong — which
   clause — the fix), `## NON-BLOCKING`, `## CLEAN`.
5. **Fix rounds** — the `BLOCKING` section is turned verbatim into a fix spec and sent back; then gate and
   review again. 19 of 56 reviews approved on round 1; the hardest phases took 5–7 rounds (see Appendix A).
6. **Commit** — one commit per phase with the phase's task numbers in the message, `docs/PHASES.md` updated
   with the hash, pushed to `main`.

**What made a phase spec work** (this is the format we want for the graphics phases too):

- It **pins numbers**: exact atlas key strings, frame sizes, colours as `(r, g, b, a)` or `u32`, exact
  print formats, exact test names. The reviewer mechanically checks "pinned value in spec == value in
  code/tests". Specs that said "reasonable" always cost a review round.
- It **names every file** the phase may create and what lives in it — including test files, because the
  **400-line cap applies to test files too** (`crates/hf_mapgen/tests/fairness.rs` at 439 lines and
  `crates/hf_sim/tests/scenario.rs` at 426 lines each cost a whole round).
- It **states the demonstration**: a headless command with a `--demo <name>` scene, a fixed seed, fixed
  `--fixed-dt`, and a PNG to `docs/screenshots/phaseNN.png`:
  `xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo <name> --frames N --fixed-dt 50 --screenshot docs/screenshots/phaseNN.png`
  (capture must happen after drawing and *before* `next_frame().await` or macroquad hands back a black image;
  `get_screen_data()` flips the PNG upright).
- It **says who owns shared state** (e.g. who clears the `SimEvent` vec), because "everyone appends,
  nobody clears" caused a real bug (AI processed old events for ever).
- It **forbids** the recurring mistakes explicitly: hardcoding a number that exists in TOML, reading
  `def.range` instead of `unit_stat(...)`, `usize` in a `Serialize` struct, tests that `return` early when
  an asset is missing (a vacuous pass), tests that swallow `Err`.

---

## 3. What is in the build (by SPEC section)

**hf_core** (`Pos`=1/1000 tile, `EntityId{index,generation}`, `PlayerId` 0..7/255 nature, `DefId`, PCG32,
integer `isqrt`), **hf_data** (TOML loader/validator/data-hash, unit/building/tech/faction/node defs,
`scenario` schema, lang table, mod overlay `mods/<name>/data`), **hf_sim** (20 Hz fixed tick; entity store
with generations; `Command` set (move, attack-move, attack, gather, build, repair, patrol, guard, follow,
stop, stance, formation, garrison, town bell, train, cancel, research, rally, delete, deploy, market
buy/sell, tribute, diplomacy, resign, cheat); systems: production, research, movement/waypoints/
separation/stuck, path queue (A*, 8-dir, 10/14, octile, no corner cutting, 4000-node/tick budget, flow
fields ≥ 8 units), gather/drop-off/fields+auto-reseed/herding/hunting, construction/repair, combat (melee,
projectiles with travel time, accuracy, splash, leading after Trajectory), stances, auto-target priority,
elevation 125%/75%, formations, garrison+arrows+heal, town bell, siege, naval, transport, chaplain
heal/convert, relics, market price model, tribute tax, trade wagons/barges, diplomacy, vision (every 4
ticks; unexplored/explored/visible), 7 victory conditions, 5 game modes, score/statistics, triggers,
checksum (FNV-1a over postcard bytes), saves `.hfsave`, replays `.hfr`), **hf_mapgen** (seeded
integer generator, 8 maps × sizes 120–240, fairness test, `spawn_world`), **hf_ai** (`Game{world,ais}`,
think every 10 ticks staggered; economy balancer, data-driven build orders, scouting with fog-respecting
memory, attack/defence/counters, naval, walls, monument/relic reactions, resign; Novice…Brutal; only
Brutal gets a resource bonus; `ai_match`), **hf_net** + **hf_server** (u32-LE length + postcard frames,
8 MB cap, relay server, lockstep `NetSession` turn=4 ticks, input delay 2–6, checksums every 20 turns,
desync dump, drop → AI handover, catch-up, seat tokens for reconnect, spectators, LAN UDP 47801,
replay verify), **hf_client** (window + fixed 20 Hz accumulator + interpolation; iso renderer; camera
pan/zoom/clamp/edge gate; click/box/shift/double-click selection, control groups, subgroup cycling;
command grid 3×5 with hotkeys and tooltips; info panel; queue panel; chat; alerts; minimap with fog, pings
and click/drag jump; screens: menu, skirmish setup, lobby, pause, postgame, options, replays, load,
editor, campaign, tech tree; rebindable hotkeys; QoL: global queue, multi-building training, auto-reseed,
auto-scout, range outlines; editor painting/placing/triggers/test-play; campaign tutorial + 5 missions;
options: UI scale, colour-blind palette, volumes, fullscreen, FPS; mods), **hf_tools** (`gen_assets`,
`sim_bench`, `replay_verify`, `ai_match`).

**Playability polish (merged `1dce0b7`)**: the camera is clamped to the map with 20 % overscroll;
edge scrolling only acts while the pointer is inside the window; demos draw no fog (only `--demo fog`
does); minimap click/drag moves the camera; `H` centres on the player's Hall; a controls hint line in the
debug HUD (`WASD/arrows pan  wheel zoom  middle-drag pan  H home`).
**Phase 24 (in progress)**: `Play (Skirmish)` → `Start` builds a real skirmish instead of the 15-unit
sandbox: `hf_mapgen::generate` from the setup rows (map, size, opponents), `spawn_world`,
`systems::setup::apply_settings` + `apply_mode`, factions via `World::set_faction`, AI slots via
`hf_ai::Game::with_ais`, plus a `--skirmish` headless line and `tests/skirmish_start.rs`.

---

## 4. Evidence: per-phase result and review rounds

| phase | M | tests of the phase | review rounds | commit |
|---|---|---|---|---|
| 01 M0 setup | M0 | workspace, 9 crates, check scripts | 1 | `979332d` |
| 02 M1 core | M1 | Pos/ids/PCG32/store/World/checksum + determinism test | 1 | `1e225bc` |
| 03 M2 window/map | M2 | fixed 20 Hz clock, iso terrain, camera, minimap, PNG screenshot | 1 | `7d9b8e5` |
| 04 M3 data | M3 | TOML defs + validator + hash + gen_assets atlas/sounds | 1 | `ac5b61e` |
| 05 M4 pipeline | M4 | LocalSession, Game::step, spawning, selection, Move | 1 | `91cd688` |
| 06 M5 pathfinding | M5 | A*, budgeted queue, flow fields, separation, stuck, 100-unit choke | 2 | `c029843` |
| 07 M6 economy | M6 | nodes, gather/drop cycle, fields+reseed, hunt/herd, HUD totals | 2 | `138ba62` |
| 08 M7 building | M7 | placement ghost, construction/repair, queues, rally, pop | 2 | `544c465` |
| 09 M8 eras/techs | M8 | research + effects, era advance, command panel tooltips | 3 | `5262e4f` |
| 10 M9 combat | M9 | melee/damage/death, projectiles+accuracy, stances, elevation, alerts | 2 | `bb28a07` |
| 11 M10 vision | M10 | fog of war, minimap fog, pings | 1 | `5990643` |
| 12 M11 multiplayer | M11 | framing/protocol, relay + `hf_server`, NetSession, lobby, checksums, LAN | 1 | `5df5d85` |
| 13 M12 fortifications | M12 | walls/gates, towers/Keep, garrison/town bell, siege units | 2 | `31cdf3e` |
| 14 M13 naval | M13 | harbor, water pathing, fishing, transport, warships | 5 | `8548a27` |
| 15 M14 support | M14 | chaplains, relics, market, tribute, trade, diplomacy | 2 | `a748d15` |
| 16 M15 factions | M15 | 8 factions, bonus system from data, unique units/techs, `--demo factions` | 7 | `3758af8` |
| 17 M16 maps | M16 | generator core, fairness test, 8 map types | 3 | `be1ff79` |
| 18 M17 AI | M17 | economy/build orders/military/scout/naval/difficulty, `ai_match` | 5 | `9b7fb52` |
| 19 M18 victory/modes | M18 | 7 victory conditions, 5 modes, lobby options, score + postgame | 4 | `c370fb2` |
| 20 M19 controls | M19 | formations, patrol/guard/follow/waypoints, hotkey editor, QoL | 2 | `cfd8103` |
| 21 M20 persistence | M20 | save/load, replays + viewer, reconnect, spectators | 2 | `ada412d` |
| 22 M21 editor/campaign | M21 | editor painting/placing, triggers, test-play, tutorial, 5 missions | 7 | `9bdd0e3` |
| 23 M22 finish | M22 | options/accessibility, audio hooks, perf pass, packaging, README | 1 | `1219160` |

---

## 5. Problems encountered (and what they mean for the next specs)

### 5.1 Process / tooling incidents (not game bugs, but they cost hours)

1. **Model quota.** The harness model (`opencode-go`) hit its monthly limit twice (`429` then
   `GoUsageLimitError`); the alternative DeepSeek key in the harness was invalid (`401`). The pipeline was
   switched to the opencode CLI with `deepseek/deepseek-flash` for both implementer and reviewer, and
   transient errors (429, transport, "session destroyed") are now retried automatically.
2. **A stalled implementer session** (opencode: "Session interrupted: inactivity" after 2 h of silence —
   a hung sub-agent) wasted 2 h. The dispatcher now kills a build whose log has not grown for 30 min and
   resumes from the working tree.
3. **Verdict parsing.** One reviewer wrapped the verdict in backticks (`` `CHANGES REQUIRED` ``) and one
   fix-loop had an off-by-one ("gave up after 5 rounds" on an `APPROVE`). Both were fixed; a stale
   half-done phase was committed by hand.
4. **Scratch-directory pruning** deleted the review template overnight (files idle > 24 h) → the review
   crashed mid-run. Canonical copies of the pipeline files now live in a non-pruned directory.
5. **Play-test incident (real UX bug).** Playing the client on the desktop: edge scrolling without an
   "inside the window" gate panned the camera to the map corner on its own, and the fog of war made the
   corner black, so the game looked "stuck on a black screen". Fixed (camera clamp, edge gate, no fog in
   demos, minimap drag, `H`). **Lesson for the graphics specs: each phase should name the controls the
   player will actually exercise and the demo they exercise them in.**

### 5.2 Implementation findings that kept reappearing (write these into the next specs as rules)

1. **Hardcoded data in Rust.** `FISH_TRAP_FOOD = 700_000` beside `amount = 700` in `resources.toml`;
   `FACTION_NAMES: [&str; 8]` in the setup screen; unit/tuning costs read from the base `def.cost`
   instead of the modified cost (`unit_cost`). Fix, and the rule to repeat: *every number the data file
   already holds must be read from it, and the test must mutate the TOML and observe the change.*
2. **Stat modifier plumbing gaps.** `unit_stat(Stat::RangeTiles)` existed but `combat.rs` still read
   `def.range`; `unit_stat(ArmorPierce/ArmorMelee)` was ignored by damage; `from_key` (upgrade rows)
   built from `def.from` when the upgrade rows only had `line`. Rule: *name every call site that must go
   through the accessor*, and add a test per site.
3. **Fog leaks in the AI** (3 rounds): `near_tusker` over the whole map, `unit_on_footprint` counting
   invisible enemies, `enemy_seen` reset every think, build placement reading hidden units. Rule: *the
   AI may only read `is_visible/is_explored`; add one "fog spy" test per module.*
4. **Vacuous tests**: tests that `return` early when a scenario/asset file is missing; `scenario_roundtrip`
   returning the clone on serialization error; assertions on a prefix only; re-asserting a value the test
   just wrote. Rule: *missing asset = test failure; assert the whole value / exact string.*
5. **Files over 400 lines** — every phase that grew a module crossed the cap and lost a round
   (`world.rs` 481, `mods.rs` 404, `construct.rs` 403, `screens.rs` 413, `scout.rs` 408, two test files).
   Rule: *the spec should already split files it can predict (name the split), and say the cap applies to tests.*
6. **`usize` in serialized state** slipped into `BuildPlan.cursor`. Repeat the rule in every phase that adds
   a serializable struct (`hf_core/hf_sim/hf_mapgen/hf_ai` also forbid `f32/f64`, `HashMap`, `Instant`).
7. **Event ownership**: `World::step` appends to the `SimEvent` vec and never clears it; the AI processed
   the whole vec every step. Rule: *say who clears it.*
8. **Acceptance criteria that need a real run** (phase 18: "Standard reaches Era III and attacks; Hard beats
   Easy in most of 20 `ai_match` runs") were effective — the first implementation failed it and had to be
   repaired. Keep numeric Done-when clauses; also give the exact command (release build) to test them.
9. **Contract ambiguity**: the phase text said "a fireship deals 110 damage on contact" while the data
   table says attack 3 + 2 vs ship. When both appear, say which one is authoritative.
10. **Interrupted first builds** leave partial trees; the reviewer then finds "file does not exist" items.
    The follow-up fix spec must restate the missing contract verbatim (it worked, but costs a round).

---

## 6. Known gaps (honest list)

- **Phase 24 (skirmish wiring)** is being implemented now (spec written: `docs/specs/phase24_skirmish_wiring.md`).
  After it merges, `Play (Skirmish)` really builds a generated map with AI opponents and the victory settings.
- **Graphics are placeholders** — section 7.
- **No music** (24 SFX only; `Audio::play_music` hook exists).
- **Only `en.toml`**; all UI strings are data-driven but there is no second language.
- **No online services** (accounts / matchmaking / Elo were the SPEC's optional step 22.6 — skipped and
  recorded in `DECISIONS.md`).
- **No CI** (only `./check.sh` locally); **no Windows artifact** built (script exists).
- The tutorial/campaign text is short and English-only.

---

## 7. The graphics baseline today (file by file — what exists, what is placeholder)

**Assets**
- `assets/sprites/atlas.png` + `atlas.toml` — one atlas, loaded by `crates/hf_client/src/assets.rs`
  (`load_atlas`): a map `key -> (x, y, w, h)`. Keys today:
  `unit/<unit_key>/<anim>/<dir>/<frame>` with `anim ∈ {idle, move, attack, gather, die}`, `dir ∈ 0..7`,
  `frame ∈ 0..1` (2 frames per anim); frame size 32×48 (some units differ). 80 unit keys, 6,600 frames.
  `building/<building_key>/<variant>/<frame>` — 25 buildings, 75 frames (e.g. `building/hall/0/0`).
  All of it is written by `crates/hf_tools/src/bin/gen_assets/` (`art.rs` draws shapes and 5×7 letters
  from `font5x7.rs`; player colour is baked into the PNG at generation time — see
  `render/player_colour.rs` for the palettes).
- `assets/sounds/*.wav` — 24 synthesized one-shots (sword, arrow, siege, bell, build_done, alert_attack…),
  `audio.rs` loads them; `assets/music/` does not exist.
- `assets/lang/en.toml` — all UI strings (54 lines).

**Rendering (all in `crates/hf_client/src/render/`)** — floats are allowed here and only here:
- `terrain.rs` — every visible tile is **one flat-coloured diamond** (`iso::diamond_points`,
  `iso::terrain_color(Terrain)` → 8 hard-coded colours for grass/dirt/sand/snow/shallows/deep_water/road/
  cliff). Hover and selection are 1.5–2 px diamond outlines. Painter's order: ascending `x + y`, then `x`.
  The map has an `elevation` field (0..7) that is **not drawn** today.
- `entities.rs` — `draw_units(world, &UnitFrame)` picks the atlas frame from `anim/dir/frame`
  (dir from the unit's facing/velocity), `draw_texture_ex` with `WHITE` tint, plus a small green/red HP
  rectangle; `UnitFrame::advance(dt_ms)` drives the frame; interpolated positions between ticks.
- `objects.rs` — buildings (atlas frame by `variant`, construction stages = variant index), resource
  nodes (bushes/trees/gold/stone/goats/tusks…), relic, field, walls/gates.
- `fog.rs` — an opaque near-black diamond (0.02, 0.02, 0.03) for unexplored tiles, the same at 55 % alpha
  for explored tiles, nothing for visible tiles. `last_seen.rs` draws remembered buildings.
- `minimap.rs` — terrain colours as small squares + fog + ping dots + viewport rectangle; click/drag
  jumps the camera.
- `player_colour.rs` — the 8 player colours and the colour-blind palette.
- **There is no `effects.rs`** — no projectiles sprites, no hit sparks, no smoke/fire, no dust, no water
  animation, no shadows, no particles of any kind.

**UI (all in `crates/hf_client/src/ui/` and `src/screens/`)** — `draw_rectangle` + `draw_text` with
macroquad's default font; no panels/9-slice, no icons, no hover/pressed states beyond a fill colour change,
no cursor art, no transitions:
- `hud.rs` (top bar: resources + gatherer counts, pop, era, idle settlers; FPS/debug lines in `hud_debug.rs`),
  `command_panel.rs` + `command_panel_actions.rs` (3×5 grid of text buttons with hotkey letters),
  `queue_panel.rs` / `queue_draw.rs`, `tooltip.rs`, `alerts.rs`.
- `screens/{menu, setup, lobby, pause, postgame, options (+options_draw/panel), replays, load, editor,
  campaign, postgame}.rs` — every screen is rectangles + text on a dark background; `common.rs` holds
  the shared `fill_rect`, `draw_text_centered`, `point_in_rect`, colours `ACCENT/MUTED/PANEL`.

**How a screenshot proof is produced** (already used for 20 screenshots):
```
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo <name> --frames N --fixed-dt 50 \
    --screenshot docs/screenshots/phaseNN.png
```
(`--demo` list: terrain, empty, sprites, match, pathing, economy, build, tech, battle, fog, siege, naval,
support, factions, maps, postgame, qol, replay, editor, campaign, options.) Under llvmpipe a 1280×720 frame
draws in a few hundred ms, so `--frames 600 --fixed-dt 50` finishes in seconds.

---

## 8. The graphics work — concrete, detailed items (please turn these into closed contracts)

Below is what "make the graphics as good as possible" means in this codebase. Each bullet is written so
you can pin it in a spec (sizes, keys, files, a demo and a screenshot). Group them into phases as you see
fit (a suggested split is in §10).

### A. Art contract and asset pipeline
- Define the **tile grid and sprite grid** once: iso tile 64×32 px (unchanged), sprite base cell 64×96 px
  for infantry/cavalry (feet at the bottom-centre of the diamond), 96×96 for siege/ships, buildings on the
  building footprint × 64×32 (e.g. a 4×4 building is 256×128 px + 32 px overhang). State the anchor
  point (bottom-centre) so the renderer doesn't guess.
- **Palette**: give one 16–24 colour master palette as hex/rgba in the spec (plus the 8 player colours
  and the 8 colour-blind colours), and say "all generated art uses only these colours".
- **Atlas format v2**: keep `atlas.png` + `atlas.toml` (`key -> x,y,w,h`), but allow many frames per anim,
  add `shadow` and `selection` frames, add `ui/<name>` icons, `terrain/<type>/<variant>` variants,
  `terrain/water/<frame>`, `effect/<name>/<frame>`, `font/<glyph>` if you want a bitmap font. Pin the key
  grammar and the frame count per anim (e.g. idle 4, move 6, attack 4, gather 4, die 6 at 8 fps —
  choose the numbers).
- **Determinism**: `gen_assets` stays deterministic (seeded PCG32 only; identical bytes on every run;
  add a test that hashes the generated atlas and compares with a pinned hash), and the SPEC §10 rule stays:
  replacing a PNG/sound file needs no code change.
- **No new crates without asking**: `macroquad` 0.4.16 + `image`-free workspace today; `gen_assets` writes
  PNG by itself. If a real font/icon is embedded, it must be OFL/public-domain, committed with its licence
  file, and embedded (no runtime download) — that is the owner's standing rule.

### B. Terrain
- Textured tiles with 4–8 deterministic variants per terrain type (variant chosen by a hash of (x, y) —
  pure function, no RNG state), soft edges/transitions between terrain types (at least a 2×2 edge
  autotile or a blend band), dithering to avoid a checkerboard look.
- **Elevation**: draw elevation steps as cliff faces (2:1 iso faces, a lighter top strip + shadow on the
  lower side) and a per-level brightness step; the map already stores 0..7.
- **Roads** as a drawn strip on top of the ground; **water** with 2–4 animation frames (shimmer/ripple
  driven by `--fixed-dt`-able time), shoreline foam on shallows; **cliffs** as rock texture, not a colour.
- Tile hover/selection: a clean 2-px outline with corner ticks and a soft glow, drawn above sprites.

### C. Units
- New sprite set: 8 directions × (idle 4, move 6, attack 4, gather 4, die 6) frames at the chosen sizes;
  proper pixel-art silhouettes per unit class (infantry, archer, cavalry, siege, ship, chaplain, wagon);
  **team colour applied by a palette index** (so one sprite sheet serves 8 players and the colour-blind
  palette switches without regenerating). Keep `player_colour.rs` as the single source.
- A soft **ellipse shadow** under every unit/building (drawn first), a selection ring/diamond on the ground,
  a compact HP bar only when damaged or selected, carried-resource and stance markers, a formation spacing
  cue. Death: play the `die` animation then remove (a tiny client-side "corpse fade" is fine — renderer
  only), siege deploy/idle poses, ship wakes (2-frame wake), ambulation bob for cavalry.
- Projectiles: arrow/bolt/boulder/bullet sprites with a trail; **effects layer**: hit spark, splash radius
  ring, smoke puff (boulder), fire (fireship, powder raft), water splash, dust (buildings finishing),
  debris (building destroyed), heal glow (chaplain), conversion beam. Pin lifetimes in ticks and a cap on
  concurrent effects (e.g. 128) — a client-only `render/effects.rs` with a ring buffer.

### D. Buildings and the ground
- Building sprites with **4 construction stages** (scaffold → frame → roof → done) drawn from the atlas by
  variant (the atlas already has `building/<key>/<variant>/<frame>`); damage states (smoke at < 50 % HP,
  fire at < 20 %), rubble on death, garrison flag/arrow slits, production progress bar under the sprite,
  rally-point flag.
- Fields: 4 growth stages; resource nodes: trees (2 variants), bushes, gold/stone sparkle, fish ripples,
  relic glow, herd animals (2-frame idle).
- Walls/gates: connection-aware tiles (straight/corner/T/cross, open/closed gate frames).

### E. Fog of war and minimap
- Soft fog: three states with a bevel between them (a 4×4 block or per-tile alpha with an edge pass),
  explored = 55 % dim + desaturation, a slight animated "cloud" drift is optional; last-seen buildings
  drawn dimmed. Same rule for the minimap (dark unexplored, grey explored, full colour visible,
  a pulse ring for pings, clamped viewport rectangle with a drag handle).

### F. HUD and command panel
- A real **icon set** for the 4 resources, pop, era, 25 buildings and 55 units and ~30 commands (attack-move,
  stop, stance ×4, formation ×4, build/repair/garrison/bell, market buttons, era advance, etc.):
  `ui/icon/<name>` keys, 24×24 or 32×32, one accent colour each.
- 9-slice panels for: top resource bar, selection panel (name, HP bar, stats), queue panel (portrait +
  progress bar, click to cancel), tooltip box (title, cost line with per-resource icons and red when
  unaffordable, description), the 3×5 command grid (icon + hotkey letter + cooldown/disabled state),
  chat box, alert banners. Pin sizes and paddings, hover/pressed/disabled colours.
- Keep the existing hit-test rectangles working (the pointer blocker `panel_pointer_blocked` must use the
  same geometry as the drawing — say so).

### G. Menus, screens and motion
- Menu background: a drawn title scene (procedural sky gradient + silhouettes, or a generated
  illustration), the Hearthfall wordmark, buttons with hover/press states and keyboard focus.
- Setup, lobby, pause, postgame (score table + timeline graph), options, replays, load, campaign map
  (5 mission nodes + tutorial, unlocked/locked), editor toolbar/palette icons. 150–250 ms screen
  fade/slide transitions; a mouse cursor (arrow + 4 iso cursors: move, attack, gather, build) if possible
  via `set_mouse_cursor` or a drawn cursor.
- One bitmap font (or keep macroquad's default but define sizes/plate colour) — pick one and pin the
  sizes: 12/16/20/28 px.

### H. Audio (same pass or its own phase)
- Music: 2–3 loops (menu, game, tension) as generated WAV (synthesized chords/tempo) or silent hooks if
  files are absent; ambient loops (wind, sea), more SFX (unit acknowledgement per class, building
  place/complete/destroy, bell, market, gate, ship wake) — all still file-replaceable.

### I. Performance and regression discipline
- 60 FPS at 1080p with 1,600 units is the target. Pin a measurement: e.g. the `--demo` runs report
  `frames, avg draw ms` on stderr, or a `--bench-render` mode; batch by atlas (few `draw_texture_ex` calls),
  cull by visible tiles (already done), avoid per-frame allocations, cap particle counts.
- Every phase must keep the determinism rules untouched (`hf_client` may use floats; the sim crates may
  not), keep all existing 941 tests green, and keep files under 400 lines.
- A "visual regression" artifact per phase: `docs/screenshots/phaseNN_*.png` at 1280×720 for the demos the
  phase touches, and for UI phases a 1920×1080 shot plus a 544×760 (phone-ish) narrow shot if a screen is
  responsive-by-rectangle.

---

## 9. What the next instructions should look like (please reuse this exact contract format)

For every graphics phase, a file `docs/specs/phaseNN_gX_<slug>.md` with:

1. **Scope** — 1–3 sentences, what changes for the player.
2. **Files** — exact paths to add/edit (new modules, e.g. `render/effects.rs`, `render/shadow.rs`,
   `ui/icons.rs`, `gen_assets/art_terrain.rs`), and the 400-line cap note. Say which existing public
   items may change and which must stay (`Atlas::frame(key) -> Option<Frame>`, `draw_world` signature if
   a phase needs a new parameter — name it).
3. **Pinned contract** — key grammar, frame sizes, counts, fps, palette numbers, draw order (shadows →
   terrain → decals → objects sorted by screen y → units → projectiles/effects → fog → UI), exact new
   struct/function signatures, exact constants.
4. **Tests** — names and what each proves (atlas frame counts and sizes, `gen_assets` hash stability,
   `key` grammar parse, effects ring-buffer cap, palette lookup, `clamp` math if touched), plus a test
   that the generated PNG is not blank (mean colour over a region).
5. **Demonstration** — the exact headless command(s) with `--demo <name> --frames N --fixed-dt 50
   --screenshot docs/screenshots/phaseNN.png`; name the demo scene and what the screenshot must show.
6. **Done when** — a short numbered list (e.g. "terrain demo screenshot shows textured tiles, cliffs,
   water frames; `gen_assets` determinism test passes; 941+ tests green; clippy clean").
7. **Forbidden** — new crates, dependency changes, weakening tests, floats outside `hf_client`,
   hardcoded numbers that belong in data.

Keep one phase per reviewable unit: in this build a phase that touched ≤ ~10 files and had ≤ ~800 lines
of new code passed review in 1–2 rounds; anything bigger took 4–7.

---

## 10. Suggested next phase list (adjust freely; please write the ones you agree with)

| # | slug | what it pins | proof |
|---|---|---|---|
| 24 | `phase24_skirmish_wiring.md` (already written, in progress) | skirmish start wiring | `--skirmish` line + tests |
| 25 | **G1 art contract + asset pipeline** | palette, grid, atlas v2 key grammar, frame counts/fps, `gen_assets` v2 deterministic + hash test, loader change | `--demo sprites` shot, hash test |
| 26 | **G2 terrain v2** | textured tiles with variants, transitions, elevation cliffs, roads, worked edges | `--demo terrain` |
| 27 | **G3 water & ambient** | animated water/shoreline, weather/ambient overlay, decorative props | `--demo maps` |
| 28 | **G4 units** | new 8-dir sprite set, team colour via palette, shadow, selection, HP bars, die anim | `--demo battle` |
| 29 | **G5 buildings & construction** | stages, damage states, rubble, flags, progress bars, walls/gates auto-tiling | `--demo build` |
| 30 | **G6 projectiles & effects** | `render/effects.rs`, trails, sparks, smoke, fire, splash, heal, cap, lifetimes | `--demo siege` |
| 31 | **G7 fog & minimap** | soft fog, explored dim/desat, minimap art, ping pulse, drag handle | `--demo fog` |
| 32 | **G8 HUD & command panel** | icon set, 9-slice panels, tooltip, queue, resource bar, states | `--demo economy` + `--demo qol` |
| 33 | **G9 screens & motion** | menu art, campaign map, postgame chart, transitions, cursor, font sizes | `--demo postgame`, menu screenshot |
| 34 | **G10 audio pass** | music loops, ambience, more SFX (file-replaceable, generated) | `--demo options` |
| 35 | **G11 perf & visual regression** | render bench line, batching budget, final 1080p pass, all screenshots refresh | bench output + screenshots |

You may renumber or merge these; the only hard requirements are the contract format of §9 and the rules
of §7–§9 (no new crates, determinism untouched, files < 400 lines, 941 tests stay green, every phase ends
with a headless screenshot we can inspect).

---

## Appendix A — commands

```
./check.sh                                   # fmt + clippy -D warnings + cargo test --workspace
cargo run -q -p hf_tools --bin gen_assets -- --out assets      # regenerate atlas + sounds (deterministic)
cargo run --release -q -p hf_tools --bin sim_bench -- --players 8 --units 1600 --ticks 500
cargo run --release -q -p hf_tools --bin ai_match -- --help
cargo run --release -q -p hf_tools --bin replay_verify -- <replay.hfr>
cargo run -q -p hf_client -- --demo <name> [--frames N] [--fixed-dt 50] [--screenshot out.png] [--size WxH]
cargo run -q -p hf_client                       # main menu
cargo run -q -p hf_server                       # headless relay
```

## Appendix B — where to look

`docs/SPEC.md` (your contract) · `docs/RULES.md` (standing rules the reviewer enforces) ·
`docs/specs/phaseNN_*.md` (24 closed contracts + 41 fix specs) · `docs/DECISIONS.md` (choices and
deviations, newest last) · `docs/PHASES.md` (phase table with hashes) · `docs/PROTOCOL.md` ·
`README.md` · `docs/RUNNING.md` · `assets/` (data, atlas, sounds, scenarios, lang) · `docs/screenshots/`.
