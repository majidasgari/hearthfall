# HEARTHFALL: Build Specification and Agent Instructions

> This file lives at `docs/SPEC.md`. If you received it as a chat message, save it there first.

You are a senior Rust game developer. Build **Hearthfall**, an original medieval real-time strategy (RTS) game for desktop, with single player and multiplayer. It belongs to the classic "gather, build, advance through eras, fight" genre. It must have its **own** names, factions, stats, art, sounds, maps and story. Never copy assets, text, names or data files from any existing game.

---

## 1. HOW YOU MUST WORK (read at the start of every session)

1. Read `AGENTS.md`, then `PROGRESS.md`, then the SPEC sections your task needs.
2. Do **exactly one task** (for example `4.2`) from section 12, in order. Never skip ahead.
3. Before coding, write a short plan (max 10 lines): files to touch, types to add, tests to write.
4. After coding, run `./check.sh` (Windows: `check.ps1`). It runs:
   ```
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. A task is done only when its **Done when** line is true AND the check passes.
6. Then update `PROGRESS.md`, run `git commit -m "task X.Y: ..."`, and **stop**. Tell the user how to try the result by hand.
7. **Never invent library APIs.** If unsure, read the crate source in `~/.cargo/registry/src/` or run `cargo doc`.
8. Never change dependency versions or add a crate without asking the user.
9. Never delete or weaken a test to make it pass.
10. Keep every source file under 400 lines. Split into modules when needed.
11. No `todo!()`, `unimplemented!()` or silent stubs in finished tasks. No `unwrap()` on file, network or user input.
12. If the same error survives 3 attempts: write the error, what you tried, and your best guess under `## Blocked` in `PROGRESS.md`, then stop and ask.
13. If this spec is unclear or contradictory, choose the simplest option and record it in `docs/DECISIONS.md`.

`PROGRESS.md` format:
```
## Current task
## Done        (task id, one line, commit hash)
## Blocked
## Known bugs
## How to run
```

---

## 2. TECH STACK

| Need | Choice |
|---|---|
| Language | Rust stable, edition 2024 |
| Window, 2D drawing, input, audio | `macroquad` =0.4.16, feature `audio` |
| Serialization | `serde` 1 + `postcard` 1 (binary: network, saves, replays) |
| Game data | TOML files, `toml` 0.9 |
| Networking | `std::net` TCP + `std::thread` + `std::sync::mpsc` (no async runtime) |
| Fixed math, RNG, pathfinding, ECS, UI widgets | Write them yourself (small, deterministic) |

Do **not** use Bevy, tokio, rayon, bincode, or any physics engine.

Root `Cargo.toml`:
```toml
[workspace]
resolver = "3"
members = ["crates/*"]

[workspace.package]
edition = "2024"
version = "0.1.0"

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
postcard = { version = "1", features = ["use-std"] }
toml = "0.9"
macroquad = { version = "=0.4.16", features = ["audio"] }

[profile.dev.package."*"]
opt-level = 3

[profile.release]
lto = true
codegen-units = 1
```
Commit `Cargo.lock`. Linux build packages: `libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev`.

---

## 3. FOLDER STRUCTURE

Create files only when a task needs them.

```
hearthfall/
├── Cargo.toml  Cargo.lock  rust-toolchain.toml  .gitignore
├── AGENTS.md  PROGRESS.md  README.md  check.sh  check.ps1
├── docs/        SPEC.md  DECISIONS.md  PROTOCOL.md
├── crates/
│   ├── hf_core/   src/{lib,pos,ids,rng,math,consts}.rs
│   ├── hf_data/   src/{lib,defs_unit,defs_building,defs_tech,defs_faction,load,validate,hash}.rs
│   ├── hf_sim/    src/{lib,world,entity,store,player,map,command,apply,event,checksum}.rs
│   │              src/path/{mod,astar,flowfield,queue}.rs
│   │              src/systems/{mod,production,research,movement,gather,construct,
│   │                 combat,projectile,heal,convert,garrison,trade,market,
│   │                 herd,formation,stance,death,vision,victory,trigger}.rs
│   ├── hf_mapgen/ src/{lib,noise_int,placement,fairness}.rs  src/maps/*.rs
│   ├── hf_ai/     src/{lib,game,state,economy,build_order,military,scout,naval,difficulty}.rs
│   ├── hf_net/    src/{lib,frame,protocol,client,server,session,lan,replay,save}.rs
│   ├── hf_client/ src/{main,app,assets,audio,camera,iso,selection,input,hotkeys,settings}.rs
│   │              src/render/{mod,terrain,entities,fog,effects,minimap}.rs
│   │              src/ui/{mod,widgets,hud,command_panel,info_panel,tooltip,chat,alerts}.rs
│   │              src/screens/{menu,setup,lobby,game,pause,postgame,options,replays,load,editor,campaign}.rs
│   ├── hf_server/ src/main.rs          (headless relay server)
│   └── hf_tools/  src/bin/{gen_assets,sim_bench,replay_verify,ai_match}.rs
└── assets/
    ├── data/   units.toml buildings.toml techs.toml factions.toml resources.toml maps.toml
    ├── lang/   en.toml
    ├── sprites/  sounds/  music/
    └── scenarios/  campaigns/
```

