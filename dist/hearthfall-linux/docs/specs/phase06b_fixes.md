# Phase 06b — fixes from the opencode review (phase 06)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and this
file.** Same rules as before: no git commit/push, `./check.sh` green at the end, integers only.

The independent review of phase 06 returned CHANGES REQUIRED. Fix all five items below, in this order,
and paste the final `./check.sh` tail plus the list of tests you added/restored in your report.

## 1. (blocking) `crates/hf_net/tests/local_session.rs` — the phase-05 assertions were weakened
`ARRIVAL_RADIUS = 500` and `MAX_TICK_MOVE = 945` replaced the phase-05 contract (`pos == TARGET`, at most
`SETTLER_STEP = 45` units moved per tick). Restore the strict assertions and fix the scenario instead:
give the four settlers **four distinct targets** (at least 3000 position units apart, all on open grass)
in the same `submit(vec![Move…, Move…, Move…, Move…])`, then assert for every unit: no displacement in
turns 0–1, first displacement on the first tick of turn 2, **exactly `pos == target` and `order ==
Order::Idle`** on arrival, and **`moved <= 45`** (no `ARRIVAL_RADIUS`, no `MAX_TICK_MOVE`, no slack).
Keep the checksum-every-100-ticks determinism part unchanged.

## 2. (blocking) movement: step must carry across waypoints, and separation must not move an arrived idle unit
To make the phase-05 movement facts true again with path following: when a unit reaches `path[0]` with
movement left over from this tick's `step` (`def.speed / 20`), pop the waypoint and continue toward the
next one in the SAME tick with the remaining step (loop until the step is spent, the path is empty, or
`dest` is reached) — so a unit walking a collinear path of tile centres advances exactly `step` per tick on
every tick, including the ticks where it crosses a tile boundary.
Separation: a pair is only separated when **at least one of the two units is moving** (as the contract
says); an idle unit that has arrived at its `dest` must not be pushed, so `pos == dest` stays exact. Drop
the special idle–idle stack push (`IDLE_STACK_PUSH`). Adapt the 12-settler separation test to the contract:
spawn 12 settlers on one tile, give all 12 a `Move` to the same point 10 tiles away, run 40 ticks, then
`Stop` them and assert the pairwise distance is at least 300 (they spread while moving), and that after
`Stop` none of them moves again.

## 3. (blocking) restore the six deleted phase-05 movement tests in `crates/hf_sim/src/systems/movement_tests.rs`
They existed at `HEAD:crates/hf_sim/src/systems/movement.rs` with these names; recreate them with the new
API (`dest`/`moving`/`route`, `world.step`) and the same exact numbers:
`settler_moves_45_per_tick_east_and_keeps_move_order`, `reaching_target_clamps_pos_sets_idle_and_faces_old_delta`,
`diagonal_move_uses_integer_formula_and_faces_southeast`, `idle_units_and_entities_without_unit_state_are_untouched`,
`missing_or_non_unit_definitions_are_skipped`, `identical_worlds_step_identically`. Use an obstacle-free map
so the path is the collinear tile-centre line (item 2 makes it exactly 45 per tick / the same diagonal
integer formula). If a fact from the old test no longer applies, keep the name and assert the closest true
statement, and say so in the report.

## 4. (blocking) `Route::Path` with an incomplete path must stop at the last reachable tile
`PathQueue::process` returns `complete`; `movement.rs` ignores it today. Pass it into `apply_path`: when
`complete == false`, the unit follows the path to its last waypoint and then **stops** (`moving = false`,
`route = Route::None`, and `order = Order::Idle` for `Order::Move`) — it must never fall back to walking
straight at an unreachable `dest` through a cliff. Add a test: a unit inside a cliff pocket ordered to a
tile outside the pocket walks to the closest reachable tile, stops there, and never occupies a blocked
tile; also test the flow-field path (`Route::Flow`) with an unreachable goal.

## 5. (blocking) `separation.rs` — after `repaths >= MAX_REPATHS` also set `route = Route::None`
And add the assertion to `stuck_units_repath_and_eventually_give_up`.

## 6. (also do) flow-field cache eviction must not strand `Route::Flow` units
`plan` only handles `route == Route::None`, so a unit whose flow field was evicted from the 8-entry cache
never gets it back and degrades to straight-line movement. In `plan`, for every unit with
`route == Route::Flow(goal)`, make sure the field still exists (recompute + re-insert if missing) — or
re-request a path. Add a test with 9 distinct flow groups (9 × 8 units) moving at once: after 200 ticks
every unit is still making progress toward its own goal (none fell back to a straight line through the
wall in its way).

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_net 2>&1 | tail -10
cargo test -p hf_sim 2>&1 | tail -20
```
