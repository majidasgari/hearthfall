# Phase 11 — M10 Vision (tasks 10.1, 10.2)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.8 (Vision),
9 (minimap).** Every message. No git commit/push. Integers only.

Scope: 10.1 fog of war; 10.2 minimap fog and pings.

## Subagent split
Round 1: `vision-sim` → `crates/hf_sim/src/systems/vision.rs` + `crates/hf_sim/tests/vision.rs`.
Round 2: `client-fog` → `crates/hf_client/src/render/fog.rs` + minimap fog in `render/minimap.rs`.
Parent: `player.rs` (vision grid), `world.rs` (step wiring, query helpers), client glue + `--demo fog`, docs.

## Closed contract

`player.rs`: `Player { /* ... */ pub vision: Vec<u8> }` — `w*h` bytes, `0` unexplored, `1` explored, `2`
visible, row-major `y*w + x`; empty until the first vision pass.

`systems/vision.rs`:
```rust
pub const VISION_INTERVAL_TICKS: u32 = 4;
pub fn run(world: &mut World);   // called from World::step when tick % 4 == 0
```
Behaviour: for every active player in order: every `2` becomes `1`; then for each entity owned by that
player (units, buildings, resource nodes owned by the player like fields) with a sight value `s` (unit →
`unit_stat(owner, def, SightTiles)`; building → `def.sight`; node → 0) mark every tile `t` with
`chebyshev(t, entity tile) <= s` as `2` (and never downgrade `2`). Sight 0 entities reveal nothing.
Vision is per player; allied shared vision (Cartography) is phase 15 — not now.
`world.rs` helpers:
```rust
pub fn is_visible(&self, p: PlayerId, t: Tile) -> bool;   // 2
pub fn is_explored(&self, p: PlayerId, t: Tile) -> bool;  // 1 or 2
pub fn reveal_owner_tiles(&mut self, p: PlayerId, center: Tile, radius: i32);   // test helper: marks 2 (and 1)
```
`World::step` order: … → construct → production → research → combat → projectile → death → **vision (when
tick % 4 == 0)** → tick++ (projectile/combat hooks are phase 10's; wire vision last before the tick bump).

`hf_sim/tests/vision.rs`: a unit with sight 5 at tile (10,10) makes exactly the 11×11 Chebyshev square
visible (121 tiles) and nothing outside; after it moves 20 tiles away the old square is `1` and the new is
`2`; two players' visions are independent; `run` only fires on tick % 4 == 0 through `World::step`.

## Client (child `client-fog` + parent glue)

`render/fog.rs`:
```rust
pub fn draw_fog(world: &World, me: PlayerId, cam: &Camera, vp: (f32, f32));
// for every tile in cam.visible_tiles(vp): visibility 0 -> fill the tile diamond with (0.02,0.02,0.03,1.0);
// 1 -> (0.02,0.02,0.03,0.55); 2 -> nothing. Same diamond geometry as render/terrain.rs (no gaps).
pub fn entity_visible(world: &World, me: PlayerId, id: EntityId) -> bool;
// own entities always; others only when their tile is visible to `me`.
```
`render/minimap.rs`: add `pub fn draw_fog(&self, world: &World, me: PlayerId, cam: &Camera, vp: (f32, f32))`
(or fold fog into the existing draw) — unexplored tiles black, explored tiles multiplied by 0.45, visible
tiles unchanged; fog is drawn over the terrain pixels only (not over the viewport rectangle). Add pings:
`pub fn draw_pings(&self, pings: &[Pos])` drawing a white/coloured 4 px ring at the normalised position of
each ping for 1.5 s.
Parent glue in `app.rs`: draw `fog::draw_fog` after terrain and before entities; entity drawing skips
entities where `!entity_visible` (enemy buildings in explored-but-not-visible tiles are remembered
client-side in `BTreeMap<EntityId, (DefId, Pos)> last_seen` the last time they were visible and drawn dimmed
with alpha 0.4 when the tile is explored); `P` key (or the existing ping path from phase 10 alerts) adds a
ping at the tile under the cursor; the minimap draws fog and pings. New demo `--demo fog`: 48×48 map,
Player 0: hall at (8,8) + 3 settlers + 2 outriders; Player 1: hall at (34,34), 2 levy, 1 watchtower at
(24,24); script: outriders Move toward the middle so vision reveals the tower; print
`demo fog: visible <v> explored <e> total <t>` counting tiles for PlayerId(0). Screenshot
`docs/screenshots/phase11.png` with `--frames 600 --fixed-dt 50`.
