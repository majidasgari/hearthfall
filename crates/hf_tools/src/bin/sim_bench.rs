//! Headless simulation performance benchmark (task 22.3).
//!
//! Builds a generated map for the requested player count, spawns a mixed army
//! per player and keeps every unit under scripted AttackMove orders across the
//! map, re-issued every 200 ticks. Prints per-tick wall-clock timing and the
//! final world checksum.

use std::env;
use std::process;
use std::time::Instant;

use hf_core::{EntityId, Pcg32, PlayerId, Pos, Tile};
use hf_mapgen::{generate, placement::land_passable};
use hf_sim::{Command, Map, World};

const DEF_PLAYERS: u8 = 8;
const DEF_UNITS: u32 = 1600;
const DEF_TICKS: u32 = 2000;
const DEF_SEED: u64 = 1;
const REISSUE_TICKS: u32 = 200;
const MAP_NAME: &str = "open_plains";
const MAP_SIZE: u16 = 120;
const BENCH_STREAM: u64 = 0x5349_4d42_454e_4348;

/// Per-player unit mix; levy/bowman/settler plus a few siege engines.
const MIX: [&str; 20] = [
    "levy",
    "bowman",
    "levy",
    "settler",
    "levy",
    "bowman",
    "levy",
    "ram",
    "bowman",
    "levy",
    "settler",
    "bowman",
    "levy",
    "boulder_engine",
    "bowman",
    "levy",
    "settler",
    "bowman",
    "levy",
    "levy",
];

struct Config {
    players: u8,
    units: u32,
    ticks: u32,
    seed: u64,
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_num<T: std::str::FromStr>(value: &str, flag: &str) -> Result<T, String> {
    value
        .parse::<T>()
        .map_err(|_| format!("invalid number '{value}' for {flag}"))
}

fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut players = DEF_PLAYERS;
    let mut units = DEF_UNITS;
    let mut ticks = DEF_TICKS;
    let mut seed = DEF_SEED;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--players" => players = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--units" => units = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--ticks" => ticks = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--seed" => seed = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }
    if players == 0 || players > 8 {
        return Err("--players must be between 1 and 8".to_string());
    }
    if units == 0 {
        return Err("--units must be at least 1".to_string());
    }
    if ticks == 0 {
        return Err("--ticks must be at least 1".to_string());
    }
    Ok(Config {
        players,
        units,
        ticks,
        seed,
    })
}

/// Offset `k` on the square ring spiral around `(0, 0)`, radius 1 outward.
fn ring_offset(mut k: u32) -> (i32, i32) {
    let mut r = 1i32;
    loop {
        let ring = 8 * r as u32;
        if k < ring {
            let p = k as i32;
            let s = 2 * r;
            if p < s {
                return (p - r, -r);
            }
            let p = p - s;
            if p < s {
                return (r, p - r);
            }
            let p = p - s;
            if p < s {
                return (r - p, r);
            }
            let p = p - s;
            return (-r, r - p);
        }
        k -= ring;
        r += 1;
    }
}

fn tile_next_to(map: &Map, center: Tile, dx: i32, dy: i32) -> Option<Tile> {
    let x = i32::from(center.x) + dx;
    let y = i32::from(center.y) + dy;
    if x < 0 || y < 0 || x >= i32::from(map.width()) || y >= i32::from(map.height()) {
        None
    } else {
        Some(Tile {
            x: x as u16,
            y: y as u16,
        })
    }
}

/// Takes the next land-passable tile around `center`, advancing `cursor`.
fn next_land_tile(map: &Map, center: Tile, cursor: &mut u32, rng: &mut Pcg32) -> Option<Tile> {
    for _ in 0..4096 {
        let (dx, dy) = ring_offset(*cursor);
        *cursor += 1;
        if let Some(tile) = tile_next_to(map, center, dx, dy)
            && map.terrain(tile).is_some_and(land_passable)
        {
            return Some(tile);
        }
    }
    // Fallback: any deterministic land tile on the map.
    let w = u32::from(map.width());
    let h = u32::from(map.height());
    for _ in 0..100_000 {
        let tile = Tile {
            x: rng.below(w) as u16,
            y: rng.below(h) as u16,
        };
        if map.terrain(tile).is_some_and(land_passable) {
            return Some(tile);
        }
    }
    None
}