Dependency direction (never reverse it):
`hf_core → hf_data → hf_sim → {hf_mapgen, hf_ai}`; `hf_net → hf_sim`; `hf_client → all`.

---

## 4. NON-NEGOTIABLE ARCHITECTURE

### 4.1 Determinism (multiplayer depends on it)
`hf_core`, `hf_sim`, `hf_mapgen`, `hf_ai` must produce bit-identical results on every computer.

- **No `f32` or `f64`.** Add `#![deny(clippy::float_arithmetic)]` to each of these crates.
- **No `HashMap`, `HashSet`, `Instant`, `SystemTime`.** Use `Vec`, `BTreeMap`, `BTreeSet`. Put this in each crate's `clippy.toml`:
  `disallowed-types = ["std::collections::HashMap","std::collections::HashSet","std::time::Instant","std::time::SystemTime"]`
- No threads inside the simulation. No `usize` in serialized state.
- All randomness comes from one seeded PCG32 stored in `World`.
- Ties are always broken by `EntityId`.
- Fixed tick: **20 ticks per second**. Game speed changes how often ticks run, never what a tick does.

### 4.2 Units of measure (integers only)
- 1 tile = 1000 position units.
- Speed: units per second (all multiples of 20, so per-tick is exact).
- Resources are stored in thousandths (`i64`).
- Durations: data files use seconds or ms; convert to ticks on load.

### 4.3 The one data flow
```
input → Command → Session (local or network) → turn bundle → Game::step → World
                                                                 ↓ read only
                                                              renderer / UI / audio
```
The client **never** changes `World` directly. Single player uses the same path with an in-process server. Build it this way from the first day.

### 4.4 Core types
```rust
pub struct Pos { pub x: i32, pub y: i32 }
pub struct EntityId { pub index: u32, pub generation: u32 }
pub struct PlayerId(pub u8);          // 0..=7, 255 = nature
pub struct DefId(pub u16);            // index into loaded definitions

pub struct Entity {
    pub id: EntityId, pub def: DefId, pub owner: PlayerId,
    pub pos: Pos, pub hp: i32,
    pub unit: Option<UnitState>,
    pub building: Option<BuildingState>,
    pub resource: Option<ResourceState>,
}

pub enum Command {
    Move{units,to,queue}, AttackMove{units,to,queue}, Attack{units,target,queue},
    Gather{units,target,queue}, Build{units,def,tile,queue}, Repair{units,target,queue},
    Patrol{units,to}, Guard{units,target}, Follow{units,target}, Stop{units},
    SetStance{units,stance}, SetFormation{units,formation},
    Garrison{units,target}, Ungarrison{building}, TownBell{hall,ring},
    Train{building,def,count}, CancelQueue{building,slot}, Research{building,def},
    SetRally{building,target}, Delete{entity}, Deploy{units,deployed},
    MarketBuy{res}, MarketSell{res}, Tribute{to,res,amount}, SetDiplomacy{to,relation},
    Resign, Cheat{code}   // Cheat only if the lobby enabled it
}

impl World {
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>);
    pub fn checksum(&self) -> u64;    // FNV-1a over postcard bytes of the whole World
}
```
`Entity` storage is `Vec<Option<Entity>>` with a free list and generation counters. `SimEvent` (attacked, built, died, research done) drives sounds and alerts and is not part of state.

**Every command is validated in the simulation** (ownership, alive, cost, era, space). Invalid commands are ignored, never panic.

