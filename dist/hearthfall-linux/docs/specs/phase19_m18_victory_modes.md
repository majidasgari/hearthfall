# Phase 19 — M18 Victory and modes (tasks 18.1, 18.2, 18.3)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.1, 5.8 (score
and statistics), 5.9 (victory and modes).** Every message. No git commit/push.

Scope: 18.1 every victory condition; 18.2 every game mode and lobby option; 18.3 score and post-game screen.

## Subagent split
Round 1 (batch): `victory` → `crates/hf_sim/src/systems/victory.rs` + `crates/hf_sim/tests/victory.rs`;
`modes` → `crates/hf_sim/src/systems/setup.rs` (match setup from settings/modes) + `tests/modes.rs`;
`stats` → `crates/hf_sim/src/systems/stats.rs` + `tests/stats.rs`.
Round 2: `postgame-ui` → `crates/hf_client/src/screens/postgame.rs` + `tests/postgame.rs` (pure table/graph
layout testable without a window).
Parent: `world.rs` (victory/mode/stat fields), `apply.rs` (Cheat), `hf_sim/src/lib.rs`, `hf_client` app glue
(state `PostGame`), `--demo postgame`, docs, final check.

## Closed contract

`hf_sim` additions:
```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VictoryCondition { Conquest, Monument, Relics, Timed, ScoreTarget, Crown, Hilltop }

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode { Skirmish, Abundance, HeadStart, Nomad, Crown }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSettings { pub speed_permille: u32, pub population: u16, pub map: String, pub map_size: u16,
    pub start_era: u8, pub end_era: u8, pub mode: GameMode, pub victory: VictoryCondition,
    pub reveal_map: bool, pub lock_teams: bool, pub treaty_minutes: u8, pub cheats: bool,
    pub time_limit_minutes: u16, pub score_target: u32, pub teams: Vec<u8> }   // Default: Skirmish, Conquest,
    // speed 1000, population 200, start_era 1, end_era 4, reveal_map false, lock_teams false, treaty 0,
    // cheats false, time_limit 0 (= none), score_target 0

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameState { Running, Ended { winner: Option<PlayerId>, condition: VictoryCondition } }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VictoryState { pub condition: VictoryCondition, pub time_limit_ticks: u32, pub score_target: u32,
    pub monument_hold_ticks: u32, pub relics_hold_ticks: u32, pub hill_hold_ticks: u32,
    pub hill_center: Tile, pub hill_radius: u16, pub hold: [u32; 8], pub hill_holder: Option<PlayerId> }
// World: pub victory: VictoryState, pub state: GameState, pub settings: MatchSettings, pub stats: [PlayerStats; 8],
//        pub treaty_ticks_left: u32, pub crown_unit: [Option<EntityId>; 8]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats { pub units_trained: u32, pub kills: u32, pub losses: u32, pub damage_dealt: u32,
    pub resources_gathered: [i64; 4], pub buildings_built: u32, pub buildings_lost: u32, pub techs: u32,
    pub pop_peak: u16, pub relics: u8 }
impl PlayerStats { pub fn score(&self) -> u32; }   // military = kills*20 + damage/50; economy = gathered/2000 + buildings*30;
    // technology = techs*40; society = pop_peak*2 + relics*50; score = sum (documented in DECISIONS)
```

`systems/victory.rs::run(world: &mut World) -> Option<SimEvent>`: no-op unless `state == Running`; every
20 ticks (tick % 20 == 0) evaluate, at tick 0 too:
- **Conquest**: a player is eliminated when they have no living buildings (complete or not) and no living
  units; if one player (or one allied team) remains → `Ended { winner: Some(p), condition: Conquest }`;
  everyone resigns → `Ended { winner: None }`. Teams: `World::team_of` / `allied` (phase 15/16).
- **Monument**: a player wins when their complete `great_monument` building has existed for
  `monument_hold_ticks` (10 min = 12_000) without dying (track per-player hold: any complete monument
  owned at tick end → hold += 1; no monument → hold resets to 0).
- **Relics**: a player holding all 5 deposited relics (count relics owned in `Player.relics`) for
  `relics_hold_ticks` wins.
- **Timed**: at `time_limit_ticks` (if non-zero) the highest `score()` wins (tie → `winner: None`).
- **ScoreTarget**: first to `score() >= score_target`.
- **Crown**: each player's monarch (`crown_unit[p]`); when it dies → that player is eliminated; last
  standing wins (Crown mode spawns the monarchs — see setup).
