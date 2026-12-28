# Phase 23 — M22 Finish (tasks 22.1–22.6)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 9 (screens/options,
accessibility), 11 (performance targets), 2 (stack), 3 (folder structure).** Every message. No git
commit/push.

Scope: 22.1 options and accessibility; 22.2 audio and music hooks; 22.3 performance pass with `sim_bench`;
22.4 packaging for Windows and Linux; 22.5 README; 22.6 optional matchmaking and ratings (optional — only
after 22.1–22.5 are done and green; if skipped, record it in DECISIONS).

## Subagent split
Round 1 (batch): `sim-bench` → `crates/hf_tools/src/bin/sim_bench.rs` + `crates/hf_tools/tests/sim_bench.rs`;
`client-options` → `crates/hf_client/src/settings.rs` (extend) + `screens/options.rs` (video, audio,
gameplay pages) + colour-blind palettes in `render/entities.rs`.
Round 2: `docs-packaging` → `README.md`, `packaging/package.sh`, `packaging/package.ps1`, `docs/RUNNING.md`.
Parent: performance triage of whatever `sim_bench` shows (send fixes to the owning area as focused
small edits — you are the session, so do them here), audio/music hooks in `audio.rs`, client glue, docs,
final check.

## Closed contract

### 22.1 Options and accessibility — `settings.rs` + `screens/options.rs`
`settings.rs` persistent TOML at `~/.config/hearthfall/settings.toml` (created with defaults when missing,
a corrupt file falls back to defaults and reports the error, never panics):
```rust
pub struct Settings { pub ui_scale_permille: u32 /*1000*/, pub fullscreen: bool, pub window_width: u32
    /*1280*/, pub window_height: u32 /*720*/, pub master_volume_permille: u32, pub music_volume_permille:
    u32, pub sfx_volume_permille: u32, pub colour_blind_palette: bool, pub edge_scroll: bool,
    pub show_fps: bool, pub hotkeys: Hotkeys }
```
`pub enum PlayerColour { Normal, ColourBlind }` → `fn player_colour(palette, player) -> Color`: normal
colours (player 0 blue (0.25,0.45,0.95), 1 red (0.90,0.25,0.20), 2 green (0.25,0.75,0.30), 3 yellow
(0.95,0.85,0.25), 4 cyan (0.25,0.80,0.85), 5 purple (0.65,0.35,0.85), 6 orange (0.95,0.55,0.20), 7 pink
(0.95,0.55,0.75)) and a colour-blind palette (Okabe–Ito: (0.0,0.45,0.70), (0.84,0.37,0.0),
(0.0,0.62,0.45), (0.94,0.89,0.26), (0.34,0.71,0.91), (0.80,0.47,0.65), (0.9,0.6,0.0), (0.35,0.35,0.35)) with
a test that all 8 differ pairwise by a perceptible delta (sum of absolute channel differences > 200/255).
UI scale: every HUD/panel draw multiplies pixel sizes by `ui_scale_permille / 1000` (a single
`pub fn scaled(px: f32, s: &Settings) -> f32` helper); a minimum-scale test ensures the HUD still lays out.
`screens/options.rs` pages: Video (fullscreen toggle, UI scale −/+ 75..150 %, FPS toggle), Audio (three
volume sliders 0..100), Gameplay (colour-blind palette, edge scroll), Hotkeys (phase 20 page); Save writes
the file; Back returns to the menu. Input handling must be pure-testable: expose `pub enum OptionAction`
and a `fn options_actions(rects, pointer) -> Option<OptionAction>` used by the screen and its tests.

### 22.2 Audio and music hooks — `audio.rs`
`pub struct Audio { sounds: Sounds, music: Option<Sound>, music_name: Option<String>, volumes }` with
`pub fn set_volumes(&mut self, master, music, sfx)` (scales each `play_sound` amplitude via
`PlaySoundParams { volume, .. }`), `pub fn play_music(&mut self, assets_dir: &str, name: &str)` loading
`assets/music/<name>.wav` if present (a missing file is not an error), `pub fn stop_music`. The client plays
`assets/music/ambient.wav` (if present) on the menu and stops it in a match; `gen_assets` may synthesize a
short ambient loop (optional, 4 s, quiet) so the hook is exercised. Volumes come from `Settings`.

### 22.3 `sim_bench` — `crates/hf_tools/src/bin/sim_bench.rs`
`sim_bench [--players 8] [--units 1600] [--ticks 2000] [--seed 1]`: builds a generated map (phase 17) with
8 players, spawns 200 units per player (mixed settlers + levy + bowman + a few siege), gives them scripted
AttackMove orders across the map (re-issued every 200 ticks), and measures per-tick wall time with
`std::time::Instant` (tools may use time; the sim may not). Prints `sim_bench: players 8 units 1600 ticks
2000 avg_ms <a.b> p95_ms <c.d> checksum <h>` and the same averages per category if you add timers
(optional). Build in release: the SPEC target is an average tick under 10 ms (`cargo run --release -q -p
hf_tools --bin sim_bench`). Tests: a short 50-tick/16-unit run completes and prints a line (headless).
**Performance pass**: if the release average is over 10 ms, find the hot spots with `perf record` if
available or by timing sections, and fix the top one or two (typical: `World::checksum` not called per
tick, `pass_grid` rebuilt per unit instead of per tick, per-tick `Vec` allocations in separation/path queue —
cache with `Vec::clear()` + reuse, `get_texture_data`-free). Do not change deterministic behaviour; keep
`./check.sh` green after each change. Report the before/after numbers.

### 22.4 Packaging
`packaging/package.sh` (POSIX sh): `cargo build --release`, then stage `dist/hearthfall-linux/` with
`hearthfall` (the `hf_client` binary), `hf_server`, `hf_tools` binaries (`gen_assets`, `sim_bench`,
`replay_verify`, `ai_match`), `assets/`, `README.md`, `docs/` and a `run.sh`; `tar czf
dist/hearthfall-linux.tar.gz`. `packaging/package.ps1` the same for Windows (`hearthfall.exe`, `.zip`).
`docs/RUNNING.md`: how to build from source (the apt packages of SPEC section 2), how to host/join a match
(`hf_server --port 47800`, LAN discovery on UDP 47801, direct connect `127.0.0.1:47800`), where saves,
replays and config live, where mods go (`mods/<name>/data` overriding `assets/data` — implement the mod
path in `hf_data::load_from_dir`/client asset resolution if not yet present: search `mods/*/data` after the
built-in data; document that all players must share the data hash).
`README.md` (22.5): what Hearthfall is, a feature list (eras, factions, 8 maps, modes, multiplayer, editor,
campaign), how to run (`cargo run -p hf_client`, the demo flags, `hf_server`), controls (from the hotkeys
table), the architecture map (crates), how to run tests (`./check.sh`), the task/phase history pointer
(`docs/PHASES.md`, `docs/SPEC.md`), and a short "known limits" section (lockstep exposes full state).
### 22.6 optional: matchmaking/ratings — only if 22.1–22.5 are green; otherwise record the skip.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo run --release -q -p hf_tools --bin sim_bench -- --players 8 --units 1600 --ticks 500
sh packaging/package.sh && ls -l dist | head
cargo test -p hf_client 2>&1 | tail -12
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo options --frames 20 --screenshot docs/screenshots/phase23.png
```
