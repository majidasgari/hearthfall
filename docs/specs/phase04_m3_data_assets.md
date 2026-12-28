# Phase 04 — M3 Data (tasks 3.1, 3.2)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, and SPEC
sections 4.2 (units of measure), 5.2–5.4 (the data tables), 5.10 (terrain) and 10 (assets).** Applies to
every message of this session. No git commit/push.

## Scope

- 3.1 TOML definitions for units and buildings, loader, validator with clear errors.
- 3.2 `gen_assets` placeholders and atlas loading.

## Step 0 — parent does this first (before spawning children)

`Resource` must live in `hf_core` (hf_data sits below hf_sim and needs it):

- New file `crates/hf_core/src/resource.rs`:
  ```rust
  #[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
  pub enum Resource { Food, Timber, Gold, Stone }
  impl Resource {
      pub const ALL: [Resource; 4];
      pub const fn index(self) -> usize;              // Food 0, Timber 1, Gold 2, Stone 3
      pub const fn key(self) -> &'static str;         // "food", "timber", "gold", "stone"
      pub fn from_key(k: &str) -> Option<Resource>;
  }
  ```
  Export it from `hf_core/src/lib.rs`.
- `crates/hf_sim/src/command.rs`: delete the local `enum Resource` and write `pub use hf_core::Resource;`
  instead (same name, same variants, same order, so nothing else changes). `./check.sh` must stay green.

## Parallel split with subagents

Round 1 — spawn all three in one batch:

| child | owns (only these files) |
|---|---|
| `units-toml` | `assets/data/units.toml` |
| `buildings-toml` | `assets/data/buildings.toml` |
| `defs` | `crates/hf_data/Cargo.toml`, `crates/hf_data/src/{lib,defs_unit,defs_building,load,validate,hash}.rs` |

Round 2 — after round 1 is finished and `hf_data::load_default()` is green, spawn both in one batch:

| child | owns (only these files) |
|---|---|
| `genassets` | `crates/hf_tools/Cargo.toml`, `crates/hf_tools/src/bin/gen_assets.rs`, `crates/hf_tools/src/font5x7.rs` |
| `atlas` | `crates/hf_client/src/assets.rs` |

Parent (you): step 0, the `--demo sprites` glue in `hf_client/src/{main,app}.rs`, `docs/DECISIONS.md`,
`PROGRESS.md`, the final `./check.sh`, and the atlas/data spot checks. When validation reports an error in
`units.toml` or `buildings.toml`, send the exact error to the child that owns that file
(`send_message`) rather than editing it yourself.

## 3.1 Closed contract

### TOML files

`assets/data/units.toml` — one `[[unit]]` table per row of SPEC §5.4, **including every `↳` row as its own
unit**. Blank cells in a `↳` row inherit that column from the previous unit of the same line. Keys below
are exact; unknown keys must be rejected by the loader (`deny_unknown_fields`).

```toml
[[unit]]
id = "settler"           # snake_case, unique, [a-z0-9_]+
name = "Settler"
era = 1                  # 1..=4
from = "hall"            # building id that trains it; omit for upgrade-only (↳) rows
cost = { food = 50 }     # whole resource units; any subset of food/timber/gold/stone
train_s = 22             # seconds (omit for upgrade rows)
hp = 30
attack = 3
armor_melee = 0
armor_pierce = 0
range = 0                # tiles, 0 = melee
min_range = 0
reload_ms = 2000
speed = 900              # position units per second, multiple of 20
line = "settler"         # upgrade line id; equals the base unit's id for every unit in the line
upgrades_to = ""         # next unit in the line; omit/"" for the last one
tags = ["civilian"]      # vocabulary: infantry archer cavalry siege ship cleric civilian spear mounted monarch building
bonuses = [{ against = "mounted", amount = 12 }]
special = ["gather", "build", "repair"]
sight = 5                # tiles
accuracy = 1000          # permille (default 1000)
carry = 10               # default 10
```