- **Hilltop**: the map centre `hill_center` within `hill_radius` tiles; the player who exclusively has
  units inside (no enemy units inside) for `hill_hold_ticks` (3 min = 3600) wins; `hill_holder` records
  who is holding, `hold[p]` its counter.
`SimEvent::Victory { winner: Option<PlayerId>, condition: VictoryCondition }, SimEvent::Eliminated
{ player: PlayerId }` are new events; the world stops accepting commands after Ended (apply returns false
for everything) but `step` keeps advancing ticks (so the client can keep drawing). Treaty:
`treaty_ticks_left` (minutes × 1200) counts down; while > 0 `World::hostile` returns false.

`systems/setup.rs`: `pub fn apply_settings(world: &mut World, settings: &MatchSettings, teams: &[u8])`:
`Player.pop_limit = settings.population`; `Player.era = settings.start_era`; sets `settings`,
`victory.condition`, time limits, hill at the map centre, `treaty_ticks_left`, `Player.team = teams[i]`,
reveal map → every tile `vision = 2`; end era: `research.rs` refuses era techs beyond `end_era`.
`pub fn apply_mode(world: &mut World, mode: GameMode)` (after settings, before the match):
- Skirmish: nothing.
- **Abundance**: every player gets 100 000 of each resource and all resource nodes ×3 amount (recompute
  remaining = max * 3 — regenerate at map gen time if simpler: multiply existing nodes' remaining/max by
  3); era 4 reachable regardless of end_era when mode = Abundance? no — "huge resources, Era IV possible"
  means just the resources; keep end_era.
- **Head Start**: `Player.era = 2` and each player gets a market-free economy: a hall, 6 extra settlers,
  a granary, a sawpit, 1 000 of each resource.
- **Nomad**: remove the starting hall and its 3 settlers; instead spawn 5 settlers scattered on random
  land tiles (deterministic rng), no hall.
- **Crown**: spawn one `monarch` unit per player next to their hall, store `crown_unit[p]`.
`apply.rs` `Command::Cheat { code }`: only when `settings.cheats`: 1 = +1000 of each resource,
2 = reveal the whole map for the issuer, 3 = instant research of every tech of the issuer's era, 4 = win
the game for the issuer. Otherwise ignored. Record the table in DECISIONS.

`systems/stats.rs::run(world, events)`: consume the tick's events: `Trained` → units_trained,
`Died` → losses (owner) and kills (by owner tracking in combat's `Dealt`/`Attacked`), `Dealt` →
damage_dealt, `Built` → buildings_built, `ResearchDone` → techs, gathering drops → resources_gathered
(event), `pop_used` sampled → pop_peak. Add `SimEvent::Deposited { player, res, amount }` in `gather.rs`.

### Post-game screen (child `postgame-ui`)
`crates/hf_client/src/screens/postgame.rs`: `pub struct PostGameData { pub stats: [PlayerStats; 8], pub
names: Vec<String>, pub score: [u32; 8], pub timeline: Vec<(u32, [u32; 8])> }` (timeline sampled every 10 s
from the client's own record of `score()`), `pub fn draw(&self, hover: Option<(f32,f32)>)` — a full-screen
table (player | military | economy | technology | society | score), a winner banner, and a simple timeline
graph (score per player over time: polyline per player in the player colour) with a "Save replay"/"Back to
menu" placeholder buttons; a pure helper `pub fn layout(data: &PostGameData, width: f32) -> Vec<(String,
f32, f32)>` tested headlessly for non-overlapping rows and the right number of lines.
Parent glue: when `state` becomes `Ended`, the app switches to the post-game screen (recording the
timeline while running); `--demo postgame`: a scripted 8-player end screen filled with synthetic stats →
`docs/screenshots/phase19.png`.
## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -30
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo postgame --frames 20 --screenshot docs/screenshots/phase19.png
```
Tests: each victory condition in isolation (Conquest by elimination, Monument after 12 000 ticks with the
monument rebuilt twice resets, Relics after the hold, Timed at the limit, ScoreTarget, Crown when the
monarch dies, Hilltop after 3 600 held ticks only when no enemy is inside), treaty blocks hostility and
expires, Abundance/HeadStart/Nomad/Crown start states, cheat codes only with cheats on, score weights.
