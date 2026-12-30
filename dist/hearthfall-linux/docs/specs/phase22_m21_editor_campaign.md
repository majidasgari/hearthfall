# Phase 22 — M21 Editor and campaign (tasks 21.1–21.9)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 10 (content and
assets: editor, triggers, tutorial, campaign), 9 (screens).** Every message. No git commit/push.

Scope: 21.1 editor painting and placing; 21.2 triggers; 21.3 test-play; 21.4 tutorial; 21.5–21.9 one mission
per task (an original 5-mission campaign with its own story).

## Subagent split
Round 1 (batch): `trigger-sim` → `crates/hf_sim/src/systems/trigger.rs` + `crates/hf_sim/tests/trigger.rs`;
`scenario-data` → `crates/hf_data/src/{scenario,load}.rs` (scenario TOML structs + loader + validation)
+ `crates/hf_sim/src/scenario.rs` (`build_world`) + `tests/scenario.rs`.
Round 2 (batch): `client-editor` → `crates/hf_client/src/screens/{editor,campaign}.rs` + `tests/editor.rs`
(pure helpers); `campaign-content` → `assets/scenarios/tutorial.toml`, `assets/scenarios/m1..m5*.toml`,
`assets/campaigns/aldermere_campaign.toml`, `assets/lang/en.toml` strings for briefings/messages.
Parent: `World.triggers`, `hf_sim` step wiring (`trigger.rs` runs before victory), `event.rs`
(`SimEvent::Message { text }`, `SimEvent::TriggerFired { index }`), client app glue (scenario load, test
play, campaign screen flow), docs, final check.

## Closed contract

### Scenario data (hf_data::scenario, TOML)
```toml
id = "m1_first_hearth"
name = "A Hearth in the Wilds"
briefing = "…"                 # 2–4 sentences, original story
size = 64
seed = 7
[[player]]
slot = 0
name = "You"
faction = "aldermere"          # any faction id, "" = none
team = 0
ai = ""                        # "" = human; "easy" | "standard" | "hard" ... for AI slots
[[object]]
kind = "unit"                  # unit | building | node | relic
def = "settler"                # unit/building/node key from the data files
player = 0                     # 0..7, 255 = nature for nodes
tile = [10, 12]
[[trigger]]
once = true
[[trigger.condition]]
kind = "timer"                 # timer | object_destroyed | units_in_area | resources | research | flag
seconds = 20                   # timer
# object_destroyed: def = "hall", player = 1
# units_in_area: player = 0, tile = [20, 20], radius = 3, count = 3
# resources: player = 0, res = "food", amount = 500
# research: player = 0, tech = "era_2"
[[trigger.effect]]
kind = "message"               # message | spawn | give_resources | change_diplomacy | move_camera | win | lose | set_flag
text = "Train three Settlers, then raise a Granary."
# spawn: def = "levy", player = 1, tile = [30, 30], count = 4
# give_resources: player = 0, res = "timber", amount = 200
# change_diplomacy: a = 0, b = 1, relation = "ally"
# move_camera: tile = [20, 20]
# win: player = 0 (omit for the local player); lose: player = 0
# set_flag: id = 1
[[trigger]]
...
```
`#[derive(Serialize, Deserialize)] #[serde(deny_unknown_fields)]` on every struct; the loader validates
keys (unknown def ids are errors naming the id and the object index) and returns `LoadError`.
`hf_sim::scenario::build_world(data: &GameData, scen: &Scenario) -> World`: a flat land map of `size`
(all Grass; optional `[[paint]]` list of `{ tile = [x,y], terrain = "sand", elevation = 3 }` rows applied in
order), players from the scenario, objects spawned in order, triggers converted to `hf_sim` types with
DefIds resolved, `World.state = Running`, `MatchSettings` defaults with `map = scen.id`, teams from the
player rows, victory = Conquest unless a trigger wins. Halls are never auto-spawned: the scenario lists
every object.