System order inside `step`: commands → AI-independent order processing → production/research → path queue → movement → gather/build/heal/convert/trade → combat → projectiles → deaths → vision (every 4 ticks) → triggers → victory.

---

## 5. GAME RULES

### 5.1 Basics
- Resources: **Food, Timber, Gold, Stone**.
- Eras: **I Founding, II Freehold, III Stronghold, IV Dominion**.
- Default start: 200 F, 200 T, 100 G, 200 S, 1 Hall, 3 Settlers, 1 Outrider (starts in any era).
- Population limit: 200 by default (lobby: 25 to 500).

| Advance to | Cost | Seconds | Requires |
|---|---|---|---|
| II | 450F | 100 | 2 different of Granary, Sawpit, Quarry Post, Barracks, Harbor |
| III | 700F 300G | 135 | 2 different of Archery Yard, Stables, Forge, Market |
| IV | 1000F 750G | 165 | 2 different of Engine Works, Abbey, Academy, or 1 Keep |

### 5.2 Gathering (rate per second in thousandths; carry 10)
| Source | Amount | Rate | Notes |
|---|---|---|---|
| Berry bush | 130 F | 320 | |
| Goat (herdable) | 100 F | 340 | claimed by the first unit that sees it; stealable |
| Elk (huntable) | 140 F | 400 | flees; meat decays 0.25/s |
| Tusker (dangerous) | 340 F | 400 | fights back; lure to Hall |
| Field | 200 F | 360 | one worker; reseed costs 70T; auto-reseed queue |
| Shore fish | 220 F | 400 | |
| Deep fish / Fish Trap | 220 / 700 F | 300 | Fishing Skiff only |
| Tree | 100 T | 380 | removed when empty; opens paths |
| Gold tile | 800 G | 360 | |
| Stone tile | 350 S | 340 | |

Settlers walk to the nearest valid drop-off when full, then return. When a source runs out they pick the nearest similar one within 8 tiles. After building a drop-off they start gathering automatically.

### 5.3 Buildings
| Building | Era | Cost | Build s | HP | Size | Function |
|---|---|---|---|---|---|---|
| Hall | I (extra from III) | 300T 120S | 140 | 2400 | 4×4 | trains Settler, eras, all drop-off, pop 5, garrison 15 |
| Cottage | I | 30T | 25 | 550 | 2×2 | pop 5 |
| Granary | I | 100T | 35 | 600 | 2×2 | food drop-off, Field upgrades |
| Sawpit | I | 100T | 35 | 600 | 2×2 | timber drop-off and upgrades |
| Quarry Post | I | 100T | 35 | 600 | 2×2 | gold/stone drop-off and upgrades |
| Field | I | 70T | 15 | 480 | 3×3 | walkable food |
| Harbor | I | 140T | 35 | 1800 | 3×3 | shore only; ships |
| Barracks | I | 160T | 50 | 1200 | 3×3 | infantry |
| Outpost | I | 25T 5S | 15 | 500 | 1×1 | sight 8 |
| Palisade / Timber Gate | I | 3T / 30T | 6 / 30 | 250 / 400 | 1×1 / 1×4 | |
| Archery Yard | II | 180T | 50 | 1500 | 3×3 | needs Barracks |
| Stables | II | 190T | 50 | 1500 | 3×3 | needs Barracks |
| Forge | II | 160T | 40 | 2100 | 3×3 | attack/armor upgrades |
| Market | II | 180T | 60 | 1800 | 4×4 | buy, sell, tribute, trade |
| Watchtower | II | 50T 125S | 80 | 1000 | 1×1 | atk 5, range 8, garrison 5 |
| Stone Wall / Stone Gate | II | 5S / 30S | 10 / 70 | 900 / 2700 | 1×1 / 1×4 | |
| Fish Trap | II | 100T | 40 | 50 | 1×1 | water |
| Engine Works | III | 220T | 40 | 1500 | 3×3 | needs Forge |
| Abbey | III | 190T | 40 | 2100 | 3×3 | Chaplains, relics |
| Academy | III | 230T | 60 | 2100 | 4×4 | advanced technologies |
| Keep | III | 100T 600S | 200 | 4800 | 4×4 | unique unit, Great Sling, atk 11, range 8, garrison 20, pop 20 |
| Bombard Tower | IV | 125S 100G | 80 | 2200 | 1×1 | atk 100, range 8, needs research |
| Great Monument | IV | 1200T 900G 900S | 900 | 4800 | 5×5 | victory condition |

