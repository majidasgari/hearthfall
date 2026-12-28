# Phase 09 — M8 Eras and technology (tasks 8.1, 8.2, 8.3)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.1 (era table),
5.6 (technologies), 9 (command grid).** Every message of this session. No git commit/push. Integers only.

Scope: 8.1 research system and effects; 8.2 era advancement; 8.3 command panel with all tooltips.

## Subagent split

Round 1 (batch): `techs-data` → `assets/data/techs.toml` + `crates/hf_data/src/{defs_tech,load,validate,hash}.rs`
+ hf_data tests; `research-sim` → `crates/hf_sim/src/systems/research.rs` + `crates/hf_sim/tests/research.rs`.
Round 2 (batch): `client-panel2` → `crates/hf_client/src/ui/command_panel.rs` (extend), `ui/tooltip.rs`.
Parent: `player.rs` (techs + era), `apply.rs` (Research), `mods.rs` (stat lookup), wiring the four systems to
`unit_stat`, `world.rs` step order, client demo glue, docs, final check.

## Closed contract

### `techs.toml` + `hf_data::defs_tech`

```toml
[[tech]]
id = "shoulder_packs"
name = "Shoulder Packs"
era = 1                 # 1..=4
building = "hall"       # building that researches it
cost = { food = 100 }   # whole units
research_s = 30         # -> research_ticks = 600
requires = []           # tech ids
kind = "normal"         # "normal" | "era"  (era = advances the player to era+1, see below)
effects = [{ stat = "carry", op = "add", value = 5, tags = ["settler"] }]
```
```rust
pub enum TechKind { Normal, Era }
pub enum Stat {
    Attack, ArmorMelee, ArmorPierce, RangeTiles, ReloadPermille, SpeedPermille, Hp, Carry,
    GatherPermille, BuildPermille, BuildingHpPermille, SightTiles, ConversionPermille,
    FaithRechargePermille, ArrowRangeTiles, TrainPermille,
}
pub enum Op { Add, MulPermille }     // Add: stat += value; MulPermille: stat = stat * value / 1000
pub struct Effect { pub stat: Stat, pub op: Op, pub value: i32, pub tags: Vec<String> }
pub struct TechDef { pub def_id: DefId, pub key: String, pub name: String, pub era: u8,
    pub building: DefId, pub cost: Cost, pub research_ticks: u32, pub requires: Vec<DefId>,
    pub kind: TechKind, pub effects: Vec<Effect> }
```
`GameData` gains `Def::Tech(TechDef)`, `tech_key(&str) -> Option<DefId>`, `tech(DefId) -> Option<&TechDef>`,
`techs()`, `tech_count()`; `load_from_str`/`load_from_dir`/`load_default` gain the fourth file `techs.toml`
(update existing tests; record in DECISIONS). Tags on effects: for unit stats they are unit tags
(`infantry`, `archer`, `cavalry`, `siege`, `ship`, `cleric`, `civilian`, `mounted`, ...) — empty tags = all
units; for `GatherPermille` they are the `NodeDef` keys (`tree`, `gold`, `stone`, `field`, `berry_bush`,
`elk`, `tusker`, `goat`, `shore_fish`, `deep_fish`, `fish_trap`). Validator: stat/tag vocabulary,
`era` 1..=4, building is a BuildingDef, requires are techs, `kind = "era"` has no effects.

Techs (ids exactly these; numbers are yours to choose sensibly and record in DECISIONS):
- Economy: `shoulder_packs` (hall, carry +5 settlers), `pull_carts` (hall, settler SpeedPermille 110 +
  carry +5), `honed_axes` (sawpit, GatherPermille 115 [tree]), `felling_wedges` (sawpit, 120 [tree]),
  `water_sawmill` (sawpit, 110 [tree]), `iron_picks` (quarry_post, 115 [gold]), `deep_shafts`
  (quarry_post, 120 [gold]), `wedge_splitting` (quarry_post, 115 [stone]), `lift_cranes` (quarry_post,
  120 [stone]), `ox_yoke` (granary, 110 [field]), `iron_ploughshare` (granary, 115 [field]),
  `three_field_cycle` (granary, 120 [field]), `thick_cloaks` (hall, Hp +10 & ArmorMelee +1 settlers).
- Forge, three tiers each (era 2/3/4, Forge): `melee_attack_1..3` (Attack Add +1/+1/+2 on empty tags),
  `infantry_armor_1..3` (ArmorMelee +1, tags [infantry]), `cavalry_armor_1..3` (ArmorMelee +1, tags
  [cavalry]), `arrow_damage_1..3` (Attack +1/+1/+2 tags [archer] plus RangeTiles +1 on tier 2),
  `archer_armor_1..3` (ArmorPierce +1 tags [archer]). Names: your own (e.g. "Sharpened Blades I").
