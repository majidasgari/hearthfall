//! Headless AI-vs-AI match runner (task 17.6).
//!
//! Runs deterministic matches on generated maps (or a flat fallback world for
//! unsupported map sizes), prints one line per match and a final summary, and
//! optionally writes a report with per-AI era and first attack tick.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use hf_ai::Game;
use hf_ai::difficulty::AiDifficulty;
use hf_ai::state::AiPhase;
use hf_core::{PlayerId, Tile};
use hf_mapgen::{GeneratedMap, MAP_NAMES, generate, spawn_world};
use hf_sim::{Map, Order, Pos, SimEvent, Terrain, World};

const DEF_MATCHES: u32 = 1;
const DEF_SEED: u64 = 1;
const DEF_MAP: &str = "open_plains";
const DEF_SIZE: u16 = 120;
const DEF_MAX_TICKS: u32 = 44000;
const MIN_SIZE: u16 = 16;
const MIN_MATCH_TICKS: u32 = 10;

struct Config {
    a: AiDifficulty,
    b: AiDifficulty,
    matches: u32,
    seed: u64,
    map: String,
    size: u16,
    max_ticks: u32,
    report: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Winner {
    A,
    B,
    Draw,
}

impl Winner {
    fn label(self) -> &'static str {
        match self {
            Winner::A => "a",
            Winner::B => "b",
            Winner::Draw => "draw",
        }
    }
}

fn parse_difficulty(value: &str) -> Result<AiDifficulty, String> {
    AiDifficulty::from_key(value).ok_or_else(|| {
        format!("unknown difficulty '{value}' (expected novice, easy, standard, hard, brutal)")
    })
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
    let mut a: Option<AiDifficulty> = None;
    let mut b: Option<AiDifficulty> = None;
    let mut matches = DEF_MATCHES;
    let mut seed = DEF_SEED;
    let mut map = DEF_MAP.to_string();
    let mut size = DEF_SIZE;
    let mut max_ticks = DEF_MAX_TICKS;
    let mut report: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--a" => a = Some(parse_difficulty(&next_value(args, &mut i, flag)?)?),
            "--b" => b = Some(parse_difficulty(&next_value(args, &mut i, flag)?)?),
            "--matches" => matches = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--seed" => seed = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--map" => map = next_value(args, &mut i, flag)?,
            "--size" => size = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--max-ticks" => max_ticks = parse_num(&next_value(args, &mut i, flag)?, flag)?,
            "--report" => report = Some(PathBuf::from(next_value(args, &mut i, flag)?)),
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }
    let a = a.ok_or_else(|| "missing --a <difficulty>".to_string())?;
    let b = b.ok_or_else(|| "missing --b <difficulty>".to_string())?;
    if matches == 0 {
        return Err("--matches must be at least 1".to_string());
    }
    if size < MIN_SIZE {
        return Err(format!("--size must be at least {MIN_SIZE}"));
    }
    if !MAP_NAMES.contains(&map.as_str()) {
        return Err(format!(
            "unknown map '{map}' (expected one of: {})",
            MAP_NAMES.join(", ")
        ));
    }
    Ok(Config {
        a,
        b,
        matches,
        seed,
        map,
        size,
        max_ticks,
        report,
    })
}

/// Builds the flat 96-style fallback world when the map generator rejects the
/// requested size: two opposite corners with a Hall, 3 settlers, 1 outrider and
/// a few resource nodes each.
fn flat_world(seed: u64, size: u16) -> World {
    let mut world = World::new(seed);
    world.map = Map::new(size, size, Terrain::Grass);
    let s = i32::from(size);
    let centers = [(6i32, 6i32), (s - 7, s - 7)];
    let unit_offsets = [(3i32, 0i32), (0, 3), (3, 3), (4, 2)];
    let node_offsets = [
        ("berry_bush", 5i32, 0i32),
        ("tree", 0, 5),
        ("gold", 5, 5),
        ("stone", -5, 5),
    ];
    for (side, &(cx, cy)) in centers.iter().enumerate() {
        let owner = PlayerId(side as u8);
        let sign = if side == 0 { 1 } else { -1 };
        if let Some(hall) = world.data.building_key("hall") {
            let top_left = Tile {
                x: (cx - 2).clamp(0, s - 1) as u16,
                y: (cy - 2).clamp(0, s - 1) as u16,
            };
            world.spawn_building(hall, owner, top_left);
        }
        let unit_keys = ["settler", "settler", "settler", "outrider"];
        for (index, key) in unit_keys.iter().enumerate() {
            let Some(def) = world.data.unit_key(key) else {
                continue;
            };
            let (dx, dy) = unit_offsets[index];
            let t = Tile {
                x: (cx + sign * dx).clamp(0, s - 1) as u16,
                y: (cy + sign * dy).clamp(0, s - 1) as u16,
            };
            world.spawn_unit(def, owner, Pos::tile_center(t));
        }
        for &(key, dx, dy) in &node_offsets {
            let Some(def) = world.data.node_key(key) else {
                continue;
            };
            let t = Tile {
                x: (cx + sign * dx).clamp(0, s - 1) as u16,
                y: (cy + sign * dy).clamp(0, s - 1) as u16,
            };
            world.spawn_resource(def, t);
        }
    }
    world
}

