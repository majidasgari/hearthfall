# Polish 2: demos must not be able to go black + easier map movement

Playing the economy demo by hand still ends in a black screen: panning (edge scroll, keys, drag) moves by
up to a full half-viewport past the map, and every tile outside the tiny starting vision patch is
unexplored fog — so the player pans into blackness and thinks the map is stuck.

## Required changes (only these)

1. `crates/hf_client/src/main.rs` (and `render/fog.rs` if a helper is cleaner): draw the fog overlay
   (`fog::draw_fog` and the minimap fog if it is drawn from the same call) **only for `Demo::Fog`**.
   Every other demo and the skirmish match renders the whole map unfogged, so panning can never show
   blackness. Do not change the vision system or the world state — this is a client rendering gate only.
   Keep `Demo::Fog` behaving exactly as it does today (its tests must still pass).
2. `crates/hf_client/src/camera.rs` `clamp_to_map`: allow at most a 20% overscroll past the map's
   isometric bounding box instead of a full half-viewport, i.e. clamp the centre to
   `[min_x - half_x * 0.2, max_x + half_x * 0.2]` (and the same for y). Update the existing
   `clamp_to_map` unit tests to the new numbers.
3. `crates/hf_client/src/render/minimap.rs` + wherever minimap clicks are handled: a left click or drag
   inside the minimap rectangle moves the camera to that tile (drag keeps following while the button is
   held). If the minimap already moves the camera on click, only add the drag behaviour. Keep the
   existing ping behaviour intact.
4. `crates/hf_client/src/main.rs` debug HUD: append a one-line controls hint under the existing status
   lines: `WASD/arrows pan  wheel zoom  middle-drag pan  H home` (plain white text, same size as the
   other debug lines).
5. Tests: extend the existing camera tests for the 20% clamp and add a small test for the minimap
   hit-test helper (a point inside the minimap rect maps to the expected tile, a point outside returns
   `None`).

Rules: no new crates, no dependency changes, no git commit/push, `./check.sh` green, files under 400
lines, record any deviation in `docs/DECISIONS.md`.