Unit ids (in the order of SPEC §5.4): `settler, levy, footman, swordguard, warden, spear_levy, pikeman,
halberd_guard, bowman, marksman, sharpshot, javelineer, veteran_javelineer, horsebow, gunner, outrider,
lancer, vanguard_lancer, knight, paragon, dune_rider, war_beast, chaplain, trade_wagon, ram,
boulder_engine, bolt_thrower, great_sling, bombard, fishing_skiff, ferry, trade_barge, war_galley,
dromond, galleass, fireship, powder_raft, gun_carrack` — **38 units**.

Upgrade chains (`line` → `upgrades_to`): `levy → footman → swordguard → warden`; `spear_levy → pikeman →
halberd_guard`; `bowman → marksman → sharpshot`; `javelineer → veteran_javelineer`; `outrider → lancer →
vanguard_lancer`; `knight → paragon`; `war_galley → dromond → galleass`. `line` equals the chain's first
id for all of them. Cost of a `↳` row is the upgrade research cost (no `from`, no `train_s`).

Decisions to record in `docs/DECISIONS.md`: War Galley's "upgrades in III, IV" rows have no names in the
SPEC, so add `dromond` (III: cost 160T 60G, hp 160, attack 8, armor 0/7, range 6, reload 3000, speed
1400) and `galleass` (IV: cost 250T 120G, hp 200, attack 11, armor 1/8, range 7, reload 3000, speed 1400).

Tags per unit (`tags`):
- `settler` → civilian; `trade_wagon` → civilian; `chaplain` → cleric;
- `levy, footman, swordguard, warden` → infantry;
- `spear_levy, pikeman, halberd_guard` → infantry + spear (bonuses: +12 / +18 / +28 vs `mounted`);
- `bowman, marksman, sharpshot` → archer (+3 vs `spear`); `javelineer, veteran_javelineer` → archer
  (+4 / +5 vs `archer`);
- `horsebow` → archer + cavalry + mounted; `gunner` → archer (+8 vs `infantry`, accuracy 700);
- `outrider, lancer, vanguard_lancer, knight, paragon` → cavalry + mounted;
- `outrider` bonus +8 vs `cleric`, special `["auto_scout"]`, sight 8;
- `dune_rider` → cavalry + mounted, bonus +12 vs `mounted`;
- `war_beast` → cavalry, special `["splash"]`;
- `ram` → siege, bonus +120 vs `building`, special `["carry_infantry"]`, armor_melee -3, armor_pierce 150;
- `boulder_engine` → siege, special `["splash_area", "friendly_fire"]`;
- `bolt_thrower` → siege, special `["pierce_line"]`;
- `great_sling` → siege, bonus +170 vs `building`, special `["deploy"]`;
- `bombard` → siege, bonus +180 vs `building`;
- `fishing_skiff` → ship, special `["fishing", "build_trap"]`; `ferry` → ship, special `["transport"]`;
  `trade_barge` → ship, special `["trade"]`; `fireship` → ship, bonus +2 vs `ship`;
  `powder_raft` → ship, special `["self_destruct"]` (reload_ms 0);
  `gun_carrack` → ship, bonus +150 vs `building`; `war_galley/dromond/galleass` → ship;
- `settler` special `["gather", "build", "repair"]`; `chaplain` special `["heal", "convert",
  "carry_relic"]` (attack 0, reload_ms 0, range 8, speed 700, hp 35).

Sight (tiles): every unit 5, except `chaplain` 7, all ships 6, all siege 6, `outrider` 8. `reload_ms` 0
allowed only when `attack == 0` or `special` contains `self_destruct`. `accuracy` 1000 except `gunner`
700. `min_range` only where SPEC writes `(min N)`; `range` 0 for melee.

`assets/data/buildings.toml` — one `[[building]]` per row of SPEC §5.3:

```toml
[[building]]
id = "hall"
name = "Hall"
era = 1
cost = { timber = 300, stone = 120 }
build_s = 140
hp = 2400
w = 4                    # footprint in tiles
h = 4
trains = ["settler"]     # unit ids; omit unless the building trains units
dropoff = ["food", "timber", "gold", "stone"]   # subset; omit if none
pop = 5                  # omit/0 if none
garrison = 15            # omit/0 if none
attack = 0
range = 0
reload_ms = 0            # required > 0 when attack > 0
sight = 8
needs = []               # building ids that must exist first
special = ["era_advance", "town_bell"]
```

25 buildings: `hall, cottage, granary, sawpit, quarry_post, field, harbor, barracks, outpost, palisade,
timber_gate, archery_yard, stables, forge, market, watchtower, stone_wall, stone_gate, fish_trap,
engine_works, abbey, academy, keep, bombard_tower, great_monument`.
`trains`: hall → ["settler"]. Every other building trains nothing (units trained at Hall/Barracks/Archery
Yard/Stables/Forge? no: see the "From" column of §5.4 — `spear_levy` is from `barracks`; `bowman`,
`javelineer`, `horsebow`, `gunner` from `archery_yard`; `outrider`, `lancer`? (`lancer` is an upgrade row,
no `from`), `knight`, `dune_rider`, `war_beast` from `stables`; `chaplain` from `abbey`; `trade_wagon`
from `market`; `ram`, `boulder_engine`, `bolt_thrower`, `bombard` from `engine_works`; `great_sling` from
`keep`; the five ships + `fishing_skiff`/`ferry`/`trade_barge`/`war_galley`/`fireship`/`powder_raft`/
`gun_carrack` from `harbor`).
`needs`: `archery_yard` → ["barracks"], `stables` → ["barracks"], `engine_works` → ["forge"]; none else.
`special`: `hall` ["era_advance", "town_bell"]; `field` ["walkable_food"]; `harbor` ["shore_only"];
`palisade`, `stone_wall` ["wall"]; `timber_gate`, `stone_gate` ["gate"]; `fish_trap` ["water",
"food_source"]; `abbey` ["relic_dropoff"]; `market` ["market"]; `keep` ["unique_unit"]; `bombard_tower`
["needs_tech"]; `great_monument` ["victory"]; others [].
Tower/Keep attack: `watchtower` attack 5 range 8 reload_ms 2000 (garrison 5); `keep` attack 11 range 8
reload_ms 2000 (garrison 20, pop 20); `bombard_tower` attack 100 range 8 reload_ms 3400. `pop`: hall 5,
cottage 5, keep 20. `garrison`: hall 15, watchtower 5, keep 20. `dropoff`: hall all four, granary
["food"], sawpit ["timber"], quarry_post ["gold", "stone"], abbey ["food"]? no — abbey is a relic
drop-off, leave dropoff empty.
Sight (tiles): hall 8, cottage 4, granary 5, sawpit 5, quarry_post 5, field 3, harbor 8, barracks 6,
outpost 8, palisade 2, timber_gate 2, archery_yard 6, stables 6, forge 5, market 6, watchtower 9,
stone_wall 2, stone_gate 2, fish_trap 2, engine_works 5, abbey 6, academy 7, keep 9, bombard_tower 9,
great_monument 10.

### `hf_data` crate

Dependencies: `hf_core = { path = "../hf_core" }`, `serde = { workspace = true }`, `postcard = { workspace = true }`,
`toml = { workspace = true }`.

