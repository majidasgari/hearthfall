# Instruction for the next SPEC phases (graphics + production readiness)

You are the author of `docs/SPEC.md` for **Hearthfall** (`github.com/majidasgari/hearthfall`, public, branch
`main`). All 23 task groups of SPEC §12 (M0–M22) have been implemented, reviewed and pushed; the build is
green (941 tests, clippy `-D warnings` clean) and every system of the SPEC exists in code. The one thing
that is still placeholder-quality is the presentation: sprites, tiles, effects, UI and sound are
deterministic placeholders, and a few product-level pieces are missing.

**Read first:** the build report — https://github.com/majidasgari/hearthfall/blob/main/docs/REPORT_FOR_NEXT_SPEC.md
(it contains the final numbers, the per-phase review history, the problems hit, the exact file-by-file
state of the renderer and assets, a detailed list of graphics work items, and the contract format that
worked). Then `docs/REPORT_FOR_NEXT_SPEC.md` §7–§9, `docs/RULES.md`, `docs/specs/phase13_m12_fortifications.md`
and `docs/specs/phase22_m21_editor_campaign.md` as examples of the contract style.

## Your task

Write the **next numbered phase instructions**, starting at `docs/specs/phase25_*.md` (phase 24, skirmish
wiring, is already written: `docs/specs/phase24_skirmish_wiring.md`). The phases must:

1. **replace every placeholder visual and audio asset with production-quality art**, and
2. **make the app ready for production** (packaging, robustness, docs, performance, no placeholder feel).

Write them as **closed contracts** in `docs/specs/phaseNN_gX_<slug>.md`, in the same format as the phase
specs that already exist (this format is what the pipeline executes and the reviewer enforces):

1. **Scope** — what changes for the player, in 1–3 sentences.
2. **Files** — exact paths to add/modify, what lives where; the 400-line cap applies to tests too; say
   which existing public items may change and which must stay (e.g. `Atlas::frame(key) -> Option<Frame>`,
   `draw_world(...)` signature).
3. **Pinned contract** — exact atlas key grammar, frame sizes (px), frame counts per animation, animation
   fps, palette entries (hex or `(r,g,b,a)`), draw order (shadows → terrain → decals → objects sorted by
   screen y → units → projectiles/effects → fog → UI), exact new struct/function signatures and constants.
   Pin every number; "reasonable" costs a review round.
4. **Tests** — names and what each proves (see "Tests" below).
5. **Demonstration** — the exact headless command with `--demo <name> --frames N --fixed-dt 50
   --screenshot docs/screenshots/phaseNN.png`; name the demo scene and what the screenshot must show.
6. **Done when** — a short numbered list.
7. **Forbidden** — new crates, dependency changes, weakening tests, floats outside `hf_client`, hardcoded
   numbers that belong in `assets/data/*.toml`.

One phase = one reviewable unit (in this build a phase touching ≤ ~10 files / ≤ ~800 new lines passed
review in 1–2 rounds; anything bigger took 4–7). Files must stay under 400 lines.

## What the next phases must include (all of it — nothing below may be dropped)

### A. Art contract and asset pipeline (first phase)
- A master palette (16–24 colours, as hex/rgba), the 8 player colours and the 8 colour-blind colours, and
  the rule that generated art uses only those colours.
- Sprite grid and anchors: iso tile 64×32 px (unchanged), unit sprite cells (e.g. infantry/cavalry 64×96,
  siege/ships 96×96 rows), building canvases sized from the footprint (e.g. a 4×4 building = 256×128 px
  plus 32 px overhang), feet/building anchor at the bottom-centre of the diamond.
- **Atlas v2** key grammar: keep `atlas.png` + `atlas.toml` (`key -> x,y,w,h`), add
  `terrain/<type>/<variant>`, `terrain/water/<frame>`, `terrain/edge/<type>/<mask>`,
  `unit/<key>/<anim>/<dir>/<frame>`, `building/<key>/<stage>/<variant>`, `node/<key>/<variant>/<frame>`,
  `effect/<name>/<frame>`, `ui/icon/<name>`, `ui/panel/<name>`, `cursor/<name>`, and (if a bitmap font is
  chosen) `font/<glyph>`; pin frame counts per anim and fps (e.g. idle 4, move 6, attack 4, gather 4,
  die 6 at 8 fps) and the packer's padding rule (≥ 1 px bleed) and max atlas size.
