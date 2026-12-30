# Hearthfall

Hearthfall is an original medieval real-time strategy game for desktop, written in Rust with
macroquad. You gather food, timber, gold and stone, raise a settlement, advance through four eras,
train armies and navies, and fight for the valley — alone against the AI, with friends in
deterministic lockstep multiplayer, or in a hand-built scenario.

- Specification: [docs/SPEC.md](docs/SPEC.md)
- Running, multiplayer, files, mods and packaging: [docs/RUNNING.md](docs/RUNNING.md)
- Design decisions log: [docs/DECISIONS.md](docs/DECISIONS.md)
- Phase/task history: [docs/PHASES.md](docs/PHASES.md)
- Network protocol: [docs/PROTOCOL.md](docs/PROTOCOL.md)

## Features

**Economy and ages.** Four resources (Food, Timber, Gold, Stone) and four eras: **I Founding**,
**II Freehold**, **III Stronghold**, **IV Dominion**. 55 units (settlers, infantry, archers,
cavalry, siege engines, ships, chaplains, trade wagons), 25 buildings from the Hall up to the
Keep, Great Monument and Bombard Tower, and 60 technologies across economy, Forge, Academy and
Abbey lines. Data-driven definitions live in `assets/data/` (`units.toml`, `buildings.toml`,
`resources.toml`, `techs.toml`, `factions.toml`, `build_orders.toml`).

**Eight factions**, each with two bonuses, a team bonus, a unique unit and two unique
technologies: Aldermere, Korvash, Durnholt, Saltreach, Vaelmark, Sunmarch, Thornwood, Ashfeld.

**Combat and support.** Counters, armor and bonuses, elevation, projectiles with travel time and
accuracy, stances, formations (Line, Box, Staggered, Flank), garrison and Town Bell, walls and
gates, towers and siege (rams, bolt throwers, boulder engines, bombards, Great Sling), naval
warfare and transports, fishing, markets, tribute, trade, diplomacy, relics, and Chaplain healing
and conversion.

**Eight generated maps** from the integer-only, seeded generator: Open Plains, Deepwood, Islands,
Twin Rivers, Great Lake, Walled Holds, Highlands, Coastline. Sizes 120, 144, 168, 200, 220 and 240
tiles; every start is fairness-checked.

**Modes and victory.** Game modes Skirmish, Abundance, Head Start, Nomad and Crown; victory
conditions Conquest, Great Monument, Relics, Timed, Score target, Crown and Hilltop. Score,
statistics and a post-game table/timeline. AI opponents on five difficulties (Novice, Easy,
Standard, Hard, Brutal), up to 8 players.

**Multiplayer.** Deterministic lockstep over TCP (default port 47800), up to 8 players plus
spectators. Host or join from the main menu, direct `ip:port` connect, LAN discovery via UDP
broadcast on port 47801, a standalone relay `hf_server`, periodic checksums with desync dumps,
reconnect with seat tokens, and spectator catch-up. See [docs/RUNNING.md](docs/RUNNING.md).

**Scenario editor, triggers and campaign.** In-game editor for terrain and elevation painting,
placing objects (units, buildings, resource nodes), setting players, diplomacy and victory, and
editing triggers. Conditions include timer, object destroyed, units in area, resources, research,
building complete and relics; effects include message, spawn, give resources, change diplomacy,
move camera, win and lose. **Test Play** jumps straight into the edited scenario. The campaign
*The Aldermere Chronicles* ships with a tutorial and five missions: A Hearth in the Wilds, Embers
at Dusk, The Relic Road, The Saltwind Crossing and The Last Keep.

**Persistence, options and accessibility.** Saves (`.hfsave`), automatic replays (`.hfr`) with a
replay browser (0.5x–4x speed, player-view switching) and `replay_verify`, campaign progress,
load screen, options for video (fullscreen, UI scale, FPS), audio volumes, colour-blind player
palette, edge scrolling, and a fully rebindable hotkey table. Placeholder sprites and synthesized
sounds are generated deterministically by `gen_assets` and can be replaced file-for-file.