```rust
// defs_unit.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cost { pub food: i64, pub timber: i64, pub gold: i64, pub stone: i64 } // THOUSANDTHS after load
impl Cost { pub fn get(&self, r: Resource) -> i64; pub fn is_zero(&self) -> bool; }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bonus { pub against: String, pub amount: i32 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitDef {
    pub def_id: DefId,              // index into GameData::defs, set by the loader
    pub key: String, pub name: String, pub era: u8,
    pub from: Option<DefId>,        // building that trains it, None for upgrade-only rows
    pub cost: Cost,
    pub train_ticks: u32,           // train_s * 20 (0 for upgrade rows)
    pub hp: i32, pub attack: i32, pub armor_melee: i32, pub armor_pierce: i32,
    pub range: u8, pub min_range: u8, pub reload_ticks: u32,   // reload_ms / 50
    pub speed: i32,                 // position units per second (unchanged)
    pub line: String, pub upgrades_to: Option<DefId>,
    pub tags: Vec<String>, pub bonuses: Vec<Bonus>, pub special: Vec<String>,
    pub sight: u8, pub accuracy_permille: u16, pub carry: u16,
}

// defs_building.rs  (same derives)
pub struct BuildingDef {
    pub def_id: DefId, pub key: String, pub name: String, pub era: u8,
    pub cost: Cost, pub build_ticks: u32, pub hp: i32, pub w: u8, pub h: u8,
    pub trains: Vec<DefId>, pub dropoff: Vec<Resource>, pub pop: u16, pub garrison: u16,
    pub attack: i32, pub range: u8, pub reload_ticks: u32, pub sight: u8,
    pub needs: Vec<DefId>, pub special: Vec<String>,
}

// load.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Def { Unit(UnitDef), Building(BuildingDef) }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameData { pub defs: Vec<Def>, /* unit_ids / building_ids BTreeMaps */ }
impl GameData {
    pub fn def(&self, id: DefId) -> Option<&Def>;
    pub fn unit(&self, id: DefId) -> Option<&UnitDef>;
    pub fn building(&self, id: DefId) -> Option<&BuildingDef>;
    pub fn unit_key(&self, key: &str) -> Option<DefId>;
    pub fn building_key(&self, key: &str) -> Option<DefId>;
    pub fn units(&self) -> impl Iterator<Item = &UnitDef>;
    pub fn buildings(&self) -> impl Iterator<Item = &BuildingDef>;
    pub fn unit_count(&self) -> usize; pub fn building_count(&self) -> usize;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError { pub file: String, pub messages: Vec<String> }
impl std::fmt::Display for LoadError { /* "units.toml: msg; msg; msg" */ }
impl std::error::Error for LoadError {}

pub fn load_default() -> Result<GameData, LoadError>;             // include_str!("../../../assets/data/units.toml") + buildings
pub fn load_from_dir(dir: &std::path::Path) -> Result<GameData, LoadError>;  // <dir>/units.toml, <dir>/buildings.toml
pub fn load_from_str(units_toml: &str, buildings_toml: &str) -> Result<GameData, LoadError>;
```
`defs` order: units in file order, then buildings in file order. `DefId(0..units)` are the units, then
buildings. TOML syntax errors become a `LoadError` with the file name and the toml error text (line
included). Loader never panics on bad input.

`validate.rs`: collect **every** validation message (do not stop at the first) and return them all in one
`LoadError`. Rules:
- key charset `[a-z0-9_]+`, non-empty; a unit key and a building key may not collide (one namespace);
- `era` 1..=4; `cost` components >= 0; `hp` > 0; `attack` >= 0;
- `speed` > 0 and `speed % 20 == 0`; `range` <= 24; `min_range` <= `range`;
- units: `train_s`/`from` present together (a unit with `from` needs `train_s > 0`, upgrade rows have
  neither); `attack > 0` requires `reload_ms > 0` unless `special` has `self_destruct`;
- `from` names an existing building and that building's `trains` lists this unit; every `trains` entry
  names an existing unit whose `from` is this building;
- `upgrades_to` names an existing unit with the same `line`; `line` is non-empty;
- `tags` and `bonuses[].against` come from the vocabulary
  `[infantry, archer, cavalry, siege, ship, cleric, civilian, spear, mounted, monarch, building]`,
  no duplicate tags, bonus amount != 0;
