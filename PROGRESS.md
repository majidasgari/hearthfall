## Current task
Phase 24 (extra): skirmish start wiring done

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
- 8.1 — tech definitions, validation, research system and stat effects — hermes
- 8.2 — era advancement (era_2/3/4 requirements, player.era) — hermes
- 8.3 — command panel tech/stance actions, tooltips and --demo tech — hermes
- 8.1–8.3 — phase 09 review fixes: no duplicate concurrent research or skipped era — hermes
- 8.1–8.3 — phase 09 review fixes (round 2): restored era-I palette order and cost_label regression tests — hermes
- 8.1–8.3 — phase 09 review fixes (round 3): arrow_slits ArrowRangeTiles effect and effect-summary tooltip — hermes
- 8.1–8.3 — phase 09 review fixes (round 4): verified arrow_slits effect, flag-only list and tooltip; added producer and flag_text regression guards — hermes
- 9.1 — melee combat, damage formula (armor, tag bonuses, ±25% elevation, minimum 1) and death removal — hermes
- 9.2 — projectiles with flight time, accuracy scatter, Trajectory lead, splash, pierce and Powder Raft — hermes
- 9.3 — stances, auto-target priority, AttackMove and Defensive return-to-post — hermes
- 9.4 — elevation and bonus damage wired through `World::compute_damage`, War Beast melee splash — hermes
- 9.5 — client sounds with 80 ms throttle, minimap attack alerts, Space jump and `--demo battle` — hermes
- 9.1–9.5 — phase 10 review fixes (round 1): Boulder friendly fire and pre-step snapshot for fatal-hit alerts — hermes
- 10.1 — fog-of-war vision grid, every-4-ticks vision pass, World vision helpers and vision tests — hermes
- 10.2 — map fog overlay, minimap fog, last-seen enemy buildings, pings and `--demo fog` — hermes
- 11.1 — frame codec, closed protocol types, docs/PROTOCOL.md and frame tests — hermes
- 11.2 — relay server, hf_server binary and LAN discovery with loopback tests — hermes
- 11.3 — NetClient/NetSession lockstep with input delay and the two-client 500-turn network test — hermes
- 11.4 — menu, skirmish setup and lobby screens with chat — hermes
- 11.5 — checksums, desync dump, waiting/drop handling and client net glue with flags — hermes
- 11.6 — LAN discovery wired into hosting and menu browsing — hermes
- 12.1 — walls and gates: per-player pass grids, gates open to owner and allies, wall drag-build — hermes
- 12.2 — towers and Keep: cooldown/targeting, projectiles, garrison arrows, Arrow Slits and Tower Bombards — hermes
- 12.3 — garrison, Town Bell, in-building healing and death ejection — hermes
- 12.4 — siege: Great Sling deployment, ram notes, Boulder/Bolt behaviour tests and `--demo siege` — hermes
- 12.1–12.4 — phase 13 review fixes (round 13): explicit-splash Bullet damage and deploy countdown under mid-deploy movement orders — hermes
- 13.1 — water pathing and Harbor: shore-only placement on water footprints with adjacent land, water-ring spawn points — hermes
- 13.2 — fishing: fishing skiffs gather deep fish, build 700-food fish traps, and land settlers gather shore fish — hermes
- 13.3 — transport: ferries board up to 10 land units via garrison and unload on the nearest land tile; embarked units hidden — hermes
- 13.4 — warships: ship projectile table, Powder Raft allied-safe replacement trigger and `--demo naval` — hermes
- 13.1–13.4 — phase 14 review fixes (round 1): transport death/delete ejection and honest fireship damage test — hermes
- 13.1–13.4 — phase 14 review fixes (round 2): tusker kills eject ferry passengers before removal — hermes
- 13.1–13.4 — phase 14 review fixes (round 3): `shore_only` spawn point returns None without ring water — hermes
- 13.1–13.4 — phase 14 review fixes (round 14d): water footprints block from spawn, centralized gather eligibility, data-driven fish-trap amount — hermes
- 14.1 — chaplains: heal 2 HP/s within 4 tiles, conversion 4–10 s at range 8 with 60 s faith cooldown, immunities/research and `--demo support` — hermes
- 14.2 — relics: `spawn_relic`, chaplain pickup, Abbey deposit, +25 thousandths gold/tick per relic, lost when Abbey dies — hermes
- 14.3 — market buy/sell with global prices and tribute with 30% tax — hermes
- 14.4 — trade wagon/barge shuttling between own/allied markets and harbors for distance-scaled gold — hermes
- 14.5 — diplomacy matrix, `relation`/`allied`/`hostile`, `SetDiplomacy`, cartography shared ally vision — hermes
- 14.1–14.5 — phase 15 review fixes (round 1): relic rejected by gather eligibility, conversion rejects non-unit/building targets, directional cartography vision — hermes
- 15.1 — bonus system from data: factions.toml fifth data file, FactionDef/Effect era+res/Stat extensions, validator/hash, Player.faction/team_of/set_faction, faction+team stat/cost resolution, QueueItem.paid/research_paid refunds, build_permille, free first Abbey tech, relic/trade multipliers, faction behaviors and faction.rs tests — hermes
- 15.2 — Aldermere: archer range III/IV, field cost, Archery Yard team bonus, Mere Longbow, Yew Staves/Volley Drill — hermes
- 15.3 — Korvash: stable cost, hunt gather, Outrider sight team bonus, Steppe Lasso slow, Remount/Endless Herds — hermes
- 15.4 — Durnholt: building HP, stone gather, tower sight team bonus, Shieldbreaker, Deep Foundations/Iron Gates — hermes
- 15.5 — Saltreach: ship cost, trade gold, Harbor sight team bonus, Reef Corsair amphibious, Tar Hulls/Free Ports — hermes
- 15.6 — Vaelmark: Levy-line cost, infantry speed from II, Barracks team bonus, Oathsworn, War Songs/Last Stand — hermes
- 15.7 — Sunmarch: Chaplain HP, free first Abbey tech, relic gold team bonus, Sun Lancer charge, Pilgrim Roads/Radiant Order — hermes
- 15.8 — Thornwood: timber gather, zero-food Sawpit techs, free-stone Outposts team bonus, Briar Stalker stealth, Snares/Living Walls — hermes
- 15.9 — Ashfeld: siege cost, Forge tech food discount, Engine Works build-speed team bonus, Ember Cannoneer splash, Fine Powder/Long Barrels; client faction selector, `--demo factions` and phase16 screenshot — hermes
- 15.1–15.9 — phase 16 review fixes (round 2): split world faction queries, mods cost resolution, construct repair helpers and setup-screen tests into sibling modules (all files under 400 lines) — hermes
- 15.1–15.9 — phase 16 review fixes (round 3): combat uses `unit_stat(RangeTiles)`, damage uses target `unit_stat(ArmorPierce|ArmorMelee)`, tower targeting skips stationary stealthed units, added behavioral regression tests and removed scratch `-f` — hermes
- 15.1–15.9 — phase 16 review fixes (round 16d): regenerated `assets/sprites/atlas.png`/`atlas.toml` to 6555 frames (all 54 units have idle frames) and `docs/screenshots/phase16.png` now shows both unique units; added saved-atlas idle-frame test; Sunmarch free first Abbey tech is restored on cancel, delete and death via `BuildingState.research_free` — hermes
- 15.1–15.9 — phase 16 review fixes (round 16e): `combat::process_unit` classifies ranged vs melee from the base `def.range > 0` (with base reach 800 for melee) so Ashfeld's Long Barrels range bonus no longer turns the Ram into an Arrow shooter; added `ram_remains_melee_after_long_barrels_range_bonus` to `tests/faction_range_fix.rs` — hermes
- 15.1–15.9 — phase 16 review fixes (round 16f): unique units/techs gated to their owning faction in sim and command panel; setup faction list loaded from `GameData::factions()` keyed by faction key; upgrade rows inherit line `from` building key for tags/costs; command panel and tooltips use `World::unit_cost`/`building_cost`/`tech_cost` — hermes
- polish — playable camera controls: pointer edge gate, map-clamped camera and H go-to-Hall focus — hermes
- polish 2 — fog overlay only in fog demo, 20% map overscroll, minimap click/drag camera and debug controls hint — hermes

