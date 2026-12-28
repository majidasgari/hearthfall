# Phase 15 — M14 Support systems (tasks 14.1–14.5)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.4 (Chaplain,
Trade Wagon/Barge), 5.8 (support systems), 5.6 (Abbey techs).** Every message. No git commit/push.

Scope: 14.1 Chaplains; 14.2 Relics; 14.3 Market and tribute; 14.4 Trade; 14.5 Diplomacy.
Relics need a way to exist: `assets/data/maps.toml` is phase 17's; for now `World::spawn_relic(tile)` and the
client demo place 5 relics.

## Subagent split
Round 1 (batch): `chaplain` → `crates/hf_sim/src/systems/{heal,convert}.rs` (EXISTING file names from the
SPEC folder tree) + `tests/chaplain.rs`; `market` → `crates/hf_sim/src/systems/market.rs` + `tests/market.rs`;
`trade` → `crates/hf_sim/src/systems/trade.rs` + `tests/trade.rs`.
Round 2: `diplomacy` → `crates/hf_sim/src/systems/diplomacy.rs` + `tests/diplomacy.rs`.
Parent: `entity.rs` (ChaplainState fields), `world.rs` (relics, market state, diplomacy matrix, step order),
`apply.rs` (MarketBuy, MarketSell, Tribute, SetDiplomacy), consensus with existing `hostile()` call sites,
client demo, docs, final check.

## Closed contract

### 14.1 Chaplains — `systems/heal.rs`, `systems/convert.rs`
`UnitState` gains `pub faith_cd: u32`, `pub convert_progress: u32`, `pub carrying_relic: bool` (or a
`ChaplainState` sub-struct — keep UnitState flat).
- Heal (`heal.rs`): a unit with special `heal` (chaplain, hp 35, speed 700, range 8) with no convert in
  progress heals the most damaged friendly unit (same owner or ally) within 4 tiles (`def.range` not used
  for healing): +2 hp/s → integer accumulator: 1 hp per 10 ticks per target, capped at the target's max hp
  (`unit_stat(Hp)`), deterministic target choice (lowest hp ratio first, tie EntityId). No cost.
- Convert (`convert.rs`): a chaplain whose `target` is a hostile unit within range `8 * 1000` starts a
  conversion when `faith_cd == 0`: roll `world.rng.range(4000, 10000)` ms → `convert_progress = ms / 50`
  ticks; the target must stay within range (otherwise progress resets). On completion the target's `owner`
  becomes the chaplain's owner (`SimEvent::Converted { target, by }` new event); `faith_cd = 1200` ticks
  (60 s) — the chaplain cannot convert again until it reaches 0. Immunities: a `monarch`-tagged unit, any
  building, and any unit with the `siege` tag are immune unless the owner has the research
  `siege_conversion` / `building_conversion` respectively (phase 09 techs); a target whose owner has
  `steadfast_heart` resists (the attempt fails, faith_cd still consumed). Conversion is driven by the
  auto-target system: give a chaplain in `Order::Idle`/`Attack` a `target` of the nearest hostile unit in
  range 8 (military before civilians) — `target.rs` routes chaplains to `convert` instead of attack.
- `apply.rs`: `Command::Attack` on a chaplain targets for conversion; `Stop` clears.

### 14.2 Relics
`World::spawn_relic(&mut self, tile: Tile) -> Option<EntityId>`: a resource-less entity? No — an entity with
`def = DefId` of a new node? Relics are not in `resources.toml`: use a dedicated marker — `resource: Some(
ResourceState { node: <a new NodeDef `relic` added to resources.toml: yields = "gold"? no> })`. Cleanest:
add a 12th node `relic` to `resources.toml` (`yields = "gold"`, `amount = 0`, `rate = 20`, `blocks =
false`, `speed = 0`) and treat it specially in code (`key == "relic"`). 5 relics per map exist in demos.
- Pick-up: a chaplain with `Command::Gather { target: relic }` walks to it; within 1 tile the relic entity
  is removed, `carrying_relic = true`. A chaplain already carrying cannot pick another.