fn build_world(cfg: &Config, seed: u64) -> World {
    let generated: Option<GeneratedMap> = generate(&cfg.map, cfg.size, 2, seed, &[]);
    match generated {
        Some(map) => spawn_world(&map, seed, &[PlayerId(0), PlayerId(1)]),
        None => flat_world(seed, cfg.size),
    }
}

/// True while the side still has a Hall building or a living Settler.
fn side_alive(world: &World, side: PlayerId) -> bool {
    let hall = world.data.building_key("hall");
    let settler = world.data.unit_key("settler");
    world.entities.iter().any(|e| {
        e.owner == side
            && ((e.building.is_some() && Some(e.def) == hall)
                || (e.unit.is_some() && Some(e.def) == settler))
    })
}

/// Score proxy at the tick limit: living units plus living buildings.
fn side_score(world: &World, side: PlayerId) -> u32 {
    world
        .entities
        .iter()
        .filter(|e| e.owner == side && (e.unit.is_some() || e.building.is_some()))
        .count() as u32
}

fn side_attacking(world: &World, side: PlayerId, phase_attacking: bool) -> bool {
    if phase_attacking {
        return true;
    }
    world.entities.iter().any(|e| {
        e.owner == side
            && e.unit
                .as_ref()
                .is_some_and(|u| matches!(u.order, Order::AttackMove { .. }))
    })
}

fn ai_resigned(game: &Game, side: PlayerId) -> bool {
    game.ais
        .iter()
        .any(|state| state.player == side && state.phase == AiPhase::Resigned)
}

fn ai_attacking(game: &Game, side: PlayerId) -> bool {
    game.ais
        .iter()
        .any(|state| state.player == side && state.phase == AiPhase::Attacking)
}

struct MatchResult {
    seed: u64,
    winner: Winner,
    ticks: u32,
    era_a: u8,
    era_b: u8,
    attack_a: u32,
    attack_b: u32,
}

fn run_match(cfg: &Config, index: u32) -> MatchResult {
    let seed = cfg.seed.wrapping_add(u64::from(index));
    let world = build_world(cfg, seed);
    let mut game =
        Game::from_world(world).with_ais(vec![(PlayerId(0), cfg.a), (PlayerId(1), cfg.b)]);
    let a_id = PlayerId(0);
    let b_id = PlayerId(1);
    let mut era_a = game.world.players[0].era;
    let mut era_b = game.world.players[1].era;
    let mut attack_a = 0u32;
    let mut attack_b = 0u32;
    let mut decided: Option<Winner> = None;
    let mut events: Vec<SimEvent> = Vec::new();

    while game.tick() < cfg.max_ticks {
        events.clear();
        game.step(&[], &mut events);
        let tick = game.tick();
        era_a = era_a.max(game.world.players[0].era);
        era_b = era_b.max(game.world.players[1].era);
        if attack_a == 0 && side_attacking(&game.world, a_id, ai_attacking(&game, a_id)) {
            attack_a = tick;
        }
        if attack_b == 0 && side_attacking(&game.world, b_id, ai_attacking(&game, b_id)) {
            attack_b = tick;
        }
        if tick > MIN_MATCH_TICKS {
            let a_ok = side_alive(&game.world, a_id);
            let b_ok = side_alive(&game.world, b_id);
            if !a_ok || !b_ok {
                decided = Some(if !a_ok && !b_ok {
                    Winner::Draw
                } else if a_ok {
                    Winner::A
                } else {
                    Winner::B
                });
                break;
            }
        }
    }

    let ticks = game.tick();
    let winner = decided.unwrap_or_else(|| {
        let a_resigned = ai_resigned(&game, a_id);
        let b_resigned = ai_resigned(&game, b_id);
        if a_resigned && !b_resigned {
            Winner::B
        } else if b_resigned && !a_resigned {
            Winner::A
        } else {
            let sa = side_score(&game.world, a_id);
            let sb = side_score(&game.world, b_id);
            if sa > sb {
                Winner::A
            } else if sb > sa {
                Winner::B
            } else {
                Winner::Draw
            }
        }
    });

    MatchResult {
        seed,
        winner,
        ticks,
        era_a,
        era_b,
        attack_a,
        attack_b,
    }
}

fn run(cfg: Config) -> Result<(), String> {
    let mut report = String::new();
    let mut wins_a = 0u32;
    let mut wins_b = 0u32;
    let mut draws = 0u32;

    for index in 0..cfg.matches {
        let result = run_match(&cfg, index);
        match result.winner {
            Winner::A => wins_a += 1,
            Winner::B => wins_b += 1,
            Winner::Draw => draws += 1,
        }
        let line = format!(
            "match {} seed {} winner {} ticks {}",
            index + 1,
            result.seed,
            result.winner.label(),
            result.ticks
        );
        println!("{line}");
        report.push_str(&line);
        report.push('\n');
        report.push_str(&format!(
            "a era_reached {} attack_tick {}\n",
            result.era_a, result.attack_a
        ));
        report.push_str(&format!(
            "b era_reached {} attack_tick {}\n",
            result.era_b, result.attack_b
        ));
    }

    let summary = format!("ai_match: a {wins_a} b {wins_b} draws {draws}");
    println!("{summary}");
    report.push_str(&summary);
    report.push('\n');

    if let Some(path) = &cfg.report {
        fs::write(path, report.as_bytes()).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cfg = match parse_args(&args) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("ai_match: {err}");
            process::exit(1);
        }
    };
    if let Err(err) = run(cfg) {
        eprintln!("ai_match: {err}");
        process::exit(1);
    }
}