- `gen_assets` v2 stays **deterministic** (seeded PCG32 only, identical bytes per run) with a pinned hash
  test, and keeps the SPEC §10 rule: replacing a PNG/sound file needs no code change.
- Any embedded font/icon must be OFL/public-domain, committed with its licence file, and embedded (no
  runtime download). No new crates; if one is unavoidable, state it explicitly as a question in the spec.

### B. Terrain
- Textured tiles with 4–8 deterministic variants per terrain type (variant from a hash of (x,y), no RNG
  state), soft transitions/edges between terrain types (an autotile mask or blend band), no checkerboard.
- Elevation 0–7 drawn: cliff faces (2:1 iso faces, lit top strip, shadow on the lower side) and a
  per-level brightness step; the map already stores elevation.
- Roads as a drawn strip, cliffs as rock texture, shorelines with foam on shallows.
- Hover/selection outline upgraded (2 px outline with corner ticks and a soft glow), drawn above sprites.

### C. Water and ambience
- Animated water: 2–4 frames driven by client time (works with `--fixed-dt`), shoreline foam, fish ripples.
- Decorative props (rocks, flowers, stumps) placed deterministically from the map seed without affecting
  passability; optional light cloud/weather overlay.

### D. Units
- New 8-direction sprite set per unit class (infantry, archer, cavalry, siege engine, ship, chaplain,
  wagon) with the pinned frame counts and fps; **team colour applied through a palette index** so one
  sheet serves all 8 players and the colour-blind palette switches without regenerating.
- Soft ellipse shadow under every unit and building (drawn before terrain objects), ground selection
  ring/diamond, HP bar only when damaged/selected, carried-resource marker, stance marker, formation
  spacing cue, 2-frame ship wake, deploy/idle poses for siege and ships.

### E. Buildings and construction
- Building sprites with **4 construction stages** drawn from the atlas stage key, damage states (smoke
  < 50 % HP, fire < 20 %), rubble on death, garrison flag / arrow slits, production progress bar under the
  sprite, rally flag; fields with 4 growth stages; trees/bushes/gold/stone/relic/herd animals with
  2-frame idle or sparkle; walls and gates connection-aware (straight/corner/T/cross, gate open/closed).

### F. Projectiles and effects
- A new client-only `render/effects.rs`: arrow/bolt/boulder/bullet sprites with trails; hit sparks, splash
  radius ring, smoke puff, fire, water splash, dust on completion, debris on destruction, heal glow,
  conversion beam. Pin lifetimes in ticks, a concurrency cap (e.g. 128) and a ring buffer; determinism
  unaffected (renderer only).

### G. Fog of war and minimap
- Soft fog: three states with a bevel between them (per-tile alpha with an edge pass), explored = dim +
  desaturated, animated cloud drift optional; last-seen buildings dimmed; minimap: dark unexplored, grey
  explored, full colour visible, ping pulse ring, viewport rectangle with a drag handle.

### H. HUD and command panel
- A real **icon set** for the 4 resources, population, era, 25 buildings, 55 units and ~30 commands
  (attack-move, stop, stances ×4, formations ×4, build/repair/garrison/bell, market, era advance …) as
  `ui/icon/<name>` at 24×24 or 32×32 with one accent colour each.
- 9-slice panels (pinned sizes/paddings/hover/pressed/disabled colours) for: top resource bar, selection
  panel (name, HP bar, stats), queue panel (portrait + progress, click to cancel), tooltip (title, cost
  line with icons and red when unaffordable, description), the 3×5 command grid (icon + hotkey letter +
  disabled state), chat box, alert banners. The drawing geometry and the hit-test rectangles
  (`panel_pointer_blocked`) must use the same helper.
