# Phase 24 (extra): wire the skirmish start — real map, AI opponents, victory

All 23 SPEC phases are done, but `Play (Skirmish)` → `Start` still opens the old `Demo::Match` sandbox
(15 units on the demo terrain map, no AI, no victory). Everything needed for a real single-player
skirmish already exists (`hf_mapgen::generate` / `hf_mapgen::spawn_world`,
`hf_sim::systems::setup::{apply_settings, apply_mode}`, `World::set_faction`,
`hf_ai::Game::with_ais`, `App::from_scenario` as the pattern). Wire it together.

## Required changes

1. `crates/hf_client/src/app_skirmish.rs` (new) + `frontend_match.rs`/`frontend.rs`:
   `App::from_skirmish(setup: &setup::SetupState, seed: u64) -> Option<App>`:
   - `players = opponents + 1` clamped to `1..=8`;
   - `let map = hf_mapgen::generate(&setup.map_key, setup.map_size, players, seed, &[])?` (fall back to
     `open_plains`/144 when the name is unknown);
   - `let mut world = hf_mapgen::spawn_world(&map, seed, &player_ids)`;
   - build a `hf_sim::match_state::MatchSettings` from the setup rows (speed_permille, population, map,
     map_size, start_era, end_era, mode, victory for the mode, teams empty) and call
     `hf_sim::systems::setup::apply_settings(&mut world, &settings, &[])`, then
     `hf_sim::systems::setup::apply_mode(&mut world, settings.mode)`;
   - `world.set_faction(PlayerId(0), &setup.faction)`; AI slots get a deterministic faction from the
     loaded faction list (`(slot - 1) % count`);
   - AIs: `Vec<(PlayerId, AiDifficulty)>` for slots `1..players` using the setup's AI difficulty, then
     `hf_ai::Game::from_world(world).with_ais(ais)` and `LocalSession::new(game, PlayerId(0))`;
   - fill the App like `App::from_scenario` (map, camera centred on the player's Hall, clock speed from
     settings, replay metadata, `net_names` from player names).
   `SetupAction::Start` in `frontend.rs` calls this (seed from `macroquad::time::get_time()` as
   nanoseconds; a `--seed N` CLI flag overrides it for tests/headless runs).
2. `crates/hf_client/src/screens/setup.rs`: make sure the rows carry real values the builder consumes
   (map key names exactly the 8 `hf_mapgen` MAP_NAMES, sizes only from the supported SIZES list,
   opponents 0..=7, difficulty keys accepted by `AiDifficulty::from_key`, faction key from
   `factions.toml`). Fix any row that is a placeholder.
3. `crates/hf_client/src/cli.rs` + `main.rs`: headless entry so this can be verified:
   `--skirmish` (with optional `--seed N`, `--opponents K`, `--difficulty <key>`, `--map <name>`,
   `--size <n>`, `--frames N`) starts a skirmish app, runs N frames with the fixed dt when given, and
   prints exactly one line:
   `skirmish: players <n> map <name> <size> seed <seed> tick <tick> checksum <checksum>`
   before exiting (same pattern as the other headless demos).
4. Tests: `crates/hf_client/tests/skirmish_start.rs`:
   - default setup with 1 opponent → `App::from_skirmish` yields a world with 2 active players, 2 Halls,
     map dimensions equal to the chosen size, `world.settings.mode`/`victory` set from the setup;
   - running 300 ticks (fixed dt) changes the AI player's state (its settlers are not all idle, or its
     resources/units differ from tick 0);
   - the same seed twice gives the same checksum, a different seed gives a different one;
   - `--skirmish` headless line has the exact shape above.

Rules: no new crates, no dependency changes, no git commit/push, `./check.sh` green, files under 400
lines, record choices in `docs/DECISIONS.md`, update `PROGRESS.md`.
