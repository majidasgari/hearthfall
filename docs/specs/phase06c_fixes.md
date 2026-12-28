# Phase 06c — second round of review fixes (phase 06)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and this
file.** Same rules: no git commit/push, `./check.sh` green at the end, integers only. Two blocking items.

## 1. (blocking) separation push must be the contract formula for every separated pair
`crates/hf_sim/src/systems/separation.rs` uses `SEPARATION_MAX_PUSH_BOTH_MOVING = 16` for pairs where both
units move. The closed contract (`docs/specs/phase06_m5_pathfinding.md`, 5.3) pins
`by = min(8, (350 - dist) / 4)` for every separated pair. Remove the 16 constant: every separated pair uses
`push = min(8, (350 - dist) / 4)` and each moving member of the pair moves by `push` (integer, along the
delta; zero delta → lower EntityId +x, higher −x, as before). Keep the rule that an idle unit is never
pushed (only moving units move).
Then run the 12-settler spread test with this formula. If 40 ticks is not enough for all pairs to reach
300 units apart, raise the tick count in that test (60, 80, … whichever the contract formula actually
needs), do NOT invent a bigger push, and record the chosen tick count in `docs/DECISIONS.md`.

## 2. (blocking) the stuck detector must skip entities that are not units
`movement.rs::run` builds `starts` from every entity with unit state and `moving == true`, and `stuck`
never checks `world.data.unit(entity.def).is_some()`. Entities whose def is missing or not a unit are
therefore mutated (`wait_ticks`, `repaths`, `route`, `order`) instead of being left untouched — that
contradicts the restored test `missing_or_non_unit_definitions_are_skipped` and the phase-05 contract
("entities whose definition is missing or is not a unit are left untouched").
Fix: only units with a valid `UnitDef` (`world.data.unit(entity.def).is_some()`) take part in planning,
movement, separation and the stuck detector — filter them out of `starts` (and/or check in `stuck`).
Strengthen `missing_or_non_unit_definitions_are_skipped` to assert the **full `UnitState`** (including
`wait_ticks`, `repaths`, `route`, `order`, `pos`) is byte-identical before and after at least 60 ticks of
`world.step` for those entities.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim --lib 2>&1 | tail -6
cargo test -p hf_sim --test pathing 2>&1 | tail -6
```
