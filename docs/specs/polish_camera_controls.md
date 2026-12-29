# Polish: playable camera controls (small, not a numbered phase)

Context: the client is being played on a real desktop (XWayland, 1920×1080). Two problems make the
game unplayable by hand:

1. **Edge scrolling keeps running when the pointer is outside the game window.** `handle_input` in
   `crates/hf_client/src/app.rs` (lines 227–244) derives `edge_x`/`edge_y` from `mouse_position()`
   without checking that the pointer is actually inside the window (`vp`). When the pointer leaves the
   window (or macroquad reports the stale position / `(0,0)`), the camera pans forever and ends up in
   the empty corner of the world — the map view turns black.
2. **The camera is not clamped to the map.** Nothing stops the centre from leaving the map, so once
   panned away nothing brings the player back except reverse-panning.

## Required changes (only these)

- `crates/hf_client/src/app.rs`: edge scrolling is active only while the pointer is inside the window:
  require `0.0 < mouse.0 < vp.0` and `0.0 < mouse.1 < vp.1` before computing `edge_x`/`edge_y`; if the
  pointer is outside (including exactly `0,0`), both are `0.0`. Keyboard panning (WASD/arrows),
  middle-drag pan and wheel zoom keep working regardless.
- `crates/hf_client/src/camera.rs`: add `Camera::clamp_to_map(&mut self, map: &Map, vp: (f32, f32))`
  that keeps the camera centre inside the isometric bounding box of the map (tile (0,0) centre to tile
  (w-1,h-1) centre; allow at most half a viewport of overscroll: the centre may not go further than
  `half_view = vp / (2 * zoom)` beyond the bounding box edges in iso x and iso y). Call it after every
  pan and zoom in `handle_input` (keyboard pan, edge scroll, middle drag, wheel zoom) and once right
  after the demo camera is applied.
- `crates/hf_client/src/app.rs`: `H` (`is_key_pressed(KeyCode::H)`) centres the camera on the local
  player's Hall, else on the first building they own, else the first unit they own (use the session
  world; player `session.local_player()`). This is the "go to Hall" control from SPEC §9.
- Tests (keep them small, no rendering needed): in `crates/hf_client/src/camera.rs` (or its existing
  test module) a unit test for `clamp_to_map` (centre too far left/right ends inside the allowed box,
  a centre already inside is unchanged), and in `crates/hf_client/src/app.rs` a test proving that the
  edge gate returns no pan when the pointer is at `(0,0)` or outside `vp` while it pans at the left/
  right edge inside the window (extract the edge computation into a small pure helper such as
  `fn edge_axes(mouse: (f32, f32), vp: (f32, f32)) -> (f32, f32)` and test that).

Rules: no new crates, no dependency changes, no git commit/push, `./check.sh` must be green, files
stay under 400 lines, add a `docs/DECISIONS.md` note only if you deviate.