Extra builders each add 35% of one builder's speed. Buildings show construction stages. Walls and gates are placed by dragging. Gates open for owner and allies and can be locked.

### 5.4 Units (speed = position units/s, range in tiles, reload in ms)
For upgrade rows, "Cost" is the research cost that upgrades all existing units of that line.

| Unit | Era | From | Cost | Train s | HP | Atk | Armor melee/pierce | Range | Reload | Speed | Bonus / special |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Settler | I | Hall | 50F | 22 | 30 | 3 | 0/0 | 0 | 2000 | 900 | gather, build, repair |
| Levy | I | Barracks | 55F 15G | 22 | 45 | 5 | 0/0 | 0 | 2000 | 960 | |
| ↳ Footman | II | | 120F 50G | | 50 | 7 | 0/1 | | | | |
| ↳ Swordguard | III | | 220F 90G | | 65 | 10 | 1/1 | | | | |
| ↳ Warden | IV | | 600F 350G | | 80 | 13 | 1/2 | | | | |
| Spear Levy | II | Barracks | 35F 30T | 22 | 45 | 3 | 0/0 | 0 | 3000 | 1000 | +12 mounted |
| ↳ Pikeman / Halberd Guard | III/IV | | 215F 90G / 300F 500G | | 55/65 | 4/6 | 0/0 | | | | +18/+28 mounted |
| Bowman | II | Archery Yard | 30T 45G | 30 | 30 | 4 | 0/0 | 4 | 2000 | 960 | +3 spear |
| ↳ Marksman / Sharpshot | III/IV | | 130F 100G / 350F 300G | | 36/42 | 5/6 | 0/0, 1/1 | 5 | | | +3 spear |
| Javelineer | II | Archery Yard | 30F 35T | 22 | 32 | 2 | 0/3 | 4 (min 1) | 3000 | 960 | +4 archer |
| ↳ Veteran Javelineer | III | | 230F 130T | | 36 | 3 | 0/4 | 5 | | | +5 archer |
| Horsebow | III | Archery Yard | 45T 65G | 30 | 55 | 6 | 0/0 | 4 | 2000 | 1400 | mounted archer |
| Gunner | IV | Archery Yard | 45F 50G | 34 | 38 | 16 | 0/0 | 7 | 3400 | 960 | accuracy 70%, +8 infantry |
| Outrider | II | Stables | 80F | 30 | 55 | 4 | 0/2 | 0 | 2000 | 1360 | sight 8, +8 cleric, auto-scout |
| ↳ Lancer / Vanguard Lancer | III/IV | | 150F 50G / 500F 600G | | 70/85 | 7/9 | 0/2, 1/3 | | | 1500 | |
| Knight | III | Stables | 65F 70G | 32 | 110 | 11 | 2/2 | 0 | 1800 | 1300 | |
| ↳ Paragon | IV | | 1200F 700G | | 150 | 14 | 3/3 | | | | |
| Dune Rider | III | Stables | 55F 60G | 26 | 95 | 6 | 0/0 | 0 | 2000 | 1460 | +12 mounted |
| War Beast | III | Stables | 130F 80G | 34 | 300 | 14 | 1/2 | 0 | 2200 | 740 | splash melee |
| Chaplain | III | Abbey | 100G | 45 | 35 | 0 | 0/0 | 8 | | 700 | heal, convert, carry relic |
| Trade Wagon | II | Market | 80T 40G | 40 | 70 | 0 | 0/0 | | | 1000 | gold from allied market, by distance |
| Ram | III | Engine Works | 180T 70G | 36 | 200 | 3 | -3/150 | 0 | 5000 | 560 | +120 building, carries 4 infantry |
| Boulder Engine | III | Engine Works | 170T 130G | 46 | 60 | 38 | 0/6 | 7 (min 3) | 6000 | 600 | area 1 tile, hurts allies |
| Bolt Thrower | III | Engine Works | 75T 80G | 30 | 45 | 12 | 0/6 | 7 (min 2) | 3600 | 700 | bolt pierces a line |
| Great Sling | IV | Keep | 220T 190G | 50 | 150 | 30 | 2/150 | 16 (min 4) | 10000 | 700 | +170 building, must deploy (6 s) |
| Bombard | IV | Engine Works | 210T 220G | 56 | 80 | 45 | 2/5 | 12 (min 5) | 6500 | 700 | +180 building |
| Fishing Skiff | I | Harbor | 70T | 40 | 60 | 0 | 0/4 | | | 1200 | fishes, builds traps |
| Ferry | II | Harbor | 120T | 45 | 100 | 0 | 0/4 | | | 1400 | carries 10 |
| Trade Barge | II | Harbor | 90T 50G | 36 | 80 | 0 | 0/4 | | | 1300 | gold between harbors |
| War Galley | II | Harbor | 85T 30G | 45 | 120 | 6 | 0/6 | 6 | 3000 | 1400 | upgrades in III, IV |
| Fireship | III | Harbor | 75T 45G | 36 | 110 | 3 | 0/6 | 2 | 250 | 1300 | +2 ship |
| Powder Raft | III | Harbor | 70T 50G | 34 | 60 | 110 | 0/3 | 0 | once | 1500 | self-destructs, area |
| Gun Carrack | IV | Harbor | 200T 150G | 46 | 130 | 40 | 0/6 | 12 (min 3) | 10000 | 1100 | +150 building |