- Drop-off: a chaplain carrying a relic within 1 tile of an own Abbey (building with special
  `relic_dropoff`) deposits it: `carrying_relic = false`, the aspect adds to
  `Player.relics: u8`; every owned Abbey with a deposited relic gives `+0.5 gold/s` → per tick `relics *
  25` thousandths added to gold (500/20 = 25). If the Abbey dies the relic is lost (record in DECISIONS).
- Relic nodes are rendered as gold-ish (client, phase 11-like minimal change).

### 14.3 Market and tribute — `systems/market.rs`
`World.market: MarketState { pub price: [i32; 4] }` (global, thousandths of gold per 100 units of that
resource), starts `[100_000; 4]` (food index too; trading the same price model for all four).
- `Command::MarketBuy { res }`: requires an own complete `market` building; pay `price[res] * 13 / 10` gold,
  receive 100_000 of `res`; `price[res] = (price[res] + 3_000).min(9_999_000)`. More than affordable →
  ignored. `MarketSell { res }`: requires an own market; need ≥ 100_000 of `res`: subtract 100_000, add
  `price[res] * 7 / 10` gold, `price[res] = (price[res] - 3_000).max(20_000)`.
- `Command::Tribute { to, res, amount }`: amount > 0 (thousandths), sender has it: sender loses `amount`,
  receiver gets `amount * 7 / 10` (30 % tax), emits `SimEvent::Tribute { from, to, res, amount }`; neutral or
  enemy recipients allowed; ignored if `to` is not an active player or `to == sender`.

### 14.4 Trade — `systems/trade.rs`
Trade units (`special` contains `trade`: trade_wagon 1000, trade_barge 1300): after a `Command::Gather
{ target: market_or_harbor }` (any own market/harbor for that unit type: wheeled → building `market`,
ship → building `harbor`) they shuttle: from the own market to the nearest allied-or-own market that is not
the starting one (tie EntityId), then back; on arrival at the far market: `gold += distance_tiles * 300`
thousandths where distance_tiles = Chebyshev tile distance between the two markets (min 10 tiles); returns
to the home market and repeats. Without an allied market the trip yields nothing (goes back). Diplomacy
matters: only markets whose owner is allied (`World::allied`) or the same owner count. Trade journeys use
the normal movement/pathfinding.

### 14.5 Diplomacy — `systems/diplomacy.rs` + `world.rs`
`World.diplomacy: [[Relation; 8]; 8]` (default: everyone hostile; `diplomacy[a][b] == diplomacy[b][a]`
enforced), `World::relation(a, b)`, `World::allied(a, b)`, `World::hostile(a, b)` (replaces the phase-10
placeholder everywhere: combat, targeting, projectiles). `Command::SetDiplomacy { to, relation }`: sets
both directions; only the diplomacy between the issuer and `to` may change; a `Relation::Enemy` after
`Ally` makes them hostile again. Allied vision: `vision.rs` marks tiles visible for the player **and** for
all allies when the owner has the `cartography` tech (phase 09), otherwise only own. Relics gold, trade
eligibility and allied victory (phase 19) read `allied`.

## Tests
chaplain heals 2 hp/s (1 hp per 10 ticks) and stops at max hp; conversion takes a value in 4000..=10000 ms
of ticks, resets when the target leaves range, sets faith_cd 1200, converts the owner and fires `Converted`;
siege/building/monarch immunity and the siege_conversion/building_conversion exceptions; steadfast_heart
resists. Relic pickup/deposit, abbey gold +25 thousandths/tick per relic. Market buy/sell prices and clamps
(true: 100_000 → price 103_000 → cost 133_900 for a buy), tribute 30% tax. Trade wagon trip yields
distance × 300 gold and repeats. Diplomacy: two-way, hostile/allied checks, SetDiplomacy changes combat
targeting, `cartography` shares vision.
Demo `--demo support`: chapel + abbey + market + 2 chaplains + a relic + trade wagon; print
`demo support: gold <g> relics <r> converted <c> price <p>`; screenshot `docs/screenshots/phase15.png`.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -30
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo support --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase15.png
```
