# Phase 03 — M2 Window and map (tasks 2.1, 2.2, 2.3)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC
sections 4.1, 4.2, 5.10 (terrain list) and 9 (client).** Applies to every message of this session. No
git commit/push. Floats are allowed in `hf_client` only; everything in `hf_sim` stays integer.

## Scope

- 2.1 Window, main loop with fixed 20 Hz accumulator, FPS counter.
- 2.2 Isometric terrain, camera pan (keys, edges, drag) and zoom. **Done when** clicking highlights the
  correct tile.
- 2.3 Minimap.

## Verified environment facts (do not re-derive)

- `macroquad = "=0.4.16"` with feature `audio` is already a workspace dependency: in
  `crates/hf_client/Cargo.toml` write `macroquad = { workspace = true }`, plus
  `hf_core = { path = "../hf_core" }` and `hf_sim = { path = "../hf_sim" }`.
- The client builds and runs headless on this box:
  `xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- <args>` renders with llvmpipe.
- **`get_screen_data()` must be called in the same frame after drawing and BEFORE `next_frame().await`** —
  called after the swap it returns an all-black image under Xvfb (probed). `Image::export_png(path)`
  writes an upright PNG. `Image::gen_image_color(w: u16, h: u16, color)`, `image.set_pixel(x: u32, y: u32, color)`,
  `Texture2D::from_image(&img)`, `tex.set_filter(FilterMode::Nearest)`.
- `get_frame_time() -> f32` (seconds), `get_fps() -> i32`, `screen_width()/screen_height() -> f32`,
  `mouse_position() -> (f32, f32)`, `mouse_wheel() -> (f32, f32)`, `is_mouse_button_pressed(MouseButton::Left)`,
  `is_mouse_button_down(...)`, `is_key_down(KeyCode::Left)`, `is_key_pressed(...)`.
- Window conf: `fn window_conf() -> Conf { Conf { window_title: "Hearthfall".into(), window_width: 1280,
  window_height: 720, window_resizable: true, ..Default::default() } }` and
  `#[macroquad::main(window_conf)] async fn main()`. Window size may be overridden from `--size WxH`
  (args are readable inside `window_conf()`).

## Parallel split with subagents (do this)

Round 1 — start both children in one batch:

| child | owns (only these files) |
|---|---|
| `simmap` | `crates/hf_sim/src/map.rs` |
| `isocam` | `crates/hf_client/src/{iso,camera,timing}.rs` |

Round 2 (after both report finished) — start one child while you write the glue:

| child | owns (only these files) |
|---|---|
| `terrain` | `crates/hf_client/src/render/{terrain,minimap}.rs` |

Parent (you) owns: `crates/hf_sim/src/world.rs` (add `pub map: Map` to `World`, `World::new(seed)` →
`Map::new(64, 64, Terrain::Grass)`; keep the determinism test green), `crates/hf_sim/src/lib.rs`,
`crates/hf_client/Cargo.toml`, `src/{main,app}.rs`, `src/render/mod.rs`, `tests/screenshot.rs`,
`docs/DECISIONS.md`, `PROGRESS.md`, and the final `./check.sh`.
Only add the minimum lines to `hf_sim/src/lib.rs` for the new module (`pub mod map;` + re-export
`Map`, `Terrain`) — do not restructure phase-02 code.

## Closed API contract