fn build_world(cfg: &Config) -> Result<(World, Vec<Pos>), String> {
    let generated = generate(MAP_NAME, MAP_SIZE, cfg.players, cfg.seed, &[])
        .ok_or_else(|| "map generation failed".to_string())?;
    let mut world = World::new(cfg.seed);
    world.map = generated.map.clone();
    for area in &generated.starts {
        for &(key, tile) in &area.nodes {
            if let Some(def) = world.data.node_key(key) {
                world.spawn_resource(def, tile);
            }
        }
    }
    for &(key, tile) in &generated.extra_nodes {
        if let Some(def) = world.data.node_key(key) {
            world.spawn_resource(def, tile);
        }
    }
    for &tile in &generated.relics {
        world.spawn_relic(tile);
    }
    let hall = world
        .data
        .building_key("hall")
        .ok_or_else(|| "missing hall definition".to_string())?;
    for (slot, area) in generated.starts.iter().enumerate() {
        let cx = i32::from(area.center.x);
        let cy = i32::from(area.center.y);
        let max_x = i32::from(world.map.width().saturating_sub(1));
        let max_y = i32::from(world.map.height().saturating_sub(1));
        let top_left = Tile {
            x: (cx - 2).clamp(0, max_x) as u16,
            y: (cy - 2).clamp(0, max_y) as u16,
        };
        world
            .spawn_building(hall, PlayerId(slot as u8), top_left)
            .ok_or_else(|| "failed to spawn hall".to_string())?;
    }
    let mut rng = Pcg32::new(cfg.seed, BENCH_STREAM);
    let base = cfg.units / u32::from(cfg.players);
    let extra = cfg.units % u32::from(cfg.players);
    // Ring 4 starts just outside the 4x4 hall footprint around a start.
    const FIRST_RING: u32 = 8 + 16 + 24;
    for (slot, area) in generated.starts.iter().enumerate() {
        let count = base + u32::from((slot as u32) < extra);
        let mut cursor = FIRST_RING;
        for i in 0..count {
            let key = MIX[(i as usize) % MIX.len()];
            let def = world
                .data
                .unit_key(key)
                .ok_or_else(|| format!("missing unit definition '{key}'"))?;
            let Some(tile) = next_land_tile(&world.map, area.center, &mut cursor, &mut rng) else {
                return Err("no land tile available for spawning".to_string());
            };
            let owner = PlayerId(slot as u8);
            world
                .spawn_unit(def, owner, Pos::tile_center(tile))
                .ok_or_else(|| format!("failed to spawn '{key}'"))?;
        }
    }
    // Deterministic opposing target per player: half-way round the ring of
    // starts, with a small seeded jitter so paths are not all identical.
    let player_count = generated.starts.len();
    let half = (player_count / 2).max(1);
    let mut targets = Vec::with_capacity(player_count);
    for slot in 0..player_count {
        let opposing = &generated.starts[(slot + half) % player_count].center;
        let width = i32::from(world.map.width());
        let height = i32::from(world.map.height());
        let jx = rng.range(-2, 2);
        let jy = rng.range(-2, 2);
        let x = (i32::from(opposing.x) + jx).clamp(1, width - 2) as u16;
        let y = (i32::from(opposing.y) + jy).clamp(1, height - 2) as u16;
        targets.push(Pos::tile_center(Tile { x, y }));
    }
    Ok((world, targets))
}

fn player_units(world: &World, owner: PlayerId) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|e| e.owner == owner && e.unit.is_some())
        .map(|e| e.id)
        .collect()
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cfg = parse_args(&args)?;
    let (mut world, targets) = build_world(&cfg)?;
    let player_count = usize::from(cfg.players);
    let mut durations: Vec<u64> = Vec::with_capacity(cfg.ticks as usize);
    let mut events = Vec::new();
    for tick in 0..cfg.ticks {
        let started = Instant::now();
        events.clear();
        if tick.is_multiple_of(REISSUE_TICKS) {
            let mut cmds = Vec::with_capacity(player_count);
            for (slot, &to) in targets.iter().enumerate() {
                let owner = PlayerId(slot as u8);
                let units = player_units(&world, owner);
                if units.is_empty() {
                    continue;
                }
                cmds.push((
                    owner,
                    Command::AttackMove {
                        units,
                        to,
                        queue: false,
                    },
                ));
            }
            world.step(&cmds, &mut events);
        } else {
            world.step(&[], &mut events);
        }
        durations.push(started.elapsed().as_nanos() as u64);
    }
    let checksum = world.checksum();
    let total: u128 = durations.iter().map(|&d| u128::from(d)).sum();
    let avg_ms = total as f64 / durations.len() as f64 / 1_000_000.0;
    durations.sort_unstable();
    let p95_index = ((durations.len() as u128 * 95).div_ceil(100))
        .saturating_sub(1)
        .min(durations.len().saturating_sub(1) as u128) as usize;
    let p95_ms = durations[p95_index] as f64 / 1_000_000.0;
    println!(
        "sim_bench: players {} units {} ticks {} avg_ms {:.1} p95_ms {:.1} checksum {:016x}",
        cfg.players, cfg.units, cfg.ticks, avg_ms, p95_ms, checksum
    );
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("sim_bench: {err}");
        process::exit(2);
    }
}