- buildings: `w` and `h` in 1..=8; `needs` names existing buildings; `dropoff` entries are valid
  resources; `attack > 0` requires `reload_ms > 0`.
Message shape: `unit "settler": unknown tag "solider"` / `building "archery_yard": needs unknown building
"barrack"` / `unit "levy": speed 950 is not a multiple of 20`.

`hash.rs`: `pub fn data_hash(data: &GameData) -> u64` — FNV-1a 64 over `postcard::to_allocvec(data)`
(multiplayer compares this value; it must be stable for the same files).

Tests in `hf_data` (`#[cfg(test)]` in the modules + `crates/hf_data/tests/data.rs`):
- `load_default()` is Ok; unit_count() == 38, building_count() == 25;
- spot checks read straight from SPEC §5.3/5.4: settler cost.food == 50_000, train_ticks == 440,
  speed 900; hall cost 300_000 timber / 120_000 stone, hp 2400, w 4, h 4, build_ticks 2800, pop 5,
  garrison 15; `warden` hp 80 attack 13 armor 1/2; `bombard` bonuses contains building +180; `gunner`
  accuracy_permille 700; `great_sling` min_range 4 range 16; `spear_levy` bonus +12 vs mounted;
  `powder_raft` reload_ticks 0; `timber_gate` w 1 h 4; `great_monument` 5×5;
- `upgrades_to` chain levy→footman→swordguard→warden resolves;
- one test per validation rule using `load_from_str` with a minimal modified TOML, asserting the message
  text names the offending id and field;
- `data_hash(&load_default()?)` is stable across two loads (equal), and changes when a number changes;
- postcard round trip of `GameData`.

## 3.2 Closed contract

### `gen_assets` (`cargo run -p hf_tools --bin gen_assets -- --out assets`)

`crates/hf_tools/Cargo.toml` deps: `hf_core`, `hf_data` (path), `toml = { workspace = true }`,
`serde = { workspace = true }`, `macroquad = { workspace = true }` (only for `macroquad::texture::Image`
and `export_png` — no window, no GL context is created).

Generates, deterministically (no RNG state that varies, no clock):
- `assets/sprites/atlas.png` — one RGBA atlas, max 4096×4096, shelf packing (frames sorted by kind, then
  key, row height = tallest frame in the row);
- `assets/sprites/atlas.toml`:
  ```toml
  image = "atlas.png"
  [[frame]]
  key = "unit/settler/idle/0/0"
  x = 0
  y = 0
  w = 32
  h = 48
  ```
  Frame keys: units `unit/<id>/<anim>/<dir>/<idx>` with anim ∈ {`idle` (2 frames), `move` (4), `attack`
  (3), `gather` (2), `die` (4)}, dir 0..7 (0 E, 1 SE, 2 S, 3 SW, 4 W, 5 NW, 6 N, 7 NE), idx 0-based;
  buildings `building/<id>/<stage>/<idx>` with stage 0..2 (0 = scaffold, 1 = half built, 2 = complete)
  and idx 0. Frame count printed: `frames: <n>` (expected 38 × 8 × 15 + 25 × 3 = 4635).
- `assets/sounds/<name>.wav` — 22050 Hz mono 16-bit PCM, 24 files: `click, select, command_ack,
  build_place, build_done, train_done, attack_sword, attack_arrow, attack_siege, hit_melee,
  hit_building, unit_die, building_collapse, gather_food, gather_wood, gather_gold, gather_stone,
  drop_off, research_done, era_up, bell, alert_attack, convert, fanfare`. Each 0.08–0.9 s, different
  waveform shapes (square / saw / noise burst / decay envelope) and pitches; deterministic (a plain LCG
  inside gen_assets for noise is fine). Write a minimal RIFF/WAVE header yourself.