- One font decision (macroquad default or an embedded bitmap font) with pinned sizes 12/16/20/28 px.

### I. Screens and motion
- Main menu art (drawn title scene + wordmark + hover/press/focus states), setup, lobby, pause, postgame
  (score table + timeline graph), options, replays, load, campaign map (5 mission nodes + tutorial,
  locked/unlocked), editor toolbar and palette; 150–250 ms screen fade/slide transitions; a cursor set
  (arrow + 4 iso cursors: move, attack, gather, build).

### J. Audio
- Music loops (menu, game, tension) and ambience (wind, sea), more SFX (unit acknowledgements, building
  place/complete/destroy, bell, market, gate, ship wake) — all generated or shipped, all file-replaceable,
  volumes wired into the existing Options screen.

### K. Performance and visual regression
- 60 FPS at 1080p with 1,600 units: pin a measurement (render bench line on stderr or a `--bench-render`
  flag), a draw-call/batch budget, culling by visible tiles, no per-frame allocations, particle caps.
- Every phase produces its own 1280×720 proof screenshots (plus a 1920×1080 UI shot and a 544×760 narrow
  shot for responsive-by-rectangle screens).

### L. Production readiness (the last one or two phases)
- **Packaging**: real release artifacts for **Linux and Windows** (the `packaging/package.sh` and
  `package.ps1` scripts exist; produce and verify a runnable bundle for each, with the assets folder
  beside the binary, a desktop entry `.desktop` + icon for Linux, version string, `--version` flag), and
  a `dist/` check that the bundled build launches and passes a smoke run.
- **Startup robustness**: clear on-screen error if the assets folder or a required file is missing or a
  save/replay is corrupt (no panics, no silent black screen); `unwrap`-free IO on the client.
- **Settings and compatibility**: options persist to a file, UI-scale and colour-blind settings apply
  everywhere, save-file version check with a clear message, replay version check.
- **Docs**: README/RUNNING updated with the final controls, art pipeline (how to replace assets), build
  and packaging instructions, and a licence/asset-provenance section.
- **CI**: a GitHub Actions workflow that runs `./check.sh`, builds release, runs `sim_bench` and
  `ai_match` smoke, and uploads the artifacts (if you want this, pin the workflow file and its steps).
- **Final acceptance pass**: all 23+ phases' features exercised in one headless smoke script
  (`hf_tools` bin or a shell script: gen_assets determinism, sim_bench target, ai_match acceptance,
  replay_verify, skirmish start line, campaign mission smoke runs), a full screenshot set refresh, and a
  final `docs/` report.

## Tests every phase must include

- Unit/integration tests with **names and what each proves**, never vacuous: a missing asset file must
  fail the test (no `if !path.exists() { return; }`), no swallowing of `Err`, exact string/value asserts.
- **Asset tests**: atlas key grammar parses, frame counts and frame sizes match the pinned numbers,
  `gen_assets` output hash equals a pinned hash (determinism), every `ui/icon/<name>` that the HUD
  references exists.
- **Pixel tests** where possible: render a frame headless, read `get_screen_data()` (capture after the
  draw and before `next_frame().await`, `export_png` flips it), assert the mean colour / variance of a
  region so a black or empty frame fails the test.
- **Effects tests**: ring-buffer cap, lifetimes in ticks, no leak after a battle (an effect test that runs
  N ticks and asserts the queue empties).
- **Regression**: the 941 existing tests stay green, the determinism test stays, no floats in
  `hf_core/hf_sim/hf_mapgen/hf_ai`, no `HashMap`/`Instant`/`usize` in serialized state, clippy `-D warnings`,
  files under 400 lines.
- **Performance test**: the render bench prints its numbers; the phase's Done-when names the threshold.

## Deliverables of this writing task

1. The ordered list of new phase spec files `docs/specs/phase25_*.md …`, each in the 7-section contract
   format above, covering A–L (you may merge or renumber, but nothing may be dropped).
2. A short `docs/PHASES.md`-style table row per new phase (number, title, spec path, what to verify).
3. For each phase, the exact headless screenshot command(s) and the `Done when` list.
