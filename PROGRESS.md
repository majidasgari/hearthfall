## Current task
3.1, 3.2

## Done
- 0.1 — workspace skeleton — hermes
- 1.1 — Pos, ids, PCG32, integer distance — hermes
- 1.2 — determinism lints and clippy.toml files — hermes
- 1.3 — EntityStore with generations — hermes
- 1.4 — World, Command, step, checksum, determinism test — hermes
- 2.1 — client window, fixed 20 Hz accumulator, FPS HUD — hermes
- 2.2 — isometric terrain, camera pan/edge/drag/zoom, click selection, PNG screenshot — hermes
- 2.3 — minimap with terrain colours and viewport rectangle — hermes
- 3.1 — unit/building TOML definitions, hf_data loader, validator and hash — hermes
- 3.2 — gen_assets placeholder sprites/sounds and atlas loading — hermes

## Blocked

## Known bugs

## How to run
./check.sh
cargo run -q -p hf_tools --bin gen_assets -- --out assets
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo sprites
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo terrain
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo terrain --frames 20 --click 640 400 --screenshot docs/screenshots/phase03.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo sprites --frames 20 --screenshot docs/screenshots/phase04.png
