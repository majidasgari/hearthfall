# Phase 18 — M17 AI (tasks 17.1–17.6)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC section 7 (all), 11
(tests/performance), 5.1–5.4.** Every message. No git commit/push. The AI lives in `hf_ai` (determinism
lints: no floats, no HashMap, no threads), acts ONLY through `Command`s, and reads ONLY what its player can
see (except `AiDifficulty::Brutal`, which may cheat; note that in the UI text).

Scope: 17.1 gather and build houses; 17.2 build orders and eras; 17.3 army and attacks; 17.4 defense and
counters; 17.5 naval; 17.6 difficulty levels. **Done when** Standard reaches Era III and attacks, and Hard
beats Easy in most of 20 `ai_match` runs.

If a task is too large for one session, split it into `17.x.a/b` in PROGRESS first and do the first part.

## Subagent split
Round 1 (batch): `ai-eco` → `crates/hf_ai/src/{state,economy,build_order}.rs` + `crates/hf_ai/tests/economy.rs`
+ `assets/data/build_orders.toml`; `ai-army` → `crates/hf_ai/src/{military,scout}.rs` + `tests/army.rs`.
Round 2 (batch): `ai-naval-diff` → `crates/hf_ai/src/{naval,difficulty}.rs` + `tests/difficulty.rs`;
`ai-match-tool` → `crates/hf_tools/src/bin/ai_match.rs` + `crates/hf_tools/tests/ai_match.rs`.
Parent: `hf_ai/src/game.rs` (ais, staggered thinking every 10 ticks), `hf_ai/src/lib.rs`, `hf_ai/Cargo.toml`,
`assets/data/build_orders.toml` wiring, docs, final check.

## Closed contract

```rust
// difficulty.rs
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiDifficulty { Novice, Easy, Standard, Hard, Brutal }
impl AiDifficulty {
    pub fn think_interval_ticks(self) -> u32;   // Novice 80, Easy 50, Standard 30, Hard 20 (must divide 10 multiples), Brutal 10
    pub fn reaction_ticks(self) -> u32;         // delay before reacting to attacks/scouting info: 200/120/60/30/10
    pub fn use_fog(self) -> bool;               // true for all but Brutal
    pub fn harvest_bonus_permille(self) -> u32; // 1000 for all but Brutal = 1200
    pub fn skill(self) -> u8;                   // 0..=4 used for build-order strictness and micro
}
// state.rs
#[derive(Clone, Debug)]
pub struct AiState { pub player: PlayerId, pub difficulty: AiDifficulty, pub plan: BuildPlan,
    pub last_think_tick: u32, pub attacked_at: Option<u32>, pub scout_done: bool,
    pub enemy_seen: Vec<(DefId, u16)>,  /* only entities this AI actually saw (fog-aware) */ pub phase: AiPhase }
pub enum AiPhase { Opening, Growing, Attacking, Defending, Resigned }
// game.rs
pub struct Game { pub world: World, pub ais: Vec<AiState> }
impl Game {
    pub fn new(seed: u64) -> Self;                                  // no AIs (phase 05 behaviour kept)
    pub fn with_ais(mut self, ais: Vec<(PlayerId, AiDifficulty)>) -> Self;
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>);
    // 1) every AI whose (tick % 10 == player_index) and (tick - last_think >= think_interval) thinks:
    //    AiState -> Vec<Command> appended to a local cmd list (submitted as that AI's player);
    // 2) self.world.step(&all_cmds_in_order_of_player_id, events)
}
```
AI commands are ordered by player id (deterministic) and appended after the network commands of the same
player if any. AI must never mutate the world directly. Fog: with `use_fog` the AI may only issue commands
about entities whose tile is visible to it (`World::is_visible`) — its own entities always.

### Behaviour (17.1–17.6)
- **economy balancer** (`economy.rs`): each think, assign idle settlers: keep a target ratio of gatherers
  per resource (food 45 %, timber 35 %, gold 15 %, stone 5 %, adjusted by the plan and by what is needed
  for the next building/tech), pick the nearest visible resource node of that kind (own drop-off aware),
  send `Gather`; repair/replace destroyed drop-off buildings; build houses (cottage) when pop headroom
  < 3; build farms (field) for food when the plan says so; spend down to 0 resources on the plan.