- printed lines: `frames: <n>`, `sounds: 24`, `atlas: <w>x<h>`, `bytes: <file size>`.
- Running it twice gives byte-identical files (test this in `hf_tools` with a temp dir or by comparing
  hashes of two runs of the pure generator function).

Art rules (placeholder, but must look intentional): transparent background; unit frames 32×48: a body
silhouette by class (infantry = upright block, archer = triangle, cavalry = wide ellipse on four legs,
siege = big square with two wheels, ship = hull + sail, cleric = tall narrow shape, civilian = small
figure) in player colour (0.23, 0.44, 0.85), darker outline (0.10, 0.18, 0.40), a white 5×7 bitmap
letter (first letter of `name`, drawn with a hand-written 5×7 glyph table in `hf_tools/src/font5x7.rs`
covering A–Z and 0–9) centred low on the sprite, and a direction notch on the facing side; animation
frames vary the silhouette (move = vertical bob of idx pixels, attack = weapon line in the facing
direction, gather = tool dip, die = progressively flattened and faded). Building frames: width
`(w + h) * 32`, height `(w + h) * 16 + 32`, iso box (roof diamond + two walls) in player colour with a
darker outline, the first letter of `name` at the centre, stage 0 = outline + 20% fill, stage 1 = 60%
height, stage 2 = full.

### Atlas loading in `hf_client/src/assets.rs`

```rust
pub struct Atlas { pub tex: Texture2D, frames: BTreeMap<String, Rect> }
impl Atlas {
    pub fn frame(&self, key: &str) -> Option<Rect>;
    pub fn len(&self) -> usize;
    pub fn draw(&self, key: &str, x: f32, y: f32, scale: f32, color: Color);  // draw_texture_ex centred at (x,y)
    pub fn draw_sub(&self, key: &str, x: f32, y: f32, scale: f32, color: Color);
}
pub async fn load_atlas(assets_dir: &str) -> Result<Atlas, String>;  // <dir>/sprites/atlas.toml + the image it names
```
Use `macroquad::prelude::load_string` / `load_texture` (both `async`, return `Result<_, FileError>`);
errors become a `String` that names the missing path. Resolve `assets_dir` as: `--assets <dir>` CLI arg
if given, else `assets` when `assets/sprites/atlas.toml` exists relative to the cwd, else
`concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")`. Unit tests for the pure half: parse an
`atlas.toml` string into frames (`pub fn parse_atlas(text: &str) -> Result<Vec<(String, [u16; 4])>, String>`
or similar), lookup hit/miss.

### Parent glue: `--demo sprites`

`--demo sprites`: after loading the atlas (only in this demo mode), draw on a dark background:
- a title line `atlas frames: <n>`;
- one row per unit class listing the 38 units' `idle/0/0` frames scaled ×2 (64×96) — wrap to fit the
  1280 width (max ~19 per row), with the unit id in small text under each;
- a bottom row of all 25 buildings' `stage/2/0` frames scaled ×0.5;
- if any frame key is missing, print `missing frame: <key>` and draw a magenta placeholder.
With `--screenshot <path>` the same frame writes the PNG as in phase 03. The other demos (`terrain`,
`empty`) must keep working unchanged.

## Acceptance (run, paste output)

```
./check.sh; echo "check rc=$?"
cargo test -p hf_data 2>&1 | tail -12
cargo run -q -p hf_tools --bin gen_assets -- --out assets
cargo run -q -p hf_tools --bin gen_assets -- --out assets && md5sum assets/sprites/atlas.png assets/sprites/atlas.toml | head -2
ls assets/data assets/sounds | head -40
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo sprites --frames 20 --screenshot docs/screenshots/phase04.png
ls -l docs/screenshots/phase04.png assets/sprites/atlas.png
```

`docs/screenshots/phase04.png`, `assets/sprites/atlas.png`, `assets/sprites/atlas.toml`, the 24 WAVs and
both data files are committed by Hermes. Report the printed counts.

## Report

Format from `docs/RULES.md`; list child → files.