### 5.5 Combat
- `damage = max(1, attack − matching armor + sum of bonuses against target tags)`.
- Elevation: higher ground ×125/100, lower ground ×75/100.
- Ranged units fire projectiles that take travel time and can miss moving targets. After **Trajectory** research, shooters lead their targets.
- Accuracy below 100% rolls the sim RNG; a miss lands nearby and can hit another unit.
- Stances: Aggressive, Defensive (return to post), Hold Ground, No Attack.
- Auto-target priority: what is attacking me, then military, then civilians, then buildings.
- Formations: Line, Box, Staggered, Flank. A group in formation moves at its slowest speed.
- Garrison: units heal inside; archers and settlers add arrows; units are ejected before the building dies. Town Bell sends nearby settlers in, ringing again returns them to work.

### 5.6 Technologies (define all in `techs.toml`; each has cost, time, era, building, effects)
- Economy: Shoulder Packs, Pull Carts (settler speed and carry); Honed Axes, Felling Wedges, Water Sawmill (+timber); Iron Picks, Deep Shafts (+gold); Wedge Splitting, Lift Cranes (+stone); Ox Yoke, Iron Ploughshare, Three-Field Cycle (+Field food); Thick Cloaks (settler HP and armor).
- Forge (tiers I–III each): melee attack; infantry armor; cavalry armor; arrow damage and range; archer armor.
- Academy: Trajectory, Siegecraft, Masonry (building HP), Black Powder (enables Gunner and Bombard), Arrow Slits, Field Surgery, Cartography (shared ally vision), Tower Bombards.
- Abbey: faster conversion, faith recharge, convert siege, convert buildings, resist conversion.
- Effects are data, for example `{ stat="attack", op="add", value=1, tags=["infantry"] }`.

### 5.7 Factions (8 at launch; adding one must need only data plus its unique unit)
Each has two bonuses, one team bonus, one unique unit (from Keep, upgradable in IV) and two unique technologies (one in III, one in IV).

| Faction | Bonuses | Team bonus | Unique unit | Unique techs (III, IV) |
|---|---|---|---|---|
| Aldermere | +1 bow range in III and again in IV; Fields −25% cost | Archery Yards 15% faster | Mere Longbow (very long range) | Yew Staves, Volley Drill |
| Korvash | Stables units −10% cost; hunt +15% | Outrider sight +3 | Steppe Lasso (rider that slows targets) | Remount, Endless Herds |
| Durnholt | buildings +20% HP; stone +15% | towers sight +2 | Shieldbreaker (anti-building axeman) | Deep Foundations, Iron Gates |
| Saltreach | ships −15% cost; trade gold +20% | Harbor sight +4 | Reef Corsair (amphibious raider) | Tar Hulls, Free Ports |
| Vaelmark | Levy line −20% cost; infantry +10% speed from II | Barracks 15% faster | Oathsworn (tough swordsman) | War Songs, Last Stand |
| Sunmarch | Chaplain HP +50%; first Abbey tech free | relic gold +25% | Sun Lancer (charge attack) | Pilgrim Roads, Radiant Order |
| Thornwood | timber +15%; Sawpit techs cost no food | Outposts cost no stone | Briar Stalker (stealthy javelins in forest) | Snares, Living Walls |
| Ashfeld | siege −15% cost; Forge techs −25% food | Engine Works built 20% faster | Ember Cannoneer (hand cannon splash) | Fine Powder, Long Barrels |