- 16.1–16.9 — phase 17 M16 maps: integer-only `hf_mapgen` (`noise_int` hash/value_noise/fbm, `placement` circle starts/team order/carving/rivers/flood_fill, `start_set` SPEC starting set + relics, `fairness` invariants, `maps/{open_plains,deepwood,islands,twin_rivers,great_lake,walled_holds,highlands,coastline}`, `GeneratedMap.extra_nodes`), `spawn_world` (halls, 3 settlers, 1 outrider, resources, 5 relics); client `--demo maps` with `--map/--players/--seed/--size` and full-map resource overview; tests `core/core_placement/core_world/maps_a/maps_b/fairness` (8 maps × 6 sizes × 2/4/8 players); `docs/screenshots/phase17.png` — hermes
- 16.1–16.9 — phase 17 review fixes (round 1): shared `placement::populate_valid_starts` retry on all 8 maps, non-touching gold/stone patches (two size-2 components each) enforced in `start_set` and `tests/fairness.rs`, unsigned modulo in `open_plains::pick_spot`, multi-seed regression tests for start sets and open_plains dirt/forests — hermes
- 16.1–16.9 — phase 17 review fixes (round 2): split fairness test helpers into `tests/fairness_support/mod.rs` (both files under 400 lines) and checked different-seed Map bytes for every `(name, size, players)` config in `fairness_full_matrix` — hermes
- 17.1–17.6 — phase 18 M17 AI: `hf_ai` economy balancer (gather ratios, cottages, fields, repair/replace, plan reservation), data-driven build orders in `assets/data/build_orders.toml`, fog-aware scouting, military waves/counters/defense/TownBell/resign/monument/relics, naval harbor/skiffs/war galleys, five difficulty levels with Brutal only ignoring fog and getting `Player.harvest_bonus_permille = 1200` applied in gather/naval deposits, `Game` AI shell with staggered 10-tick thinking and deterministic command grouping, `ai_match` tool with report; tests `hf_ai/tests/{economy,army,difficulty}.rs`, `hf_tools/tests/ai_match.rs` — hermes
- 17.1–17.6 — phase 18 review fixes (round 1): restored `standard_fast_iii` to spec steps/thresholds (era_2 minimally moved before archery_yard), optional `settler_target` + `u32` cursor, drop-off replacement while Hall stands, own-drop-off-aware node scoring, fog-aware tuskers/spawn-tile reservation, attacker tracking + exact defense/TownBell, shared claimed-unit filtering across modules, exact spec resign, Resigned guards, Engine Works siege training, plan-gated fields; tests in `hf_ai/tests/{economy,economy_fixes,army,difficulty,game_flow,naval_fixes}.rs` — hermes
- 17.1–17.6 — phase 18 review fixes (round 2): `issue_build` ranks unclaimed settlers (Idle then gatherers, skips Build/Repair) so watchtower/keep/Great Monument build after economy claims idle settlers; `Game::step` processes only events appended this tick; defense rejects fog-hidden recorded attackers and falls back to nearest known hostile; `enemy_seen` merges current visible counts and keeps sighting history; build placement ignores hidden enemy units/buildings in clearance; new tests in `hf_ai/tests/{military_builds_flow,game_stale_events,military_attacker_visibility,scout_memory,build_place_fog}.rs` — hermes
- 17.1–17.6 — phase 18 review fixes (round 3): Standard cottages ignore the plan-step reserve, research-step settler training uses the plan target, the outrider patrols the home resource ring early so outer food nodes are seen, and the economy buys missing research food at a complete Market; Standard reaches Era III and issues AttackMove within the default 44,000-tick `ai_match` budget; regression tests in `hf_ai/tests/economy_fixes.rs` (`cottage_ignores_current_plan_step_reserve`) and `hf_tools/tests/ai_match.rs` (`standard_reaches_era_three_and_attacks_within_default_budget`) — hermes
- 17.1–17.6 — phase 18 review fixes (round 4): split `scout.rs` queries into `scout_queries.rs` (all AI files under 400 lines), continuous `Attacked` events no longer reset the defense reaction timer and `handle_defense` clears `attacked_at` on window expiry/defense end, fog-aware AI placement/passability helper (`fog_view.rs`) used by build placement, harbor shore checks, patrol waypoints and attack approach tiles, and `try_repair` selects unclaimed non-building/non-repairing settlers (idle then gatherers); tests in `hf_ai/tests/{continuous_attack,repair_after_gather,build_place_fog}.rs` — hermes
- 18.1 — every victory condition: `VictoryState`/`GameState`/`VictoryCondition`, 20-tick `systems/victory.rs` (Conquest with allied teams and resignation, Monument 12 000-tick hold + reset, Relics 5-relic hold, Timed, ScoreTarget, Crown, Hilltop 3 600-tick exclusive hold), treaty countdown blocking `hostile`, ended-world command gate and `SimEvent::{Victory, Eliminated}` — hermes
- 18.2 — lobby options and game modes: `MatchSettings`/`GameMode`, `systems/setup.rs` (`apply_settings`: pop, era, teams, reveal map, time/treaty limits, hill centre; end-era refusal in `apply_research`), `apply_mode` (Skirmish, Abundance resources + node ×3, Head Start era 2 + hall/granary/sawpit/6 settlers/1000 each, Nomad hall removed + 5 scattered settlers, Crown monarch), `Command::Cheat` 1..4 only with cheats on, monarch unit data + regenerated atlas — hermes
- 18.3 — score and post-game: `PlayerStats` components/score, `systems/stats.rs` from tick events + `SimEvent::Deposited` in gather/naval, `screens/postgame.rs` table/timeline/buttons with pure 9-line `layout`, App timeline recording + Ended switch to post-game, `--demo postgame`, `docs/screenshots/phase19.png` — hermes
- 18.1–18.3 — phase 19 review fixes (round 1): Conquest tracks participating slots (`World.participants`, marked on spawn/building and live entities; eliminates every active participant without a force, ends a draw when all are eliminated, preserves single-participant/empty test worlds), hold counters no longer credit 20 ticks at tick 0 (Monument/Relics/Hilltop win exactly at 12 000/12 000/3 600), `SimEvent::Dealt` carries `by: PlayerId` so projectile/tower/splash damage and kills are attributed to the true owner (stale attacker entries overwritten), Hilltop ignores allied players when contesting, `PostGameData::draw(&self, hover)` added and called from the client, and Cheat 3 reuses `research::apply_normal` HP deltas and emits `ResearchDone` events; tests added in `victory.rs`, `stats.rs`, `cheats.rs` and `postgame.rs` — hermes
- 18.1–18.3 — phase 19 review fixes (round 2): split `tests/victory.rs` into `victory.rs` + `victory_conquest.rs` + `victory_support/mod.rs` (15 tests preserved), moved building geometry helpers from `world.rs` to `world_default.rs`, moved projectile pierce/damage helpers to `systems/projectile_helpers.rs`, and removed the dead `_player_id` stub from `app_postgame.rs` — hermes