### Triggers — `systems/trigger.rs`
```rust
pub enum Condition { Timer { ticks: u32 }, ObjectDestroyed { def: DefId, player: Option<u8> },
    UnitsInArea { player: u8, tile: Tile, radius: u16, count: u16 }, Resources { player: u8, res: Resource, amount: i64 },
    Research { player: u8, tech: DefId }, Flag { id: u16 } }
pub enum Effect { Message { text: String }, Spawn { def: DefId, player: u8, tile: Tile, count: u16 },
    GiveResources { player: u8, res: Resource, amount: i64 }, ChangeDiplomacy { a: u8, b: u8, relation: Relation },
    MoveCamera { tile: Tile }, Win { player: Option<u8> }, Lose { player: u8 }, SetFlag { id: u16 } }
pub struct Trigger { pub conditions: Vec<Condition>, pub effects: Vec<Effect>, pub once: bool, pub fired: bool }
```
`run(world: &mut World, events: &mut Vec<SimEvent>)`: every tick, for each unfired trigger whose
conditions are ALL true: run its effects in order (`Message` → `SimEvent::Message { text }`; `Spawn` →
`spawn_unit` at the tile (count units, spread deterministically on free tiles); `GiveResources`; etc.;
`Win`/`Lose` set `World.state = Ended`), set `fired = true`, emit `TriggerFired { index }`. `Timer` counts
from the world's tick (ticks = seconds × 20). `Flag` reads a `World.flags: BTreeSet<u16>`.
`World::step` order: … → victory checks, **trigger** runs before victory (so a win trigger is seen the same
tick) → stats → tick++.

### Editor screen (21.1, 21.3) — `screens/editor.rs`
A self-contained editor screen drawing the map through `render/terrain.rs` + `render/minimap.rs`:
- toolbar (top): mode buttons — Terrain (palette of the 8 terrains), Elevation (+1 / −1 brush), Objects
  (palette of unit/building/node keys from the data), Players (cycle the player id 0..7 / 255),
  Triggers (list + add message/timer trigger via a simple form: kind, seconds, text), Save, Load, Test
  Play, Back.
- left click paints/places at the tile under the cursor (brush size 1 for terrain, 3 for elevation);
  right click clears a placed object (removes it from the scenario object list).
- Save writes `assets/scenarios/editor_<n>.toml` in the scenario format above; Load reads a scenario file;
  Test Play builds a World with `build_world` and starts the normal game screen with a `LocalSession`
  (single player, no network), returning to the editor on Escape.
Pure helpers (`tests/editor.rs`): `pub fn paint_brush(map: &mut Map, center: Tile, radius: u16, terrain:
Terrain, elevation: Option<u8>)` and `pub fn scenario_roundtrip(scen: &Scenario) -> Scenario` (write TOML
→ read → equal) are unit-tested headlessly.
Screenshot `docs/screenshots/phase22_editor.png` via `--demo editor`.

### Campaign (21.4–21.9) — `screens/campaign.rs` + content
`assets/campaigns/aldermere_campaign.toml`: `id`, `name` ("The Aldermere Chronicles" or your own), 5
missions: `{ id, name, scenario = "m1_first_hearth", briefing, next = "m2_..." }`; the tutorial
(`assets/scenarios/tutorial.toml`, id `tutorial`) is listed first as "Tutorial".
Content (original story, your own words, 2–4 sentence briefings, no copying from any existing game):
- Tutorial: an unarmed opening on an empty plain — messages walk the player through gathering, building a
  granary, training settlers, advancing to Era II.
- M1 "A Hearth in the Wilds": build a hall and reach the Freehold era (Era II) before a timer.
- M2: defend the settlement from a raid (spawn waves via triggers), then destroy the raiders' camp.
- M3: an escort/relic mission (a chaplain plus a relic to an abbey).
- M4: a naval crossing (harbor, ferry, take the far shore).
- M5: the final siege (the enemy hold with a keep; win by destroying it or by monument).
Each mission: 2–5 triggers, at least one `Message`, and a winning trigger (or Conquest with no enemy
units left). Content tests (`hf_data`/`hf_sim`): every scenario file loads, `build_world` succeeds, each has
≥ 2 triggers and at least one win/lose condition, and a smoke run of every mission (200 ticks, no panic,
state Running).
`screens/campaign.rs`: mission list with names/briefings, Start → scenario game (LocalSession + triggers),
completion persisted in `~/.config/hearthfall/campaign.toml`, "Back to campaign" from the post-game screen.
## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_data 2>&1 | tail -10
cargo test -p hf_sim 2>&1 | tail -20
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo editor --frames 20 --screenshot docs/screenshots/phase22_editor.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo campaign --frames 20 --screenshot docs/screenshots/phase22_campaign.png
```
