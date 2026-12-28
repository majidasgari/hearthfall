# Phase 16 — M15 Factions (tasks 15.1, 15.2–15.9)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 5.6 (techs), 5.7
(faction table), 5.4. ** Every message. No git commit/push.

Scope: 15.1 bonus system from data; 15.2–15.9 one faction per task, each with tests.
"Adding a faction must need only data plus its unique unit." 8 factions, each with 2 bonuses, 1 team bonus,
1 unique unit from the Keep (upgradable in IV), 2 unique techs (III, IV).

## Subagent split
Round 1 (batch): `faction-data` → `assets/data/factions.toml`, the 16 unique-unit rows appended to
`assets/data/units.toml`, the 16 unique-tech rows appended to `assets/data/techs.toml`, and `hf_data`
changes: `crates/hf_data/src/{defs_faction,defs_tech,load,validate,hash}.rs` + tests;
`faction-sim` → `crates/hf_sim/src/systems/faction.rs` + `crates/hf_sim/tests/faction.rs`.
Round 2 (batch): `factions-a` → tests `crates/hf_sim/tests/faction_a.rs` (Aldermere, Korvash, Durnholt,
Saltreach); `factions-b` → `crates/hf_sim/tests/faction_b.rs` (Vaelmark, Sunmarch, Thornwood, Ashfeld).
Parent: `mods.rs` (faction + team bonus application in `unit_stat`, `building_stat`, costs, build speed,
gather, research), `player.rs` (`faction: Option<DefId>`), `world.rs::set_faction`, client faction select
on the setup screen (phase 12's `screens/setup.rs`), demo, docs, final check.

## Closed contract

`factions.toml`:
```toml
[[faction]]
id = "aldermere"
name = "Aldermere"
unit = "mere_longbow"            # unique unit (a unit with from = "keep", era 3, upgrades_to = its IV form)
unit_upgrade = "mere_longbow_4"  # the IV upgrade
tech_3 = "yew_staves"            # unique tech (building = "keep", era 3)
tech_4 = "volley_drill"          # unique tech (building = "keep", era 4)
effects = [ { stat = "range_tiles", op = "add", value = 1, tags = ["archer"], era = 3 },
            { stat = "range_tiles", op = "add", value = 1, tags = ["archer"], era = 4 },
            { stat = "cost_permille", op = "mul_permille", value = 750, tags = ["field"] } ]   # faction bonuses
team_effects = [ { stat = "train_permille", op = "mul_permille", value = 870, tags = ["archery_yard"] } ]  # team bonus
```
`Effect` (hf_data) gains `#[serde(default)] pub era: u8` (0 = any era; otherwise applies only when the
player's era >= era) and `#[serde(default)] pub res: String` (empty = all resources; else only that
resource in a cost). `TechDef` unchanged. `GameData` gains `Def::Faction(FactionDef)`: `FactionDef {
def_id, key, name, unit: DefId, unit_upgrade: DefId, tech_3: DefId, tech_4: DefId, effects: Vec<Effect>,
team_effects: Vec<Effect> }` + `faction_key(&str) -> Option<DefId>`, `factions()`. `load_*` gains a fifth
file `factions.toml` (update tests; record in DECISIONS). Validator: unique ids/unit/techs exist and belong
as stated (`unit.from == keep`, techs' building == keep), effect stat vocabulary.

### Bonus system (15.1)
`Player { faction: Option<DefId> }`; `World::set_faction(player, faction_key) -> bool` (only before the
match starts or any time — the demo sets it after spawn).
`mods.rs` becomes the single place that resolves stats and costs:
- `unit_stat(owner, def, stat)` = base → player's faction `effects` (matching stat/tags/era) → player's
  team's effects (the team = players sharing the same `team` in the lobby; until lobby team ids exist in
  the world, define `World::team_of(player) -> u8` from a `Player.team: u8` field, default = player index) →
  researched techs (existing behaviour).
- `building_stat(owner, def, stat)` same for building stats, and
- `unit_cost(owner, def) -> Cost` = `def.cost` multiplied by every `cost_permille` effect whose tags are
  empty, contain the unit's `line`, contain its `from` building key, or match one of its unit tags; `res`
  limits a factor to one resource. `building_cost(owner, def) -> Cost` = tags empty or contain the
  building key. `tech_cost(owner, tech) -> Cost` = tags empty or contain the tech's building key, with
  `value == 0` meaning free. Every cost check in `apply.rs`/`research` uses these functions (replace the
  direct `def.cost` reads: Build, Train, Research, CancelQueue refunds must refund what was paid —
  store the paid cost in `QueueItem.paid: Cost`).
- `build_permille(owner, def)` for buildings (team bonus "Barracks 15% faster", "Engine Works built 20%
  faster (team)") multiplies the constructor progress rate (`construct.rs`).
- "first Abbey tech free" (Sunmarch): faction effect `{ stat="free_first_abbey_tech", op="add", value=1 }`
  handled in `research` (the first tech researched at an abbey costs nothing).
- "relic gold +25%" (Sunmarch team): `{ stat="relic_gold_permille", op="mul_permille", value=1250 }` used by
  the phase-15 relic income.
- "starting resources / first-tick" effects: none.
Stats a faction may touch: `range_tiles, attack, hp, armor_melee, armor_pierce, speed_permille,
gather_permille, cost_permille, train_permille, build_permille, sight_tiles, relic_gold_permille,
faith_recharge_permille, conversion_permille, hp_permille, carry`. Add `hp_permille`, `sight_tiles`,
`free_first_abbey_tech`, `res`-scoped cost to `Stat`/Effect as needed (hf_data `Stat` enum order may be
extended at the end only).

### The 8 factions (ids and unique names exactly)
Use SPEC 5.7. Unique units (keep-era, upgradable): `mere_longbow`/`mere_longbow_4`, `steppe_lasso`/
`steppe_lasso_4`, `shieldbreaker`/`shieldbreaker_4`, `reef_corsair`/`reef_corsair_4`, `oathsworn`/
`oathsworn_4`, `sun_lancer`/`sun_lancer_4`, `briar_stalker`/`briar_stalker_4`, `ember_cannoneer`/
`ember_cannoneer_4`; unique techs: `yew_staves`/`volley_drill`, `remount`/`endless_herds`,
`deep_foundations`/`iron_gates`, `tar_hulls`/`free_ports`, `war_songs`/`last_stand`, `pilgrim_roads`/
`radiant_order`, `snares`/`living_walls`, `fine_powder`/`long_barrels`. Numbers are yours: record the
table you choose in DECISIONS and keep them in a plausible band (unique unit hp 80–140, attack 8–16, cost
150–300 res, train 30–45 s; upgrade 1.3–1.6× cost; techs 200–600 res, 45–90 s). Effects the SPEC
describes must exist (Steppe Lasso slows its target: `special = ["slow"]` + effect on the slow; Sun Lancer
charge: `special = ["charge"]`; Shieldbreaker bonus vs `building`; Briar Stalker `special =
["stealth_forest"]` (invisible when on a tree-adjacent tile? implement: `stealth_forest` = while standing
on a tile with Forest-adjacent terrain (any neighbouring `tree` node) it is not auto-targeted; the sim
checks `World::is_stationary_stealthed(entity)`), Reef Corsair `amphibious` (layer Amphibious), Mere
Longbow range 9 (upgrade 10), Oathsworn extra hp, Ember Cannoneer hand-cannon splash `splash`.)

## Tests
`faction.rs` (15.1): a faction effect raises `unit_stat` for matching tags/era only; team bonus applies to
a teammate's units but not to an enemy's; `unit_cost` multiplies correctly (Aldermere field 750,
Vaelmark levy 800, Ashfeld siege 850, Thornwood outpost stone 0), refunds use `paid`; build_permille.
`faction_a.rs` / `faction_b.rs`: one test per faction asserting its two bonuses, its team bonus and its two
unique techs' effects through the real APIs (e.g. Aldermere archer range 4→5 at era 3→6 at era 4, field
cost 70 000 → 52 500; Durnholt building hp 2400 → 2880 and stone gather ×1.15; Vaelmark levy cost ×0.8 and
infantry speed ×1.1 at era 2 only; Thornwood sawpit tech costs no food and outpost costs no stone; Sunmarch
chaplain hp 35 → 52 and first abbey tech free and relic gold ×1.25; etc.).
Demo `--demo factions`: two players with different factions, one unique unit each; print
`demo factions: p0 <faction> p1 <faction> checksum <c>`; screenshot `docs/screenshots/phase16.png`.
## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -35
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo factions --frames 300 --fixed-dt 50 --screenshot docs/screenshots/phase16.png
```
