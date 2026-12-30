# Running Hearthfall

Hearthfall is a desktop RTS for Linux and Windows. This page covers building it from source,
running it, multiplayer, where files are stored, mods, packaging and tests.

## Requirements

- **Rust 1.99.1** (stable), edition 2024. `rust-toolchain.toml` selects the `stable` channel with
  `rustfmt` and `clippy`; install it with [rustup](https://rustup.rs).
- **Linux system packages** (X11, OpenGL and ALSA headers used by macroquad):

  ```sh
  sudo apt-get install libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev
  ```

- **Windows**: the default Rust MSVC toolchain (Visual Studio Build Tools with the C++ workload)
  is enough; the SPEC lists no extra system packages for Windows.

On a headless Linux machine, tests and the screenshot demos can run under
`xvfb-run -a -s "-screen 0 1280x720x24" ...`.

## Build and run from source

From the repository root:

```sh
cargo build --release                 # builds the client, server and tools
cargo run -q -p hf_client             # starts the game (main menu)
cargo run --release -q -p hf_client   # same, optimised
```

The client looks for `assets/` in the current working directory (falling back to the repo copy
compiled into the binary). Use `--assets <dir>` to point at another asset directory.

### Client command line

| Flag | Meaning |
|---|---|
| `--assets <dir>` | Assets directory (sprites, sounds, music). |
| `--size <WxH>` | Window size, e.g. `--size 1280x720`. A bare number (`--size 168`) is the map side length for `--demo maps`. |
| `--demo <name>` | Open a built-in demo instead of the menu (list below). |
| `--frames <n>` | Quit after `n` frames (default 30); used with `--screenshot`. |
| `--screenshot <path>` | Save a screenshot on the last frame instead of quitting with a window. |
| `--fixed-dt <ms>` | Advance the simulation clock by a fixed number of milliseconds per frame. |
| `--click <x> <y>` | Inject a click at screen coordinates on the first frame and print the tile under it. |
| `--map <name>` | Generated map for `--demo maps` (default `great_lake`). |
| `--players <n>` | Player count for `--demo maps` (default 4). |
| `--seed <n>` | Seed for `--demo maps` (default 1). |
| `--replay <file.hfr>` | Open a specific replay file in the replay viewer. |
| `--demo net` | Headless in-process two-client loopback match (no window); prints the final turn and checksum. |
| `--net-host <port>` | Headless scripted host smoke client running its own relay on `<port>`. |
| `--net-connect <addr>` | Headless scripted guest smoke client connecting to `addr`, e.g. `127.0.0.1:47800`. |

`--net-host` and `--net-connect` are automated smoke clients, not the interactive menu. For a
normal match, start the client without flags and use the menu (see below).

Built-in `--demo` names: `terrain` (default), `empty`, `sprites`, `match`, `pathing`, `economy`,
`build`, `tech`, `battle`, `fog`, `siege`, `naval`, `support`, `factions`, `maps`, `postgame`,
`qol`, `replay`, `editor`, `campaign`, `options`. Unknown names fall back to `terrain`.

Example — render a screenshot of the campaign screen without a display:

```sh
xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo run -q -p hf_client -- --demo campaign --frames 20 --screenshot /tmp/hearthfall.png
```

### Server and tools

```sh
cargo run -q -p hf_server -- --port 47800
cargo run --release -q -p hf_tools --bin gen_assets -- --out assets
cargo run --release -q -p hf_tools --bin sim_bench -- --players 8 --units 1600 --ticks 2000
cargo run --release -q -p hf_tools --bin replay_verify -- replays/<file>.hfr
cargo run --release -q -p hf_tools --bin ai_match -- --a standard --b hard --matches 1
```

- `hf_server [--port <port>]` runs one relay lobby and prints the bound address. Default port is
  47800; `--port 0` picks an ephemeral port. Stop it with Ctrl+C.
- `gen_assets` regenerates placeholder sprites (`assets/sprites/atlas.png` + `atlas.toml`) and WAV
  sounds; it is deterministic.
- `sim_bench [--players 8] [--units 1600] [--ticks 2000] [--seed 1]` measures average/p95 tick time
  in release mode and prints a checksum. The performance target is an average tick under 10 ms with
  8 players and 1,600 units.
- `replay_verify <file.hfr>` replays a recording headlessly and checks its final checksum.
- `ai_match` runs AI-vs-AI matches (`--a`/`--b` difficulty: novice, easy, standard, hard, brutal;
  `--matches`, `--seed`, `--map`, `--size`, `--max-ticks`, `--report <file>`).

If a `sim_bench` or `ai_match` binary is missing from a build, `cargo build --release` has not
built the workspace tools yet; run it from the repository root.

## Hosting and joining a match

Hearthfall multiplayer is deterministic lockstep over TCP (default port **47800**), with a
maximum of 8 seats plus spectators. The relay does not run the simulation; every client does.

### Hosting from the menu

1. Start the client (`cargo run -q -p hf_client` or `./run.sh` in a package) and enter a player
   name at the top of the main menu.
2. Click **Host**. The client starts a relay on port 47800 (falling back to an ephemeral port if
   47800 is busy), connects to it, advertises the lobby on the LAN and opens the lobby screen.
3. Share the address shown in the lobby (`<ip>:<port>`), or let players on the same LAN find it.
4. In the lobby, click **Ready**; the host presses **Start**.

### Joining from the menu

- **LAN:** press **Refresh LAN**. The client browses for hosts for 400 ms via UDP broadcast on
  port **47801** and lists them; click a row to join it.
- **Direct:** type `ip:port` (for example `127.0.0.1:47800`) in the join address field and press
  **Join**.

### Relay server for direct play

To host without the menu (for example on a VPS or a machine outside the LAN):

```sh
./hf_server --port 47800
```

The server listens on `0.0.0.0:47800`. Players then start the normal client, enter the server's
`ip:port` in the join field and click **Join**. One process serves one lobby. Relay traffic is
plain TCP; there is no encryption or authentication. Open/forward TCP 47800 (and UDP 47801 for
LAN discovery on a local network).

### Lobby and match rules

- All players must have the same game-data hash. The relay rejects a client whose hash differs
  (`RejectReason::DataHash`, shown as a chat error in the lobby) and the match will not start.
- The lobby supports up to 8 slots (host, humans, AI seats), team/colour assignment, chat
  (`Enter`), ready flags, and host-only match settings (speed, population, map, size, start/end
  era, reveal map, lock teams, treaty minutes, cheats).
- A turn is 4 ticks (200 ms) at the fixed 20 ticks/s rate. Input delay is 2 turns (2–6 turns is the
  supported range). Clients exchange checksums every 20 turns; on a mismatch the match pauses,
  reports the turn and writes a dump to `logs/desync_<turn>_slot<slot>.txt`.
- If a client disconnects mid-match, the others wait (`Waiting`); lockstep resumes if that client
  reconnects with its seat token. The host can drop the seat instead of waiting forever.
- Clients that connect after the match has started become spectators (they receive the full
  history via `Catchup` and every following turn bundle; their input is ignored).

## Where files live

All relative paths are relative to the working directory the client was started in (the packaged
`run.sh` / `run.ps1` changes into its own folder first). Config files live under `$HOME`.

| What | Location |
|---|---|
| Saves (`.hfsave`) | `saves/<timestamp>.hfsave` — written from the pause screen; listed under **Load** on the main menu. |
| Replays (`.hfr`) | `replays/<timestamp>.hfr` — recorded automatically for standard matches; browsed from **Replays** or opened with `--replay <file>`. |
| Desync dumps | `logs/desync_<turn>_slot<slot>.txt` |
| Settings (video, audio, gameplay, hotkeys) | `~/.config/hearthfall/settings.toml` (on Unix `$HOME`; created with defaults when missing, checked in the **Options** screen). |
| Hotkey bindings | stored inside `~/.config/hearthfall/settings.toml` (Options → Hotkeys, Save). |
| Campaign progress | `~/.config/hearthfall/campaign.toml` — `completed = [...]` list of won mission ids. |
| Scenarios | `assets/scenarios/*.toml`; editor saves write `assets/scenarios/editor_<n>.toml` (lowest free `n`). |
| Campaign definition | `assets/campaigns/aldermere_campaign.toml` |

A corrupt settings/hotkeys/campaign file falls back to defaults and reports an error rather than
crashing.

## Mods

Mods use the layout `mods/<name>/data/<file>.toml`. Any of the five data files (`units.toml`,
`buildings.toml`, `resources.toml`, `techs.toml`, `factions.toml`) placed there replaces the
matching file from `assets/data`. Mods are discovered in `mods/` under the working directory
(which `run.sh`/`run.ps1` set to the install folder), next to the executable, or next to the
assets tree. Mod directories are applied in sorted name order, so a later mod wins when two mods
override the same file (`mods/a_first` before `mods/b_second`).

The loader (`hf_data::load_default` for the built-in client and `hf_data::load_from_dir` for
explicit directories) reads the built-in data first and overlays the mod files afterwards; delete
the `mods/` folder to return to unmodded play.

All players in a multiplayer match must share the same data hash. The relay computes each
client's hash from the loaded definitions and rejects a client whose hash differs
(`RejectReason::DataHash`, shown as a chat error in the lobby); the match will not start without
matching data. The hash is not currently displayed on screen, so distribute the same mod files
(or the same `assets/` and `mods/` tree) to everyone before hosting.

## Packaging

Both scripts run `cargo build --release` from the repository root, stage a clean directory under
`dist/`, then archive it. They are idempotent (the previous stage and archive are replaced).

- **Linux** — `packaging/package.sh` (POSIX sh; run as `sh packaging/package.sh` from the repo
  root or from anywhere):

  ```
  dist/hearthfall-linux/
    hearthfall        (copy of target/release/hf_client)
    hf_server
    gen_assets  sim_bench  replay_verify  ai_match
    assets/  docs/  README.md
    run.sh            (cd's to its own directory and execs ./hearthfall "$@")
  dist/hearthfall-linux.tar.gz
  ```

  Unpack with `tar xzf hearthfall-linux.tar.gz`, then launch with `./hearthfall-linux/run.sh`
  (or `./hearthfall` from inside that folder). `run.sh` passes all arguments through, so
  `./hearthfall-linux/run.sh --demo campaign` works the same as the source run.

- **Windows** — `packaging/package.ps1` (PowerShell):

  ```
  powershell -ExecutionPolicy Bypass -File packaging\package.ps1
  ```

  Produces `dist/hearthfall-windows/` with `hearthfall.exe` (copy of `hf_client.exe`),
  `hf_server.exe`, `gen_assets.exe`, `sim_bench.exe`, `replay_verify.exe`, `ai_match.exe`,
  `assets\`, `docs\`, `README.md` and `run.ps1`, archived to
  `dist/hearthfall-windows.zip`. Launch with `.\run.ps1` (or `.\hearthfall.exe`) from that folder.
  The packaged binaries expect `assets\` next to them, which `run.ps1` sets up by changing into its
  own directory first.

## Tests and benchmarks

```sh
./check.sh      # cargo fmt --all; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace
./check.ps1     # Windows equivalent
```

All simulation tests run headless without a window. Individual targets can be run with
`cargo test -p <crate> [--test <name>]`. For performance:

```sh
cargo run --release -q -p hf_tools --bin sim_bench
cargo run --release -q -p hf_tools --bin sim_bench -- --players 8 --units 1600 --ticks 500
```