Choose sensible numbers for unique units and techs, record them in the data files, and check balance with `ai_match`.

### 5.8 Support systems
- **Chaplains:** heal 2 HP/s within 4 tiles. Conversion takes a random 4–10 s at range 8, then 60 s faith recharge. Monarchs, buildings and siege need research or are immune.
- **Relics:** 5 per map. A Chaplain carries one to an Abbey: +0.5 gold/s each.
- **Market:** price starts at 100 gold per 100 resource; buying costs price×1.3, selling returns price×0.7; each trade moves the price by 3 (limits 20–9999). Tribute tax 30%, reduced by Market research.
- **Diplomacy:** ally, neutral, enemy; lock-teams option; allied victory; team chat and map pings.
- **Vision:** unexplored / explored / visible per player. Explored tiles show buildings as last seen.
- **Score and statistics:** military, economy, technology, society; post-game tables and timeline graph.

### 5.9 Victory and modes
- Conditions: Conquest; Great Monument (survives 10 minutes); Relics (hold all for 10 minutes); Timed (top score); Score target; Crown (lose your Monarch, you lose); Hilltop (hold the center).
- Modes: Skirmish; Abundance (huge resources, Era IV possible); Head Start (Era II with an economy); Nomad (no Hall, scattered settlers); Crown.
- Lobby options: speed, population, map, size, starting era, ending era, reveal map, lock teams, treaty minutes, cheats.

### 5.10 Maps (seeded, integer-only generator)
Open Plains, Deepwood, Islands, Twin Rivers, Great Lake, Walled Holds, Highlands, Coastline. Sizes 120, 144, 168, 200, 220, 240 tiles. Terrain: grass, dirt, sand, snow, shallows, deep water, road, cliffs, elevation 0–7.
Every player gets the same starting set: 6 goats, 2 tuskers, 6 bushes, 2 gold patches, 2 stone patches, 3 woodlines. Players sit evenly around a circle, teammates adjacent. A test verifies every start has these and land maps are connected.

---

## 6. MOVEMENT AND PATHFINDING
- A* on the tile grid, 8 directions, costs 10/14, octile heuristic, no corner cutting.
- Separate passability layers: land, water, amphibious. Gates depend on the owner.
- Path requests go into a deterministic queue with a fixed node budget per tick.
- Groups sharing a destination (8+ units) use a flow field.
- Local avoidance: integer separation using a spatial hash grid (`Vec<Vec<EntityId>>`). Units must never stack permanently or freeze each other; add a stuck detector that repaths.
- Unreachable target: go to the closest reachable tile.

---

## 7. ARTIFICIAL INTELLIGENCE
- `hf_ai::Game { world, ais }` owns the World and AI states. `Game::step` runs AI thinking (every 10 ticks, staggered by player) and then `World::step`. AI runs identically on every computer, so it sends no network traffic.
- AI uses only Commands and only information its player can see (except on the hardest level, if stated in the UI).
- Parts: economy balancer, build orders (in data), scouting, attack and defense, counter-unit choice, naval, walls, monument and relic reactions, resign.
- Difficulty: Novice, Easy, Standard, Hard, Brutal. Differ by reaction delay and skill; only Brutal may get a resource bonus.

---

## 8. MULTIPLAYER (deterministic lockstep)
- Up to 8 players plus spectators. TCP port 47800, `TCP_NODELAY` on. Frame = `u32` little-endian length + postcard payload; reject frames over 8 MB.
- The server is a **relay only**. The same server code runs inside the hosting client and in `hf_server`.
- A turn = 4 ticks (200 ms). Input delay D = 2 turns by default, chosen once at match start from ping (2–6).
- After executing turn T, each client sends its commands for turn T+D (empty list allowed). Turns below D are empty. The server broadcasts `TurnBundle(N)` only when every active player has submitted N. A client cannot execute a turn without its bundle.
- The server sets the player id from the connection. Never trust an id sent by the client.
- Messages:
  - Client: `Hello{protocol, data_hash, name, token?}`, `SetSlot`, `SetSettings` (host), `Ready`, `StartRequest`, `TurnCommands{turn,cmds}`, `Checksum{turn,hash}`, `Chat{scope,text}`, `Ping`, `PauseRequest`, `Leave`.
  - Server: `Welcome{slot,token}`, `Reject{reason}`, `Lobby{state}`, `Start{settings,seed}`, `TurnBundle{turn,cmds}`, `Chat`, `Waiting{slot}`, `Dropped{slot,turn}`, `Desync{turn}`, `Catchup{settings,seed,bundles}`, `Pong`.
