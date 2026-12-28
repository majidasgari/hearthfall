# Decisions

- 2026-12-28 — task 0.1 — hf_tools is a lib crate; its src/bin targets appear with the tasks that need them.
- 2026-12-28 — task 1.1 — `Pos::chebyshev_tiles` divides the absolute position delta by `TILE_POS` with
  `div_euclid` (it does not subtract tile indices, which can differ by one across a tile boundary).
- 2026-12-28 — task 1.1 — `Pos::dist_sq` saturates at `i64::MAX` for extreme non-map-sized coordinates
  instead of overflowing; `clamp_i32` returns `lo` when `lo > hi` instead of panicking.
- 2026-12-28 — task 1.3 — `EntityStore` slot generations start at 1 so `EntityId::default()` never resolves;
  removal bumps with `saturating_add`. The free list is unordered and insertion picks the lowest free index.