## Quick start

Requirements: Rust 1.99.1 (edition 2024). On Linux also install:

```sh
sudo apt-get install libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev
```

```sh
cargo run -q -p hf_client                    # start the game (main menu)
cargo run -q -p hf_server -- --port 47800    # standalone relay server
```

Or build an optimised binary and package it:

```sh
cargo build --release
sh packaging/package.sh                      # -> dist/hearthfall-linux.tar.gz (Linux)
powershell -ExecutionPolicy Bypass -File packaging\package.ps1   # -> dist/hearthfall-windows.zip
```

A Linux package is unpacked with `tar xzf hearthfall-linux.tar.gz` and launched with
`./hearthfall-linux/run.sh` (or `./hearthfall` from inside that folder). The Windows zip contains
`hearthfall.exe`, the tools and `run.ps1`.

### Demo and automation flags

`hf_client` accepts these flags (details in [docs/RUNNING.md](docs/RUNNING.md)):

- `--demo <name>` — open a built-in demo instead of the menu: `terrain`, `empty`, `sprites`,
  `match`, `pathing`, `economy`, `build`, `tech`, `battle`, `fog`, `siege`, `naval`, `support`,
  `factions`, `maps`, `postgame`, `qol`, `replay`, `editor`, `campaign`, `options`, or `net` (headless
  two-client loopback match).
- `--screenshot <file>`, `--frames <n>`, `--fixed-dt <ms>`, `--click <x> <y>` — deterministic
  capture and input scripting for screenshots and tests.
- `--assets <dir>` — assets directory override.
- `--size <WxH>` — window size (a bare number such as `--size 168` sets the map side for
  `--demo maps`), `--map <name>`, `--players <n>`, `--seed <n>` — generated-map options for
  `--demo maps`.
- `--replay <file.hfr>` — open a replay directly.
- `--demo net`, `--net-host <port>`, `--net-connect <addr>` — headless network smoke runs (not the
  interactive menu).

## Controls

All keyboard bindings below are defaults and can be changed in **Options → Hotkeys** (stored in
`~/.config/hearthfall/settings.toml`).

| Action | Default key |
|---|---|
| Idle settler | `.` |
| Idle military | `,` |
| Go to Hall | `H` |
| Jump to last alert | `Space` |
| Chat | `Enter` |
| Pause | `F3` |
| Attack-move | `A` |
| Patrol | `V` |
| Guard | `B` |
| Follow | `N` |
| Stop | `S` |
| Control groups 0–9 | `Ctrl+0` … `Ctrl+9` |
| Command grid (16 slots) | `Q W E R T Y U I O P A S D F G H` |
| Cancel build placement | `Escape` |

Notes: `A` and `S` are intentionally shared between the command grid and attack-move/stop in the
default table; the grid acts on the selected unit/building's command panel and the Options editor
rejects duplicate bindings if you rebind.

**Mouse.** Left-click selects a unit, building or your own structure; drag a box to select units;
hold `Shift` to add to or toggle the selection. Right-click gives the context order (move, gather,
attack, build/repair, enter/garrison, set rally point); `Shift` with an order queues it. Click the
command grid to train, research, build or use abilities. Click the minimap to move the camera and
use its buttons for filters and pings. Middle-drag pans the camera, the mouse wheel zooms, and
`W A S D` / arrow keys or screen-edge scrolling (optional) also pan.

## Architecture

Workspace crates under `crates/`:

| Crate | Role |
|---|---|
| `hf_core` | `Pos`, ids, PCG32 RNG, integer math, shared constants. |
| `hf_data` | TOML definitions (units, buildings, resources, techs, factions, scenarios), validation, data hash. |
| `hf_sim` | Deterministic simulation: `World`, commands, entity store, pathfinding, all systems (production, research, movement, gather, build, combat, projectiles, heal, convert, garrison, trade, market, herd, formation, stance, death, vision, victory, triggers), saves/replays core. |
| `hf_mapgen` | Seeded integer-only map generator for the 8 maps plus fairness checks. |
| `hf_ai` | Deterministic AI (`Game` owns a `World` and AI states): economy, build orders, military, scouting, naval, difficulty. |
| `hf_net` | Framing, protocol, relay server, client, lockstep session, LAN discovery, replays, saves. |
| `hf_client` | macroquad desktop client: rendering, HUD, screens, editor, campaign, audio, settings. |
| `hf_server` | Headless relay server binary (`hf_server --port 47800`). |
| `hf_tools` | Headless tools: `gen_assets`, `sim_bench`, `replay_verify`, `ai_match`. |

Dependency direction (never reversed): `hf_core → hf_data → hf_sim → {hf_mapgen, hf_ai}`;
`hf_net → hf_sim`; `hf_client → all`. `hf_tools` and `hf_server` depend on what they need and
never link `hf_client`. Determinism holds in `hf_core`, `hf_data`, `hf_sim`, `hf_mapgen` and
`hf_ai`: no floats, no hash maps or wall clocks, fixed 20 ticks/s, one seeded PCG32 in `World`,
integer positions (1 tile = 1000 units) and thousandths for resources.

## Tests and performance

```sh
./check.sh     # cargo fmt --all; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace
./check.ps1    # Windows equivalent
cargo test -p hf_sim --test determinism
cargo run --release -q -p hf_tools --bin sim_bench
```

Tests are headless and cover every simulation system, determinism (same seed and command script
must yield identical checksums), a 2,000-tick in-process network match with matching checksums,
replay verification, saves, reconnect/spectators, the client screens and hotkeys, the editor and
campaign scenarios. `sim_bench` measures the performance target (8 players, 1,600 units, average
tick under 10 ms in release).

## History

Work was done in phases (`M0` setup through `M22` finish) following [docs/SPEC.md](docs/SPEC.md) §12.
See [docs/PHASES.md](docs/PHASES.md) for the phase table and status, [docs/DECISIONS.md](docs/DECISIONS.md)
for recorded design choices and [docs/specs/](docs/specs/) for each phase's task brief.

## Known limits

- **Lockstep reveals full state to clients.** Deterministic lockstep requires every connected
  client to run the whole simulation, so every client receives the complete world state and all
  commands. Fog of war is enforced by the client renderer only; a modified client can reveal the
  whole map or peek at opponents. The relay cannot prevent map hacks.
- **No matchmaking, accounts or ratings.** Task 22.6 (optional accounts, matchmaking queue and
  Elo on `hf_server`) is not implemented. There is no lobby browser, player authentication or
  ranked play; join a server by direct `ip:port` or LAN discovery.
- **No transport security.** The relay protocol is plain TCP with postcard payloads: no
  encryption, no passwords, and any peer that can reach port 47800 and has the same game-data
  hash can take a free seat. Treat it as LAN/friends play or tunnel it over a VPN.
- **Disconnect handling is stall-and-wait.** If a player drops, lockstep pauses and waits for
  their reconnect (the host can drop the seat); the relay does not take over the seat with AI.
- **Mods override whole data files.** `mods/<name>/data/*.toml` files are overlaid in sorted mod
  order after the built-in `assets/data` definitions (see [docs/RUNNING.md](docs/RUNNING.md#mods)).
  Every player in a match must install identical data/mod files so their data hashes match; there
  is no per-mod compatibility check beyond the hash.
- **Data definitions are compiled into the client.** `--assets` changes sprites, sounds and other
  asset files, not the built-in unit/building/tech tables; mods come from `mods/*/data`.
- **Assets are placeholders.** Sprites and sounds are procedurally generated placeholders meant to
  be replaced file-for-file; there is no level-of-detail or 3D rendering.
- **Balance is tuned by the project's own `ai_match` runs**, not by external playtesting; expect
  numbers to shift as data files change.