- **build orders** (`build_order.rs`, data in `assets/data/build_orders.toml`):
  ```toml
  [[plan]]
  id = "standard_fast_iii"
  difficulty = "standard"           # or "any"
  steps = [
    { build = "cottage", at = 2 },  # at = settlers assigned / town size threshold
    { build = "granary", at = 3 }, { build = "sawpit", at = 4 }, { build = "barracks", at = 5 },
    { build = "archery_yard", at = 8 }, { build = "stables", at = 10 }, { research = "era_2", at = 12 },
    { build = "forge", at = 14 }, { build = "market", at = 16 }, { research = "era_3", at = 20 },
  ]
  ```
  The plan advances when the step is done (building exists/research completed) and the threshold reached;
  the AI builds at valid tiles near its hall (`World::can_place`), sending `Build` with its nearest
  settler(s), `Research` for eras at the hall, and `Train` settlers at the hall to keep the villager count
  growing to the plan's target.
- **scout** (`scout.rs`): the starting outrider explores (`auto_scout`): a deterministic spiral/waypoint
  walk; recording seen enemy entities into `enemy_seen`.
- **military/attack** (`military.rs`): train a mix from the plan (levy/spear/bowman/cavalry/rams as
  buildings allow), group them, `AttackMove` toward the enemy base (a seen enemy building; else the map
  centre) when the army reaches the wave threshold (Standard: 8 units, Hard: 10), retreat when losing,
  build towers/keep at home, counter-unit choice from `enemy_seen` (mostly archers → cavalry/javelineers;
  mostly cavalry → spears). Defense: on `SimEvent::Attacked` of an own entity, after `reaction_ticks`
  gather nearby military and `Attack` the attacker; TownBell when settlers are attacked near the hall.
- **naval** (`naval.rs`): when the map has water near the start (harbor placeable): build a harbor, a
  fishing skiff, later a war galley; fight enemy ships with a small squadron.
- **victory reactions**: build the Great Monument in era IV when ahead; take relics with a chaplain when
  an abbey exists and a relic is seen; resign when the AI has no hall and no settlers (or < 2 units and no
  production buildings) for 60 s.
- **difficulty**: Novice/Easy idle more, skip steps of the plan, have no counter choice, delayed reactions;
  only Brutal gets `harvest_bonus_permille` (apply as extra resource income on its gathering drops —
  implement inside `Game::step` right before `world.step` for Brutal owners by adding the bonus to the
  player's resources when a `Deploy`-free drop… simplest: every 20 ticks add `(gold/food/timber/stone
  income * 0.2)` — instead compute from `events`: on `SimEvent::Deposited`? if no such event, add a flat
  `+20 permille` to the gather amounts by storing `Player.harvest_bonus_permille` and applying it in
  `gather.rs` as part of the carry deposit — add `Player.harvest_bonus_permille: u32` (1000) and multiply
  deposits by it; the AI sets its own player's field to 1200 at start when Brutal. Document it in UI text
  later.) `Game::with_ais` sets it.

### `ai_match` tool (child `ai-match-tool`)
`crates/hf_tools/src/bin/ai_match.rs` (hf_tools deps hf_ai, hf_sim, hf_data, hf_mapgen):
`ai_match --a <difficulty> --b <difficulty> --matches <n> --seed <s> [--map <name>] [--size <n>] [--max-ticks
<n>] [--report <file>]` → runs n headless matches with different seeds on a generated map (phase 17; until
mapgen is mergeable use a flat 96×96 map with the standard start from `hf_mapgen` if available), each with
a Hall + 3 settlers each and the AI; ends when one side has no hall & no settlers or at max ticks (winner =
higher score proxy: units+buildings count); prints one line per match `match <i> seed <s> winner <a|b|draw>
ticks <t>` and a final `ai_match: a <wa> b <wb> draws <d>`; the report file gets the same plus per-AI era
reached and first attack tick. Tests (`hf_tools/tests/ai_match.rs`): 2 short matches run headless under a
time budget; the tool exits 0.
**Acceptance for 17.6**: run `ai_match --a hard --b easy --matches 20 --seed 100` → hard wins > 10; and a
Standard run reaches Era III and issues an AttackMove (the report prints `era_reached 3 attack_tick <t>`).
Keep the 20-match run under ~3 minutes in release (`cargo run --release -q -p hf_tools --bin ai_match -- ...`).

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_ai 2>&1 | tail -20
cargo run --release -q -p hf_tools --bin ai_match -- --a standard --b easy --matches 3 --seed 1 --report /tmp/ai_report.txt
cargo run --release -q -p hf_tools --bin ai_match -- --a hard --b easy --matches 20 --seed 100
```
Paste both ai_match outputs in the report.