- Checksums every 20 turns. On mismatch: pause, show the turn number, write the World dump to `logs/`.
- Disconnect: show "Waiting"; after 60 s players may drop them or hand them to the AI. The change is placed inside a turn bundle so everyone applies it on the same tick.
- Reconnect and spectating: send `Catchup`; the client fast-forwards the simulation without rendering. Spectators can be delayed.
- LAN discovery: UDP broadcast on port 47801. Internet: port forwarding, a VPN, or `hf_server` on a VPS.
- Optional last step: accounts, matchmaking queue and Elo rating stored by `hf_server`.
- Known limit: lockstep gives every client the full state, so map hacks cannot be fully prevented.

---

## 9. CLIENT
- Isometric tiles 64×32: `screen_x=(x−y)*32`, `screen_y=(x+y)*16`. Floats are allowed only in `hf_client`.
- Depth sort by screen y. Draw only what is visible. Use one texture atlas. Interpolate positions between ticks.
- HUD: top bar (resources, gatherers per resource, population, era, idle settlers); bottom left command grid (3×5) with hotkeys; bottom center selection info and queues; bottom right minimap with filters and pings.
- Selection: click, box, shift add/remove, double-click for all of a type on screen, up to 100 units, control groups 0–9, subgroup cycling.
- Controls: right-click context action; shift queues orders and waypoints; attack-move, patrol, guard, follow, stop; rally points (including onto resources); idle settler `.`, idle military `,`; go to Hall `H`; jump to last alert `Space`; chat `Enter`; pause `F3`. All rebindable in a TOML file.
- Quality of life: global production queue, multi-building training spread evenly, auto-reseed, auto-scout, tooltips with costs and counters, attack alerts, range outlines.
- Screens: main menu, skirmish setup, host/join/LAN list, lobby, options (video, audio, hotkeys, gameplay), pause, post-game, save/load, replay browser with speed control and player view switching, editor, campaigns, tech tree viewer.
- Accessibility: UI scale, color-blind player colors, remappable keys. All text comes from `assets/lang/en.toml`.

---

## 10. CONTENT AND ASSETS
- `gen_assets` creates placeholder sprites (distinct shapes and letters, player color, 8 directions, idle/move/attack/gather/die frames) and synthesized WAV sounds. The game must be fully playable with them. Replacing a PNG or sound file must need no code change.
- Scenario editor: paint terrain and elevation, place objects, set players, diplomacy and victory, edit triggers, test-play.
- Triggers: conditions (timer, object destroyed, units in area, resources, research) and effects (message, spawn, give resources, change diplomacy, move camera, win, lose).
- Deliver one tutorial and one original 5-mission campaign with its own story.
- Mods: files in `mods/<name>/data` override `assets/data`. All multiplayer players must have the same data hash.

---

## 11. TESTS AND PERFORMANCE
- Unit tests for every system, run headless (no window).
- **Determinism test:** run the same seed and command script twice; checksums must match at every 100 ticks. Keep it passing forever.
- **Network test:** server plus 2 clients in one process over localhost, 2,000 ticks, matching checksums.
- **Replay test:** recorded match replays to the same final checksum.
- Targets in release build: 8 players and 1,600 units, average tick under 10 ms; 60 FPS at 1080p. `sim_bench` measures this. Profile before optimizing.

---

## 12. TASKS (do in order, one per session)

