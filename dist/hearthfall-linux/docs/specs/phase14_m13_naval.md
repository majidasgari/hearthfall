# Phase 14 — M13 Naval (tasks 13.1–13.4)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 5.2 (fish), 5.3
(Harbor, Fish Trap), 5.4 (ships), 6 (layers).** Every message. No git commit/push.

Scope: 13.1 water pathing and Harbor; 13.2 fishing; 13.3 transport; 13.4 warships.

## Subagent split
Round 1 (batch): `naval-sim` → `crates/hf_sim/src/systems/naval.rs` + `crates/hf_sim/tests/naval.rs`;
`naval-combat` → ship combat additions in `crates/hf_sim/src/systems/projectile.rs` + `tests/naval_combat.rs`.
Round 2: `client-naval` → water/transport handling in `crates/hf_client/src/render/entities.rs`
(ships drawn at their water position; embarked units hidden) — small.
Parent: `apply.rs`/`world.rs`/`construct.rs` hooks, `can_place` for harbors, `spawn_point_for` for water,
`--demo naval` client demo, docs, final check.

## Closed contract

- **Harbor placement** (`world.rs::can_place`): a building whose `special` contains `shore_only` must have
  a footprint made only of water tiles (`Terrain::is_water`) and at least one land-passable tile in the
  8-neighbourhood ring around the footprint; all other buildings keep the phase-08 rule. `spawn_point_for`
  of a `shore_only` building = the centre of the nearest water tile around the footprint (deterministic:
  scan the ring in fixed order NE, E, SE, S, SW, W, NW, N and take the first passable-water tile).
- **Water pathing** already exists (phase 06 layer `Water` from the `ship` tag). Ships only accept Move
  orders/attacks whose destination is water-passable; a Move to a land tile → A* returns the closest
  water tile (existing behaviour).
- **Fishing** (`systems/naval.rs::run(world, events)`): a ship with special `fishing` and a `Gather` order on
  a water resource node (`deep_fish`, `fish_trap`) follows the same gather cycle as phase 07 (rate from
  the node def, carry cap from `unit_stat(Carry)`, drop-off = the nearest own building whose `dropoff`
  contains food — the Harbor) but can only gather when the node tile is within 1 tile. `shore_fish` is
  gathered by land settlers (a `shore_fish` node must sit on a tile adjacent to land; gather range as in
  phase 07). The Fishing Skiff builds traps: `Command::Build { units: [skiff], def: fish_trap, tile }` is
  accepted when the unit has special `build_trap` and the tile is water-passable on a `deep_fish` location
  or any water tile; the finished trap is a `fish_trap` building with a resource node of 700 food and
  `dropoff`-free (ships drop at the Harbor).
- **Transport** (`ferry`, `trade_barge`? no: `ferry` special `transport`): reuse garrison — `Command::
  Garrison { units, target: ferry }` boards land units on a ferry within 1 tile (capacity 10);
  `Command::Ungarrison { building: ferry }` unloads them at the nearest land-passable tile to the ferry
  (deterministic scan). Embarked units are hidden from rendering/combat (the phase-13 garrison machinery
  handles this: add `transport` buildings to the garrison-capable set: `garrison_cap = if special contains
  transport { 10 } else { def.garrison }`).
- **Warships** (`naval-combat`): the ship defs already carry range/reload/bonuses; add to the projectile
  table: ship arrows (`Arrow`, speed 1500), Fireship (`Fire`, speed 1200, splash 600, reload 250 ms),
  Gun Carrack (`Bullet`/`Boulder`-style, splash 500), Powder Raft: on reaching its target it removes itself
  and resolves a `PowderBurst` (splash 1200) hitting everyone except its owner's allies (it is a suicide
  ship: any Move within 1 tile of a hostile ship triggers it). Ships cannot attack land units unless
  their range covers them (projectiles hit whatever is at the landing point — existing splash logic).
  Torch: `trade_barge`/`ferry`/`fishing_skiff` never acquire targets (attack 0).
- **Trade** (Trade Wagon / Trade Barge gold by distance) is phase 15 (support systems) — not here.
## Tests (`naval.rs`, `naval_combat.rs`)
harbor can only be placed on water with land nearby; a fishing skiff gathers 220 food of `deep_fish` and
deposits at the Harbor; a fishing skiff builds a `fish_trap`, which becomes a 700-food node; a ferry carries
6 levy across a lake and unloads them on the far shore; a war galley kills a `fireship`-less target with
arrows; a `fireship` deals 110 damage on contact; a `powder_raft` destroys itself and damages neighbours; a
ship Move onto land goes to the nearest water tile; water paths never cross land (already in phase 06).
Demo `--demo naval`: a 48×48 map with a lake; player 0 harbor + 2 fishing skiffs + 1 war galley + 1 ferry
with 4 levy aboard; player 1 harbor + 1 war galley; gather + fight; print
`demo naval: p0 ships <n> p1 ships <m> food <f>`; screenshot `docs/screenshots/phase14.png`.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -30
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo naval --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase14.png
```
