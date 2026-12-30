//! Replay files: recorded turn bundles and checksums that rebuild a match
//! deterministically through [`build_world`], plus the `.hfr` file framing.

use std::collections::BTreeMap;
use std::path::Path;

use hf_core::consts::TURN_TICKS;
use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Command, MatchSettings, SimEvent, World};
use serde::{Deserialize, Serialize};

/// First four bytes of every replay file.
pub const REPLAY_MAGIC: [u8; 4] = *b"HFRP";
/// Current replay-file format version.
pub const REPLAY_VERSION: u16 = 1;
/// Header length: 4 magic bytes plus a little-endian `u16` version.
const HEADER_LEN: usize = 6;
/// Player slots in a network match (0..8).
const SLOTS: u8 = 8;

/// One recorded match: setup data, every turn's commands and periodic checksums.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replay {
    pub version: u16,
    pub settings: MatchSettings,
    pub seed: u64,
    pub data_hash: u64,
    pub teams: Vec<u8>,
    pub turns: Vec<(u32, Vec<(u8, Command)>)>,
    pub checksums: Vec<(u32, u64)>,
}

impl Replay {
    /// Creates an empty replay for the given match setup.
    pub fn new(settings: MatchSettings, seed: u64, data_hash: u64, teams: Vec<u8>) -> Self {
        Self {
            version: REPLAY_VERSION,
            settings,
            seed,
            data_hash,
            teams,
            turns: Vec::new(),
            checksums: Vec::new(),
        }
    }

    /// Records the commands submitted for `turn`.
    pub fn record_turn(&mut self, turn: u32, cmds: Vec<(u8, Command)>) {
        self.turns.push((turn, cmds));
    }

    /// Records the world checksum observed after `turn` was applied.
    pub fn record_checksum(&mut self, turn: u32, hash: u64) {
        self.checksums.push((turn, hash));
    }

    /// Rebuilds the world and replays every turn, comparing recorded checksums.
    ///
    /// Missing turns between recorded turns (and after the last recorded turn,
    /// up to the last recorded checksum) are applied as four empty ticks.
    /// Out-of-order duplicate turns that were already applied are skipped.
    pub fn verify(&self) -> Result<u64, String> {
        let mut world = build_world(&self.settings, self.seed, &self.teams);
        let checksums: BTreeMap<u32, u64> = self.checksums.iter().copied().collect();
        let mut events: Vec<SimEvent> = Vec::new();
        let mut expected: u32 = 0;

        for (turn, cmds) in &self.turns {
            if *turn < expected {
                continue;
            }
            while expected < *turn {
                apply_turn(&mut world, &mut events, &[]);
                check_checksum(&world, &checksums, expected)?;
                expected += 1;
            }
            let world_cmds: Vec<(PlayerId, Command)> = cmds
                .iter()
                .map(|(slot, cmd)| (PlayerId(*slot), cmd.clone()))
                .collect();
            apply_turn(&mut world, &mut events, &world_cmds);
            check_checksum(&world, &checksums, *turn)?;
            expected = turn.saturating_add(1);
        }

        if let Some(&last_checksum_turn) = checksums.keys().next_back() {
            while expected <= last_checksum_turn {
                apply_turn(&mut world, &mut events, &[]);
                check_checksum(&world, &checksums, expected)?;
                expected += 1;
            }
        }
        Ok(world.checksum())
    }

    /// Number of turns the replay executes: the last recorded turn plus one
    /// (zero when no turn was recorded).
    pub fn final_turn(&self) -> u32 {
        self.turns
            .last()
            .map_or(0, |(turn, _)| turn.saturating_add(1))
    }
}

/// Rebuilds the canonical starting world for a replay: the standard network
/// spawn (a hall and two settlers per slot) followed by settings and mode.
pub fn build_world(settings: &MatchSettings, seed: u64, teams: &[u8]) -> World {
    let mut world = World::new(seed);
    let hall = world.data.building_key("hall");
    let settler = world.data.unit_key("settler");
    for slot in 0..SLOTS {
        let base = Tile {
            x: 8 + u16::from(slot % 4) * 12,
            y: 10 + u16::from(slot / 4) * 28,
        };
        if let Some(def) = hall {
            let _ = world.spawn_building(def, PlayerId(slot), base);
        }
        if let Some(def) = settler {
            for step in 0..2u16 {
                let pos = Pos::new(
                    i32::from(base.x + 1 + step) * 1000 + 500,
                    i32::from(base.y + 3) * 1000 + 500,
                );
                let _ = world.spawn_unit(def, PlayerId(slot), pos);
            }
        }
    }
    hf_sim::systems::setup::apply_settings(&mut world, settings, teams);
    hf_sim::systems::setup::apply_mode(&mut world, settings.mode);
    world
}

/// Applies one turn: `cmds` on the first tick and empty commands on the rest.
fn apply_turn(world: &mut World, events: &mut Vec<SimEvent>, cmds: &[(PlayerId, Command)]) {
    world.step(cmds, events);
    for _ in 1..TURN_TICKS {
        world.step(&[], events);
    }
}

/// Compares `world` against the checksum recorded for `turn`, if any.
fn check_checksum(world: &World, checksums: &BTreeMap<u32, u64>, turn: u32) -> Result<(), String> {
    let Some(&want) = checksums.get(&turn) else {
        return Ok(());
    };
    let got = world.checksum();
    if got == want {
        Ok(())
    } else {
        Err(format!("{turn} {got} != {want}"))
    }
}

/// Writes `r` to `path` as magic + version LE + postcard payload.
pub fn write_replay(path: &Path, r: &Replay) -> std::io::Result<()> {
    let payload = postcard::to_stdvec(r)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&REPLAY_MAGIC);
    bytes.extend_from_slice(&REPLAY_VERSION.to_le_bytes());
    bytes.extend_from_slice(&payload);
    std::fs::write(path, bytes)
}

/// Reads and validates a replay file from `path`.
pub fn read_replay(path: &Path) -> Result<Replay, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("cannot read replay: {err}"))?;
    if bytes.len() < HEADER_LEN || bytes[..4] != REPLAY_MAGIC {
        return Err("bad replay magic".to_owned());
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != REPLAY_VERSION {
        return Err(format!("unsupported replay version {version}"));
    }
    let replay = postcard::from_bytes::<Replay>(&bytes[HEADER_LEN..])
        .map_err(|err| format!("corrupt replay file: {err}"))?;
    if replay.version != REPLAY_VERSION {
        return Err(format!("unsupported replay version {}", replay.version));
    }
    Ok(replay)
}