### `hf_sim::map` (integer, serde)

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain { Grass = 0, Dirt, Sand, Snow, Shallows, DeepWater, Road, Cliff }
impl Terrain {
    pub const ALL: [Terrain; 8];
    pub fn as_u8(self) -> u8;
    pub fn from_u8(v: u8) -> Option<Terrain>;
    pub fn is_water(self) -> bool;      // Shallows | DeepWater
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map { /* w, h, terrain: Vec<Terrain>, elevation: Vec<u8>, row-major y*w+x */ }
impl Map {
    pub fn new(w: u16, h: u16, fill: Terrain) -> Self;        // elevation all 0
    pub fn width(&self) -> u16;
    pub fn height(&self) -> u16;
    pub fn in_bounds(&self, t: Tile) -> bool;
    pub fn terrain(&self, t: Tile) -> Option<Terrain>;        // None out of bounds — never panics
    pub fn elevation(&self, t: Tile) -> Option<u8>;           // None out of bounds
    pub fn set_terrain(&mut self, t: Tile, v: Terrain) -> bool;   // false out of bounds
    pub fn set_elevation(&mut self, t: Tile, v: u8) -> bool;      // clamps v to 0..=7, false out of bounds
}
```
Tests in `map.rs`: bounds, set/get round trip, out-of-bounds `None`/`false`, negative-free `Tile`
arithmetic, postcard round trip of a small map.

### `hf_client::iso`

```rust
pub const TILE_W: f32 = 64.0;
pub const TILE_H: f32 = 32.0;
pub fn pos_to_iso(px: i32, py: i32) -> (f32, f32);        // ((px - py) as f32 * 0.032, (px + py) as f32 * 0.016)
pub fn iso_to_pos(sx: f32, sy: f32) -> (f32, f32);        // ((sx / 32.0 + sy / 16.0) * 500.0, (sy / 16.0 - sx / 32.0) * 500.0)
pub fn tile_center_iso(t: Tile) -> (f32, f32);            // pos_to_iso(t.x*1000 + 500, t.y*1000 + 500)
pub fn tile_at_iso(sx: f32, sy: f32) -> Tile;             // floor(iso_to_pos / 1000), clamped to >= 0
pub fn diamond_points(cx: f32, cy: f32) -> [(f32, f32); 4];  // top, right, bottom, left: (cx,cy-16) (cx+32,cy) (cx,cy+16) (cx-32,cy)
pub fn terrain_color(t: Terrain) -> Color;                // palette below
```
Palette (sRGB 0..1 floats, write them as `Color::new(r, g, b, 1.0)`): Grass (0.29,0.48,0.23) · Dirt
(0.48,0.36,0.23) · Sand (0.79,0.71,0.48) · Snow (0.91,0.93,0.95) · Shallows (0.24,0.49,0.66) · DeepWater
(0.14,0.29,0.42) · Road (0.54,0.52,0.47) · Cliff (0.35,0.35,0.33).

Tests in `iso.rs`: for every tile in a 24×24 area and 9 sample points inside its diamond (centre and
centre ± 20 px on each axis), `tile_at_iso(tile_center_iso(t) + (dx, dy)) == t`; `pos_to_iso`/`iso_to_pos`
round trip within 1.0 position unit; `tile_at_iso` never returns a negative coordinate.

### `hf_client::camera`

```rust
pub struct Camera { pub x: f32, pub y: f32, pub zoom: f32 }   // (x, y) = iso-space point shown at the screen centre
impl Camera {
    pub fn new(x: f32, y: f32) -> Self;                                     // zoom 1.0
    pub fn screen_of(&self, iso: (f32, f32), vp: (f32, f32)) -> (f32, f32); // ((iso.0-x)*zoom + vp.0/2, (iso.1-y)*zoom + vp.1/2)
    pub fn iso_of_screen(&self, s: (f32, f32), vp: (f32, f32)) -> (f32, f32);
    pub fn tile_under(&self, s: (f32, f32), vp: (f32, f32)) -> Tile;       // clamp result to >= 0
    pub fn zoom_at(&mut self, s: (f32, f32), vp: (f32, f32), factor: f32); // zoom clamped to 0.5..=2.0; the iso point under the cursor stays under the cursor
    pub fn pan_iso(&mut self, dx: f32, dy: f32);                           // move the camera centre by (dx, dy) iso units
    pub fn focus_tile(&mut self, t: Tile);                                 // centre on tile_center_iso(t)
    pub fn visible_tiles(&self, vp: (f32, f32)) -> (Tile, Tile);           // inclusive conservative tile bounds of the viewport, min clamped to 0
}
```
Tests: `screen_of(iso_of_screen(p)) == p` for several camera states; `zoom_at` keeps `tile_under(cursor)`
identical before/after for a cursor over a tile; zoom clamp; `visible_tiles` covers all four screen
corners (`tile_under(corner)` lies inside the returned bounds).

### `hf_client::timing`

```rust
pub struct FixedClock { pub speed_permille: u32, pub tick: u32, /* acc_ms */ }
impl FixedClock {
    pub fn new() -> Self;                       // speed_permille 1000, tick 0
    pub fn advance(&mut self, dt_ms: u32) -> u32;  // acc += dt_ms * speed_permille / 1000; ticks = acc / 50 (capped at 4 per call, excess stays in acc but acc is clamped to < 200); tick += ticks
}
```
Tests: 60 frames of 16 ms → 19 ticks (1024 ms → 20 ticks, assert `advance` totals 20 over 1000 ms of
16/17 ms frames); 2000 ms in one call → 4 ticks; speed 2000 → 40 ticks per 1000 ms; a 5000 ms stall never
returns more than 4.

### `hf_client::render::terrain` and `minimap`

```rust
// render/terrain.rs
pub fn draw_world(map: &Map, cam: &Camera, vp: (f32, f32), hover: Option<Tile>, selected: Option<Tile>);
// draws every tile of cam.visible_tiles(vp) in painter's order (x + y ascending, then x ascending):
//   centre = cam.screen_of(tile_center_iso(t), vp); diamond = diamond_points(centre) scaled by cam.zoom;
//   colour = terrain_color(terrain) * (0.85 + 0.05 * elevation) on rgb (alpha 1.0);
//   every visible tile is one filled diamond (two draw_triangle calls, no gaps between neighbours).
// hover: white outline (1.5 px lines along the 4 diamond edges); selected: yellow (1.0, 0.9, 0.2) 2.0 px outline.
// render/minimap.rs
pub const MINIMAP_SIZE: f32 = 200.0;
pub struct Minimap { /* Texture2D built once from map, FilterMode::Nearest */ }
impl Minimap {
    pub fn build(map: &Map) -> Minimap;    // one pixel per tile, colour = terrain_color(terrain), elevation darkens by 0.85 + 0.05*elev
    pub fn draw(&self, cam: &Camera, vp: (f32, f32));  // 200x200 box at the bottom-right corner, 8 px margin, 1 px border;
                                                       // white 1 px viewport rectangle: x = (cam.x/32... ) map the four screen corners through cam.iso_of_screen → tile_at_iso → normalised to the box
}
```

## Parent glue (you)

`main.rs`: parse args by hand (no clap) — `--screenshot <path>`, `--frames <n>` (default 30), `--demo
terrain|empty` (default terrain), `--click <sx> <sy>`, `--size <W>x<H>` (default 1280x720). In
`window_conf()` read `--size`/`--demo` from `std::env::args()` without panicking on missing values.

`app.rs`: `App { clock, map, camera, hover, selected }`; `App::demo_map(demo) -> Map` builds:
- `empty`: 40×40 all Grass, elevation 0.
- `terrain` (64×64): grass base; a dirt patch (rows 4..12, cols 4..14); a sand strip (cols 30..40, rows
  4..20); snow in the top-right block (rows 0..10, cols 48..64) with elevation 3..6 rising north;
  a lake in the bottom-left: deep water ellipse (centre tile (16, 46), radii 7×5) ringed by shallows, and
  the tiles touching the shore are Sand; a road 2 tiles wide from (6, 6) diagonally to (40, 40); two
  hills (elevation rings 1..4) at (46, 40) and (24, 24). Deterministic — no RNG, no floats.
`handle_input()` on the real window: pan with WASD + arrows (600 iso units/s ÷ zoom), edge scroll (mouse
within 20 px of a screen edge, 400 iso units/s ÷ zoom), middle-button drag, wheel zoom at the cursor
(factor 1.0 ± 0.1 per wheel unit), left click selects the tile under the cursor and updates `selected`,
`hover` follows the mouse. In `--click sx sy` screenshot mode, set `selected` from that screen point
(through `camera.tile_under`) and print `click screen (sx,sy) -> tile (tx,ty)`.

`main` loop: `clear_background(Color::new(0.06, 0.07, 0.09, 1.0))`, handle input, `let ticks =
clock.advance((get_frame_time() * 1000.0) as u32)`, let `_ = ticks`, draw terrain, minimap, then a top-left
HUD text line `FPS <fps>  tick <tick>  zoom <zoom>` and a bottom-left line `tile <tx>,<ty>  <Terrain name>`
(when hover/selected exists). Screenshot mode: after `--frames` frames, in the same frame after drawing
and BEFORE `next_frame()`, `get_screen_data().export_png(path)`, print `screenshot written: <path>
(<w>x<h>)` (the Image's width/height) and exit the process (do not `next_frame` again).

`crates/hf_client/tests/screenshot.rs`: an integration test that runs the built binary
(`env!("CARGO_BIN_EXE_hf_client")`) through `xvfb-run -a -s "-screen 0 1280x720x24"` twice with
`--frames 8 --screenshot <temp>/terrain.png --demo terrain` and `... empty.png --demo empty`, then asserts
both files exist, start with the PNG magic bytes, the terrain shot is > 10_000 bytes, and the two files
differ. When `xvfb-run` is not found on PATH the test prints a line and returns (graceful skip on other
machines). Use `std::process::Command`; no extra crates.

## Acceptance (run, paste output)

```
./check.sh; echo "check rc=$?"
cargo test -p hf_client 2>&1 | tail -15
cargo test -p hf_sim 2>&1 | tail -15
mkdir -p docs/screenshots
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo terrain --frames 20 --click 640 400 --screenshot docs/screenshots/phase03.png
ls -l docs/screenshots/phase03.png
```

The screenshot PNG must be kept in the repo (`docs/screenshots/phase03.png`); Hermes will look at it.
Report the printed `click screen ... -> tile ...` line.

## Report

Format from `docs/RULES.md`; list child → files.