- 19.1 — formations: `UnitState.formation` + group Move/AttackMove slot math in `systems/formation.rs` (Line/Box/Staggered/Flank, 900 spacing, slowest-unit `speed_cap` applied in `movement/step.rs`); `SetFormation` stored per unit — hermes
- 19.2 — patrol, guard, follow and waypoint queues: `Order::{Patrol,Guard,Follow}`, FIFO `UnitState.order_queue` with `queue` flag on Move/AttackMove/Attack/Gather/Build/Repair and Stop clearing it, `systems/patrol.rs` flips patrols/guards/follows, `tests/orders.rs` — hermes
- 19.3 — hotkey editor: `hotkeys.rs` TOML bindings table with defaults for every action, load/save at `~/.config/hearthfall/hotkeys.toml`, duplicate rejection, scrollable `screens/options.rs` hotkey page with capture and reset; app/command panel/lobby chat read bindings through `Hotkeys`; `tests/hotkeys.rs` — hermes
- 19.4 — quality of life: `ui/queue_panel.rs` global production overlay (Tab), shift-click multi-building training spread, 48-segment range outlines for a single selected ranged unit and selected towers in `render/entities.rs`, `--demo qol` screenshot `docs/screenshots/phase20.png` — hermes
- 19.1–19.4 — kept every `.rs` file under 400 lines; pathing/fog/garrison tests updated only for M19 group-formation slot spreading (per-unit orders where a shared goal is the behavior under test); added `docs/DECISIONS.md` entries for slot/guard/queue/hotkey choices — hermes
- 19.1–19.4 — phase 20 review fixes (round 1): non-queued `Attack` clears the order queue, queued group moves carry the slowest-unit `speed_cap` in a parallel `queued_speed_caps` vector, garrison/transport entry clears queue and cap while `progress` skips garrisoned/deploying units, field one-worker validation is shared across active and queued `Gather` orders, guard acquisition honors `stance::may_acquire` and combat gates stored targets under `NoAttack`, lobby chat submission reads `hotkeys.pressed("chat")`, and `apply_tests` restores exact formation-slot `Move { to }` assertions; new tests in `tests/queue_fixes.rs`, `tests/garrison_queue.rs`, `tests/guard_stance.rs` — hermes
- 20.1 — save/load `SaveFile` (`HFSV` + version + postcard), typed `SaveError`, round-trip/continuation/error tests, save browser (`screens/load.rs`), pause Save button and load into a `LocalSession` — hermes
- 20.2 — replays `Replay` (`HFRP` + version + postcard), `verify`, `final_turn`, `build_world`, `replay_verify` binary, replay browser/viewer with speeds/player view/Space pause, recording hook writing `replays/<timestamp>.hfr`, `--demo replay`/`--replay` and `docs/screenshots/phase21.png` — hermes
- 20.3 — reconnect tokens + catch-up fast-forward in `NetSession`, reconnect test to turn 120 with equal checksums — hermes
- 20.4 — late connections become spectators (`slot 200 + n`), receive `Catchup` and live bundles, server ignores their commands; spectator test reaches the same checksum without sending commands — hermes
- 20.1–20.4 — phase 21 review fixes (round 1): `replay_verify` prints structured `replay FAIL <turn> <got> != <want>`; client replay metadata carries real demo seeds and records only canonical `build_world` matches (custom demo worlds and save-resumed sessions skip recording, `SaveFile.seed` is no longer bogus 0); replay writer completes a mid-turn ended turn, truncates to completed turns and records the final-turn checksum; reconnect test now exercises the documented disconnected-seat stall then token Catchup/resume (spec's A-continues deviation recorded in DECISIONS) — hermes
- 21.1–21.3 — scenario editor: self-contained `screens/editor.rs` (+ `editor_support.rs`) with terrain/elevation brushes, object/player/trigger tools, slice-based Save/Load, `paint_brush` and `scenario_roundtrip` helpers, `--demo editor` and `docs/screenshots/phase22_editor.png`; test-play builds a `World` via `build_world` and returns to the editor on Escape — hermes
- 21.2 — triggers: `hf_sim/src/systems/trigger.rs` (`Condition`/`Effect`/`Trigger`, `run` wired before victory), `World.triggers`/`World.flags`, `SimEvent::{Message, TriggerFired, MoveCamera}`, tests in `tests/trigger.rs` — hermes
- 21.2–21.3 — scenario data: `hf_data::scenario` TOML structs/loader/validator (+ `scenario_validate.rs`), `hf_sim::scenario::build_world`, tests in `hf_data/tests/scenario.rs` and `hf_sim/tests/scenario.rs` (including 200-tick smoke of all assets) — hermes
- 21.4–21.9 — tutorial and original 5-mission Aldermere campaign: `assets/scenarios/{tutorial,m1_first_hearth,m2_embers_at_dusk,m3_relic_road,m4_saltwind_crossing,m5_the_last_keep}.toml`, `assets/campaigns/aldermere_campaign.toml`, `assets/lang/en.toml`; `screens/campaign.rs` (+ `campaign_support.rs`) mission list/briefings with progress persisted at `~/.config/hearthfall/campaign.toml`, menu Campaign/Editor entries, scenario game glue (`app_scenario.rs`, `scenario_flow.rs`), `--demo campaign` and `docs/screenshots/phase22_campaign.png`; client tests `tests/editor.rs`, `tests/scenario_play.rs` — hermes
- 21.1–21.9 — phase 22 review fixes (round 1): `Condition::Research` treats `TechKind::Era` as satisfied once `player.era > def.era` (`tests/trigger_era.rs`); `leave_scenario` exits via `exit_match`/`leave_restore` with return-path tests in `tests/scenario_play.rs`; `spawn_unit`/`spawn_resource`/`spawn_building` moved to `world_spawn.rs` (`world.rs` 290 lines); asset scenario smoke test moved to `tests/scenario_assets.rs` (`tests/scenario.rs` 382 lines); editor `ELEVATION_BRUSH = 1` (3×3, label/test updated); M1 starts without a completed Hall — hermes
- 21.1–21.9 — phase 22 review fixes (round 2 / 22b): Test Play syncs live map paint via `EditorState::test_play_scenario()` (`tests/editor_test_play.rs`); added `building_complete` scenario trigger condition so M5's second win requires a completed `great_monument` (no timer win; `tests/scenario_assets.rs`); `en.toml`/campaign M1 briefings and messages mirror the corrected scenario text with consistency test `hf_data/tests/campaign_text.rs` — hermes
- 21.1–21.9 — phase 22 review fixes (round 3 / 22c): added `relics { player, count }` scenario trigger condition backed by `Player.relics` and required it alongside `units_in_area` in M3's win trigger (`m3_win_requires_three_units_in_abbey_and_a_delivered_relic` in `hf_sim/tests/scenario_assets.rs`, `relics_condition_parses_and_validates` in `hf_data/tests/scenario.rs`); removed the missing-file early return in `hf_data/tests/campaign_text.rs`; `scenario_roundtrip` now fails loudly instead of falling back to `scen.clone()` — hermes
- 21.1–21.9 — phase 22 review fixes (round 22e): editor Test Play Escape works after a win/lose trigger and the editor-origin post-game shows `Back to editor` via `ScenarioScreens::scenario_back_label()`; `finish_scenario_exit` restores the editor and clears `editor_saved`, with headless coverage in `tests/scenario_play.rs::editor_postgame_escape_and_back_restore_editor_and_clear_saved` — hermes
- 21.1–21.9 — phase 22 review fixes (round 22f): `spawn_units` resolves the unit def once and builds its pass grid with `crate::path::layer_for(unit)` so ship/amphibious `Effect::Spawn` works on water (`hf_sim/tests/trigger_water_spawn.rs`); the post-game back-button hit test is now the public pure helper `app_scenario::postgame_back_clicked` shared by `scenario_postgame_frame` and `tests/scenario_play.rs`, which drives Escape and a simulated centre click through `ScenarioScreens::finish_scenario_exit` — hermes
- 22.1 — options and accessibility: persistent `settings.toml` at `~/.config/hearthfall/settings.toml` (`Settings` with serde defaults, clamping, missing-file creation, corrupt-file fallback; `scaled(px, &Settings)`), Video/Audio/Gameplay/Hotkeys Options pages with pure `OptionAction`/`options_actions` hit testing, Save/Back, `--demo options`, colour-blind palettes in `render/player_colour.rs` and palette-aware unit tint, UI scale applied to HUD/command/queue panels — hermes
- 22.2 — audio and music hooks: `Audio` wrapper in `audio.rs` with `set_volumes(master, music, sfx)`, looping `play_music(assets_dir, name)` for `assets/music/<name>.wav` (missing file ignored), `stop_music`, per-sound amplitude through `PlaySoundParams`; client plays `ambient` on the menu and stops it in matches; volumes come from `Settings` — hermes
- 22.3 — `sim_bench` binary (generated map, mixed units per player, scripted AttackMove every 200 ticks, avg/p95 wall time + checksum print) and headless tests; performance pass replaced per-unit full-entity target scans with a per-tile spatial grid (`World::target_grid`), release 8 players/1600 units/500 ticks went from avg 49.5 ms (p95 57.5 ms) to avg 4.7 ms (p95 5.0 ms) with the same checksum — hermes
- 22.4 — packaging: `packaging/package.sh` stages `dist/hearthfall-linux/` (hearthfall, hf_server, gen_assets, sim_bench, replay_verify, ai_match, assets, docs, README, run.sh) and tars `dist/hearthfall-linux.tar.gz`; `packaging/package.ps1` stages `hearthfall-windows/` and zips it; `docs/RUNNING.md` covers build, host/join, LAN/direct connect, files, mods and packaging; mod overlay implemented in `hf_data::load_from_dir`/`load_default` over `mods/*/data` — hermes
- 22.5 — `README.md` rewritten: features (eras, factions, maps, modes, multiplayer, editor, campaign), run/demo flags, controls/hotkeys, architecture, tests, history pointers, known limits (lockstep exposes full state) — hermes
- 22.6 — optional matchmaking/ratings skipped and recorded in `docs/DECISIONS.md` (22.1–22.5 priority; relay remains direct/LAN only) — hermes

- 24 — phase 24 extra skirmish start: `app_skirmish.rs` `App::from_skirmish` builds real mapgen map/world with `apply_settings`/`apply_mode`, factions, AI opponents and victory; setup rows use real map/size/mode/opponents/difficulty values; `--skirmish` headless entry prints the one-line summary; `tests/skirmish_start.rs` — hermes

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
cargo test -p hf_sim --test research
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo tech --frames 700 --fixed-dt 50 --screenshot docs/screenshots/phase09.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo tech
cargo test -p hf_sim --test combat --test combat_damage --test projectile --test target --test target_priority
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo battle --frames 500 --fixed-dt 50 --screenshot docs/screenshots/phase10.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo battle
cargo test -p hf_sim --test vision --test vision_sight --test vision_world
cargo test -p hf_client --test app_fog
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo fog --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase11.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo fog
cargo test -p hf_net --test network -- --nocapture
cargo run -q -p hf_client -- --demo net
cargo run -q -p hf_server -- --port 47800
cargo run -q -p hf_client -- --net-host 47800
cargo run -q -p hf_client -- --net-connect 127.0.0.1:47800
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client
cargo test -p hf_client --test net_glue --test screens
cargo test -p hf_sim --test gate --test garrison --test tower --test siege
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo siege --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase13.png
cargo test -p hf_sim --test naval --test naval_combat
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo naval --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase14.png
cargo test -p hf_sim --test chaplain --test market --test trade --test diplomacy
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo support --frames 600 --fixed-dt 50 --screenshot docs/screenshots/phase15.png
cargo test -p hf_sim --test faction --test faction_a --test faction_b
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo factions --frames 300 --fixed-dt 50 --screenshot docs/screenshots/phase16.png
cargo test -p hf_mapgen
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo maps --map great_lake --players 4 --size 168 --frames 20 --screenshot docs/screenshots/phase17.png
cargo test -p hf_sim --test victory --test modes --test stats --test cheats
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo postgame --frames 20 --screenshot docs/screenshots/phase19.png
cargo test -p hf_sim --test orders
cargo test -p hf_client --test hotkeys
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo qol --frames 60 --fixed-dt 50 --screenshot docs/screenshots/phase20.png
cargo test -p hf_net --test save --test replay --test network_reconnect
cargo run -q -p hf_tools --bin replay_verify -- replays/<file>.hfr
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo replay --frames 20 --fixed-dt 50 --screenshot docs/screenshots/phase21.png
cargo test -p hf_client --test editor --test scenario_play
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo editor --frames 20 --screenshot docs/screenshots/phase22_editor.png
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo campaign --frames 20 --screenshot docs/screenshots/phase22_campaign.png
cargo run --release -q -p hf_tools --bin sim_bench -- --players 8 --units 1600 --ticks 500
sh packaging/package.sh && ls -l dist | head
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo options --frames 20 --screenshot docs/screenshots/phase23.png