### M0 Setup
- 0.1 Workspace, all crates as empty libs/bins, `.gitignore`, `check.sh`, `check.ps1`, `AGENTS.md` (copy section 1 and 4.1), `PROGRESS.md`, git init. **Done when** check passes.
### M1 Core
- 1.1 `Pos`, ids, PCG32, integer distance (`i64::isqrt`). **Done when** tests pass, including a fixed RNG sequence.
- 1.2 Determinism lints and `clippy.toml` files. **Done when** adding an `f32` sum to `hf_sim` makes the check fail (then remove it).
- 1.3 Entity store with generations. **Done when** a stale id returns `None`.
- 1.4 `World`, `Command`, `step`, `checksum`, determinism test.
### M2 Window and map
- 2.1 Window, main loop with fixed 20 Hz accumulator, FPS counter.
- 2.2 Isometric terrain, camera pan (keys, edges, drag) and zoom. **Done when** clicking highlights the correct tile.
- 2.3 Minimap.
### M3 Data
- 3.1 TOML definitions for units and buildings, loader, validator with clear errors.
- 3.2 `gen_assets` placeholders and atlas loading.
### M4 Units through the command pipeline
- 4.1 `LocalSession`: commands go into turn bundles, then `Game::step`.
- 4.2 Spawn units, draw them, click and box selection.
- 4.3 Right-click `Move` in straight lines, interpolation, control groups.
### M5 Pathfinding
- 5.1 A* with obstacle tests. 5.2 Path queue and budget. 5.3 Separation and stuck detection. 5.4 Flow fields. **Done when** 100 units cross a choke point without freezing.
### M6 Economy
- 6.1 Resource nodes and HUD totals. 6.2 Gather and drop-off cycle. 6.3 Fields and reseeding. 6.4 Hunting, herding.
### M7 Building
- 7.1 Placement ghost and validity. 7.2 Construction and repair. 7.3 Training queues, rally points. 7.4 Population limit.
### M8 Eras and technology
- 8.1 Research system and effects. 8.2 Era advancement. 8.3 Command panel with all tooltips.
### M9 Combat
- 9.1 Melee, damage formula, death. 9.2 Projectiles and accuracy. 9.3 Stances, auto-target, attack-move. 9.4 Elevation and bonuses. 9.5 Sounds and alerts.
### M10 Vision
- 10.1 Fog of war. 10.2 Minimap fog and pings.
### M11 Multiplayer (do this now, not later)
- 11.1 Framing and protocol with tests; write `docs/PROTOCOL.md`. 11.2 Relay server and `hf_server`. 11.3 Client session and input delay. 11.4 Lobby screens and chat. 11.5 Checksums, desync dump, disconnects. 11.6 LAN discovery. **Done when** two computers finish a match with no desync.
### M12 Fortifications and siege
- 12.1 Walls and gates. 12.2 Towers and Keep. 12.3 Garrison and Town Bell. 12.4 All siege units.
### M13 Naval
- 13.1 Water pathing and Harbor. 13.2 Fishing. 13.3 Transport. 13.4 Warships.
### M14 Support systems
- 14.1 Chaplains. 14.2 Relics. 14.3 Market and tribute. 14.4 Trade. 14.5 Diplomacy.
### M15 Factions
- 15.1 Bonus system from data. 15.2–15.9 One faction per task, each with tests.
### M16 Maps
- 16.1 Generator core and fairness test. 16.2–16.9 One map type per task.
### M17 AI
- 17.1 Gather and build houses. 17.2 Build orders and eras. 17.3 Army and attacks. 17.4 Defense and counters. 17.5 Naval. 17.6 Difficulty levels. **Done when** Standard reaches Era III and attacks, and Hard beats Easy in most of 20 `ai_match` runs.
### M18 Victory and modes
- 18.1 Every victory condition. 18.2 Every game mode and lobby option. 18.3 Score and post-game screen.
### M19 Controls
- 19.1 Formations. 19.2 Patrol, guard, follow, waypoints. 19.3 Hotkey editor. 19.4 Quality-of-life list.
### M20 Persistence
- 20.1 Save and load (including multiplayer: host sends the save). 20.2 Replays and viewer. 20.3 Reconnect. 20.4 Spectators.
### M21 Editor and campaign
- 21.1 Editor painting and placing. 21.2 Triggers. 21.3 Test-play. 21.4 Tutorial. 21.5–21.9 One mission per task.
### M22 Finish
- 22.1 Options and accessibility. 22.2 Audio and music hooks. 22.3 Performance pass with `sim_bench`. 22.4 Packaging for Windows and Linux. 22.5 README. 22.6 Optional matchmaking and ratings.

If a task is too large to finish and verify in one session, split it into `X.Y.a`, `X.Y.b` in `PROGRESS.md` first, then do only the first part.
