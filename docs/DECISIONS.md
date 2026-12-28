# Decisions

- 2026-12-28 — task 0.1 — hf_tools is a lib crate; its src/bin targets appear with the tasks that need them.
- 2026-12-28 — task 1.1 — `Pos::chebyshev_tiles` divides the absolute position delta by `TILE_POS` with
  `div_euclid` (it does not subtract tile indices, which can differ by one across a tile boundary).
- 2026-12-28 — task 1.1 — `Pos::dist_sq` saturates at `i64::MAX` for extreme non-map-sized coordinates
  instead of overflowing; `clamp_i32` returns `lo` when `lo > hi` instead of panicking.
- 2026-12-28 — task 1.3 — `EntityStore` slot generations start at 1 so `EntityId::default()` never resolves;
  removal bumps with `saturating_add`. The free list is unordered and insertion picks the lowest free index.
- 2026-12-28 — tasks 2.1–2.3 — `hf_client` is a library crate (`src/lib.rs` holds the module list: app, camera,
  iso, render, timing) plus the `src/main.rs` binary, so the closed API paths `hf_client::{iso,camera,timing,render}`
  exist. The phase spec's parent-owned file list omitted `src/lib.rs`.
- 2026-12-28 — task 2.2 — the tile-picking test uses nine in-diamond offsets `(0,0), (±20,0), (0,±10), (±10,±5)`;
  the spec's "centre ± 20 px on each axis" cannot hold for a 64×32 diamond (half-height 16), and ±20 px vertically
  maps to a neighbouring tile under the closed formulas, which are implemented exactly as written.
- 2026-12-28 — task 2.2 — initial camera focuses the map-centre tile `(w/2, h/2)`; the spec leaves the start
  position open.
- 2026-12-28 — task 2.2 — demo terrain details: hills are elevation-only Chebyshev rings (4 at the centre down to
  1) so the road through (24,24) keeps its terrain; deep water uses the closed ellipse, shallows the ellipse with
  radii +1, and shore sand is every dry 8-neighbour of a shallows tile; snow elevation is `6 - y/3` for rows
  0..10; the two-tile road is `(6+i,6+i)` and `(7+i,6+i)` for i in 0..=34.
- 2026-12-28 — task 2.1 — `FixedClock` clamps its accumulator to at most 199 ms after subtracting emitted ticks;
  a long stall can leave up to 199 ms of catch-up time, but one `advance` call never returns more than 4 ticks.
- 2026-12-28 — tasks 2.1–2.3 — screenshots skip real input (so the Xvfb pointer cannot pan or zoom the camera);
  `--click sx sy` sets hover and selected on frame 0. The minimap is built in `main`, not stored in `App`; `App`
  has the five listed fields plus a private middle-drag anchor.
- 2026-12-28 — task 2.3 — the minimap border uses `draw_rectangle_lines(..., 2.0, ...)` at integer box
  coordinates because macroquad 0.4.16 rasterizes a 1.0-thickness outline there only on the top and right
  edges under llvmpipe; the visible border is one pixel. The viewport rectangle keeps thickness 1.0.