- Academy (era 3): `trajectory` (Archery Yard leading shots — flag only: effects = [] and the flag is the
  tech's presence; record in DECISIONS), `siegecraft`, `masonry` (BuildingHpPermille 120), `black_powder`
  (enables Train of `gunner` and `bombard` — the trainer must require it), `arrow_slits`, `field_surgery`,
  `cartography`, `tower_bombards` (let `bombard_tower` need it). Give them real effects where a stat
  exists; flags go in DECISIONS.
- Abbey (era 3): `fervent_preaching` (ConversionPermille 800), `long_faith` (FaithRechargePermille 700),
  `siege_conversion` (flag), `building_conversion` (flag), `steadfast_heart` (resist conversion — flag).
- Era techs: `era_2` (hall, 450 F, 100 s, needs at least 2 of `{granary, sawpit, quarry_post, barracks,
  harbor}` — put those as `requires` = 2 different ones? use a dedicated field: `kind="era"` uses
  `requires_any_n = 2` and `requires_any = ["granary","sawpit","quarry_post","barracks","harbor"]`),
  `era_3` (hall, 700 F 300 G, 135 s, 2 of {archery_yard, stables, forge, market}),
  `era_4` (hall, 1000 F 750 G, 165 s, 2 of {engine_works, abbey, academy} OR a `keep`).

### Simulation (child `research-sim` + parent `mods.rs`)

```rust
// player.rs
pub struct Player { /* ... */ pub techs: Vec<DefId>, }              // researched, sorted; era in Player.era
// world.rs / mods.rs
impl World {
    pub fn unit_stat(&self, owner: PlayerId, def: &UnitDef, stat: Stat) -> i32;
    // base value from the def for that stat (Attack, ArmorMelee, ArmorPierce, RangeTiles, ReloadPermille =
    // reload_ticks*50? use ms: base = def.reload_ticks * 50, SpeedPermille base = def.speed, Hp, Carry,
    // SightTiles, GatherPermille base 1000, BuildPermille 1000, BuildingHpPermille 1000 ...) then apply
    // every researched tech of `owner` whose effects match the stat and whose tags are empty or all... (any)
    // in the order techs were researched. Add: +value; MulPermille: value*1000? -> cur = cur * v / 1000.
    pub fn building_hp_max(&self, owner: PlayerId, def: &BuildingDef) -> i32;
    pub fn tech_available(&self, owner: PlayerId, tech: DefId) -> bool;  // era, building, requires, cost, not already owned
}
```
Apply the stat lookup where the stat is used: `systems/movement.rs` step from `unit_stat(owner, def, SpeedPermille) / 20`
(so a 110 multiplier → speed 900 → 990 → wait: speed*110/1000 = 990 which is not a multiple of 20! The
per-tick step must stay integer: `step = (unit_stat(...) / 20).max(1)`); `gather.rs` carry cap =
`unit_stat(owner, def, Carry) * 1000` and rate = `node.rate_per_tick * GatherPermille / 1000` (min 1);
`construct.rs` speed = `BuildPermille`; `production.rs` train ticks = `train_ticks * TrainPermille / 1000`;
building hp on completion = `building_hp_max`.

`apply.rs` `Command::Research { building, def }`: building must exist, be complete, owned, `tech.building ==
building def`, `tech_available`, building's queue empty (one research at a time? no — reuse the queue: push
`QueueItem { def: tech, ticks_left: research_ticks }`? keep it separate: `BuildingState.research:
Option<(DefId, u32)>` — none in progress yet, else reject); deduct cost; set research. `research.rs` ticks
it down (requires building complete); at 0: on completion, if `kind == Era` → `player.era += 1` (max 4) and
emit `SimEvent::ResearchDone { player, def }`; else push `def` into `player.techs`, emit the event. On
completion of `Hp`-add effects also raise existing units' current hp by the same amount (capped at the new
max). `World::step` order: … → construct → production → **research** → tick++.
Tests: researching `shoulder_packs` raises carry to 15; `pull_carts` makes a settler walk 49/50 per tick
(990/20 = 49); `melee_attack_1` raises a levy's attack to 6 and a settler's to 4; `era_2` refuses without
two of the buildings, succeeds with them and sets era 2; a resident tech blocks a second one; wrong
building is ignored; `ResearchDone` event fires; determinism intact.

## 8.3 Command panel and tooltips (child `client-panel2` + parent glue)

`ui/command_panel.rs` (extend the phase-08 file, keep its builders palette):
- Selected single own building, complete: 3×5 grid of its actions: `Train <unit>` for every unit with
  `from == building` (and, when the unit needs a tech like gunner/bombard, only when the player has it),
  `Research <tech>` for every tech of that building whose era ≤ player era and not yet researched (grey if
  unaffordable/unavailable), plus `Cancel` for the first queue slot when a queue item or research is active.
  Hotkeys `Q W E R T Y U I O P A S D F G H`.
- Selected own units only: stance buttons (Aggressive/Defensive/HoldGround/NoAttack → `Command::SetStance`)
  and `Stop`.
- Returns `Vec<PanelAction>`: `Train(DefId)`, `Research(DefId)`, `CancelQueue(u16)`, `SetStance(Stance)`,
  `Stop`, `Build(DefId)` (the phase-08 palette when settlers are selected).
`ui/tooltip.rs`: `pub fn draw_tooltip(text: &str, x: f32, y: f32)` — a dark box (0.05,0.05,0.07,0.95), 1 px
border, wrapped at 42 chars, white 16 px text; drawn for the hovered button: building name + cost +
build time; unit name + cost + hp/attack/armor + train time; tech name + cost + research time + one-line
effect summary. Hotkey letter drawn in the top-left corner of each button, name (short) in the centre.
Parent glue: pass selection/building state into the panel, translate `PanelAction` to
`session.submit(...)` commands, tooltip on hover; new demo `--demo tech`: hall + granary + sawpit +
barracks + 6 settlers + 3000 of each resource; script: research `era_2` at turn 0, at turn 250 research
`shoulder_packs`, at turn 300 `era`… use `era_3` only when era is 2; print at the end:
`demo tech: era <e> techs <n> food <f> research <key|none>`.

## Acceptance

```
./check.sh; echo "check rc=$?"
cargo test -p hf_data 2>&1 | tail -8
cargo test -p hf_sim 2>&1 | tail -25
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo tech --frames 700 --fixed-dt 50 --screenshot docs/screenshots/phase09.png
```
