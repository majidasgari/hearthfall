# Phase 07b — fixes from the opencode review (phase 07)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and this
file.** Same rules: no git commit/push, `./check.sh` green at the end, integers only. Three blocking items
and two small extras.

## 1. (blocking) a killed animal must become a stationary carcass
`systems/gather.rs` (both kill sites: goat/elk and the tusker) sets `resource.animal = false` and `hp = 0`
but leaves `unit.moving`, `route` and `path` as they were, and `movement::walker_layer` / `World::speed_of`
still treat any node with `is_animal()` as a walker — so an elk/goat that was fleeing keeps walking as a
carcass. Fix both sides:
- on every kill: `unit.moving = false; unit.route = Route::None; unit.path.clear();`
- movement / `speed_of` / separation must only move a node entity while `resource.animal == true`;
  `walker_layer` (or the planner filter) returns "not a walker" for a carcass.
Add a test: an elk that is fleeing (moving) is killed by a settler's Gather order; over the next 20 ticks
the carcass position does not change and its `moving` is false.

## 2. (blocking) gather must reset the route whenever it changes `dest`
`gather.rs::set_destination` only writes `dest`/`moving` and keeps the old `route`/`path`. When a fleeing
elk moves, the unit stays `Route::Pending(old goal)`, the planner rejects the new goal and
`movement/step.rs` falls through to straight-line movement through obstacles. Fix: whenever `dest` changes
in `gather.rs` (chasing a live animal, walking to a node, a drop-off change in `deliver`), also set
`route = Route::None`, `path.clear()` (as `herd::follow` already does). Add a test: an elk behind a cliff
wall is chased — the settler's path stays valid (no straight-line shortcut through cliffs) and it still
reaches the animal.

## 3. (blocking) tusker hit timing must count 40 ticks of contact, not `tick % 40`
`gather.rs:152` and `herd.rs:170` fire when `world.tick % 40 == 39`, so a unit that touches the tusker at
tick 38 is hit at tick 39 after one tick of contact. Replace the absolute-tick phase with a per-pair (or
per-unit-for-each-tusker) **contact counter stored in world state** (serializable, e.g. a small
`Vec<(EntityId /*tusker*/, EntityId /*unit*/, u16)>` in `World`, or a `contact_ticks: u16` on the tusker's
unit state keyed by the nearest target id — pick the simplest deterministic one and record it in
DECISIONS): the counter increments while the pair is within 1 tile, resets when they separate, and the hit
lands when the counter reaches 40, 80, 120 …
Test: a settler starts touching a tusker at tick 17 — the first damage lands at tick 57 (not 39), the second
at 97, and leaving range resets the count.

## 4. (do) two small extras
- `gather_helpers.rs`: `dx*dx + dy*dy` → `saturating_mul`/`saturating_add` like `Pos::dist_sq`.
- `hf_sim` test: settler vs tusker fight — 7 settler hits kill a 20-hp tusker while taking 4 damage per
  exchange, a dead settler emits `SimEvent::Died` and is removed, the surviving settler's Gather order
  continues on the carcass. Also strengthen `hf_client/tests/app_economy.rs` to assert the full
  `demo economy:` line with the real numbers after tick 9.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -12
cargo test -p hf_client 2>&1 | tail -8
```
