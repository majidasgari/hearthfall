## Current task
7.1, 7.2, 7.3, 7.4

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
- 4.1 — LocalSession turn bundles, hf_ai::Game shell, deterministic 1000-tick test — hermes
- 4.2 — unit spawning, unit sprite rendering, click/box selection — hermes
- 4.3 — straight-line Move, interpolation, scripted match demo, HUD — hermes
- 5.1 — A* on layered passability grids (octile, no corner cutting, closest reachable) — hermes
- 5.2 — deterministic path queue with 4000-node per-tick budget — hermes
- 5.3 — waypoint following, integer separation, stuck detection/repath and give-up — hermes
- 5.4 — flow fields for 8+ shared destinations, 100-unit choke demo — hermes
- 5.1–5.4 — phase 06b review fixes: strict Move tests, step carry, incomplete-path stop, separation contract, flow cache eviction — hermes
- 5.1–5.4 — phase 06c review fixes: contract separation push for every pair, 12-settler test at 60 ticks, non-unit entities skipped by the stuck detector — hermes
- 6.1 — resource node data (11 nodes), GameData nodes, resource/building entities, pass grid, HUD totals — hermes
- 6.2 — gather and drop-off cycle, one-worker fields, HUD gatherer counts — hermes
- 6.3 — field buildings with 200 food and 70-timber auto-reseed — hermes
- 6.4 — goat herding/claims, elk flee and carcass decay, tusker chase and bite — hermes
- 6.1–6.4 — phase 07b review fixes: stationary carcasses, gather route reset on dest change, per-pair 40-tick tusker contact counters, saturating footprint distance, hunt and economy tests — hermes
- 7.1 — building placement mode, validity, isometric ghost and the 3×5 command grid with tooltips/hotkeys — hermes
- 7.2 — construction sites with builder-speed accumulation, completion auto-gather/idle and repair — hermes
- 7.3 — training queues (cap 5), cancel refunds, spawn points and rally points — hermes
- 7.4 — population used/cap, training pop reservation and HUD population — hermes

## Blocked

## Known bugs

## How to run
./check.sh
cargo run -q -p hf_tools --bin gen_assets -- --out assets
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo sprites
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo terrain
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo terrain --frames 20 --click 640 400 --screenshot docs/screenshots/phase03.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo sprites --frames 20 --screenshot docs/screenshots/phase04.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo match --frames 150 --fixed-dt 50 --screenshot docs/screenshots/phase05.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo match
cargo test -p hf_sim --test pathing
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo pathing --frames 700 --fixed-dt 50 --screenshot docs/screenshots/phase06.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo pathing
cargo test -p hf_sim --test gather
cargo test -p hf_sim --test herd
cargo test -p hf_sim --test apply_gather
cargo test -p hf_sim --test hunt
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo economy --frames 900 --fixed-dt 50 --screenshot docs/screenshots/phase07.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo economy
cargo test -p hf_sim --test construct
cargo test -p hf_sim --test production
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo build --frames 900 --fixed-dt 50 --screenshot docs/screenshots/phase08.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo build
