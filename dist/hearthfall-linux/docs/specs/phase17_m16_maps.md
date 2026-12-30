# Phase 17 — M16 Maps (tasks 16.1–16.9)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 5.10 (map types,
terrain, starting set), 6 (layers).** Every message. No git commit/push. Integer-only generator (no floats,
no HashMap, no Instant — hf_mapgen has the determinism lints).

Scope: 16.1 generator core and fairness test; 16.2–16.9 one map type per task. 8 maps: Open Plains,
Deepwood, Islands, Twin Rivers, Great Lake, Walled Holds, Highlands, Coastline; sizes 120/144/168/200/220/240.

## Subagent split
Round 1: `mapgen-core` → `crates/hf_mapgen/src/{lib,noise_int,placement,fairness}.rs` + `tests/core.rs`.
Round 2 (batch): `maps-a` → `crates/hf_mapgen/src/maps/{open_plains,deepwood,islands,twin_rivers}.rs` +
`tests/maps_a.rs`; `maps-b` → `crates/hf_mapgen/src/maps/{great_lake,walled_holds,highlands,coastline}.rs` +
`tests/maps_b.rs`; `fairness-test` → `crates/hf_mapgen/tests/fairness.rs` (all 8 × every size × 2/4/8
players).
Parent: `hf_mapgen/Cargo.toml` (deps hf_core, hf_data, hf_sim), `maps/mod.rs`, `spawn_world` helper,
client `--demo maps`/`--map/--players/--seed` flags, docs, final check.

## Closed contract

`noise_int.rs`: `pub fn hash2(seed: u64, x: i32, y: i32) -> u32` (splitmix64-style integer hash),
`pub fn value_noise(seed: u64, x: i32, y: i32, scale: i32) -> u32` (0..=1000, integer bilinear
interpolation between lattice hashes), `pub fn fbm(seed: u64, x: i32, y: i32, base_scale: i32, octaves: u8)
-> u32` (0..=1000). All deterministic; tests: same input twice equal, distribution roughly spread.

`placement.rs`: circle placement of `n` starts evenly around the map centre (radius = 35 % of the smaller
side), `order_starts_for_teams(n, teams: &[u8]) -> Vec<usize>` so that teammates are adjacent around the
circle; `carve_area(map, center, radius, terrain)`; `scatter_line`/`place_cluster` helpers (deterministic
via `hash2`); `carve_river(map, from, to, width, terrain)`; `flood_fill` connectivity check on a passability
predicate.

`lib.rs`:
```rust
pub const MAP_NAMES: [&str; 8] = ["open_plains", "deepwood", "islands", "twin_rivers", "great_lake",
                                   "walled_holds", "highlands", "coastline"];
pub const SIZES: [u16; 6] = [120, 144, 168, 200, 220, 240];
pub struct StartArea { pub center: Tile, pub nodes: Vec<(&'static str, Tile)> }   // node keys from resources.toml
pub struct GeneratedMap { pub map: Map, pub starts: Vec<StartArea>, pub relics: Vec<Tile> }
pub fn generate(name: &str, size: u16, players: u8, seed: u64, teams: &[u8]) -> Option<GeneratedMap>;
// None on unknown name/size/player count (1..=8). teams may be empty (everyone their own team).
pub fn spawn_world(g: &GeneratedMap, seed: u64, players: &[PlayerId]) -> World;
// World::new(seed) with the generated map moved in, then for each start: spawn_resource for each node,
// spawn the start set: 1 hall (PlayerId p) + 3 settlers + 1 outrider + relics (as in phase 15: 5 `relic`
// nodes at g.relics) — the Hall's position must be placed on a free, land-passable area the generator
// reserved (`StartArea.center`), settlers around it on land tiles, the Outrider near it.
```
Starting set per player (SPEC 5.10): 6 goats, 2 tuskers, 6 berry bushes, 2 gold patches, 2 stone patches,
3 woodlines (a woodline = at least 6 `tree` nodes in a line/cluster). A patch = at least 2 nodes of that
kind adjacent. The generator places them near the start (within ~6–12 tiles), never on the Hall footprint
or within 2 tiles of the centre, on land-passable tiles (trees/gold/stone block later, so leave a 1-tile
walkable ring around the start).
Fairness invariants (checked for every map name × size × players 2/4/8): identical seed → identical
`Map` bytes; different seed → different; every start has exactly the SPEC starting set; on every map
the starts are land-connected (BFS over land-passable tiles) except `islands` where each island is
land-connected and islands are connected via shallows (amphibious BFS); pairwise start distances within
±15 % of each other; `relics.len() == 5` on distinct passable tiles, none within 8 tiles of a start.
Terrain must only use the 8 `Terrain` values; elevation 0..=7.

Map recipes (as specified by SPEC 5.10, your own numbers; keep them recognisable):
- `open_plains`: mostly Grass with a few Dirt patches, scattered small forests, gentle elevation.
- `deepwood`: dense forest (large connected Tree areas), small clearings, a few Dirt paths.
- `islands`: 1 island per player (Grass + Sand rim) separated by Shallows and DeepWater, one small
  shared central island with the relics.
- `twin_rivers`: two rivers (Shallows + DeepWater) crossing the map, 2–3 fords (Road or Shallows).
- `great_lake`: a large DeepWater lake in the middle (Sand shore, Shallows rim) with land around.
- `walled_holds`: each start ringed by Cliff except one 3-tile gap; a central plateau with the relics.
- `highlands`: elevation hills (up to 7) with Snow caps, Dirt valleys, scattered forests.
- `coastline`: sea (DeepWater + Shallows) along one edge, a Sand beach, land on the rest.

## Client
`--demo maps` (and `--map <name> --players <n> --seed <s> --size <n>` flags): generate and show the map in
the iso renderer (terrain + resources as coloured dots or the resource sprites from the atlas if the
keys exist), print `demo maps: <name> <size> starts <n> relics 5 land_connected <yes|no>`; screenshot
`docs/screenshots/phase17.png` with the chosen default (`--map great_lake --players 4 --size 168 --cells 8`? keep
`--frames 20`).

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_mapgen 2>&1 | tail -20
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo maps --map great_lake --players 4 --size 168 --frames 20 --screenshot docs/screenshots/phase17.png
```
