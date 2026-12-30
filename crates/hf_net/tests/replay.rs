//! Replay recording, verification, tamper detection and `.hfr` framing tests.

use std::path::{Path, PathBuf};

use hf_ai::Game;
use hf_core::consts::TURN_TICKS;
use hf_core::{EntityId, PlayerId, Pos};
use hf_net::replay::{
    REPLAY_MAGIC, REPLAY_VERSION, Replay, build_world, read_replay, write_replay,
};
use hf_sim::{Command, MatchSettings, World};

const SEED: u64 = 42;
const DATA_HASH: u64 = 0x5EED_1234_ABCD_0001;
const TURNS: u32 = 200;
const SCRIPT_EVERY: u32 = 10;
const CHECKSUM_EVERY: u32 = 20;
const TEAMS: [u8; 8] = [0, 0, 1, 1, 2, 2, 3, 3];

struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("hf_replay_{tag}_{}.hfr", std::process::id()));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn own_units(world: &World, slot: u8) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|entity| entity.owner == PlayerId(slot) && entity.unit.is_some())
        .map(|entity| entity.id)
        .collect()
}

/// Two alternating Move targets so the settlers keep walking all match long.
fn scripted_commands(turn: u32, units: &[EntityId]) -> Vec<(u8, Command)> {
    if !turn.is_multiple_of(SCRIPT_EVERY) {
        return Vec::new();
    }
    let window = turn / SCRIPT_EVERY;
    let to = if window.is_multiple_of(2) {
        Pos::new(13_500, 13_500)
    } else {
        Pos::new(9_500, 17_500)
    };
    vec![(
        0,
        Command::Move {
            units: units.to_vec(),
            to,
            queue: false,
        },
    )]
}

/// Plays a deterministic 200-turn match through `Game::step`, recording the replay.
fn record_match() -> (Replay, u64) {
    let settings = MatchSettings::default();
    let mut game = Game::from_world(build_world(&settings, SEED, &TEAMS));
    let units = own_units(&game.world, 0);
    assert_eq!(units.len(), 2, "slot 0 starts with two settlers");
    let mut replay = Replay::new(settings, SEED, DATA_HASH, TEAMS.to_vec());
    let mut events = Vec::new();
    for turn in 0..TURNS {
        let cmds = scripted_commands(turn, &units);
        let world_cmds: Vec<(PlayerId, Command)> = cmds
            .iter()
            .map(|(slot, cmd)| (PlayerId(*slot), cmd.clone()))
            .collect();
        game.step(&world_cmds, &mut events);
        for _ in 1..TURN_TICKS {
            game.step(&[], &mut events);
        }
        replay.record_turn(turn, cmds);
        if turn.is_multiple_of(CHECKSUM_EVERY) || turn + 1 == TURNS {
            replay.record_checksum(turn, game.checksum());
        }
    }
    (replay, game.checksum())
}

#[test]
fn build_world_spawns_canonical_start_and_applies_settings() {
    let settings = MatchSettings::default();
    let world = build_world(&settings, SEED, &TEAMS);
    assert_eq!(world.settings, settings);
    assert!(world.is_running());
    assert_eq!(world.tick, 0);

    let halls: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.building.is_some())
        .map(|entity| entity.id)
        .collect();
    let units: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.unit.is_some())
        .map(|entity| entity.id)
        .collect();
    assert_eq!(halls.len(), 8, "one hall per slot");
    assert_eq!(units.len(), 16, "two settlers per slot");
    for slot in 0..8u8 {
        assert_eq!(
            own_units(&world, slot).len(),
            2,
            "slot {slot} owns two settlers"
        );
        assert_eq!(
            world.players[usize::from(slot)].team,
            TEAMS[usize::from(slot)]
        );
    }
    // Slot 0's base is (8, 10): settlers start at (9, 13) and (10, 13).
    let settlers = own_units(&world, 0);
    let positions: Vec<Pos> = settlers
        .iter()
        .map(|id| world.entities.get(*id).expect("settler alive").pos)
        .collect();
    assert_eq!(
        positions,
        vec![Pos::new(9_500, 13_500), Pos::new(10_500, 13_500)]
    );
}

#[test]
fn recorded_200_turn_match_verifies_to_live_checksum() {
    let (replay, live) = record_match();
    assert_eq!(replay.version, REPLAY_VERSION);
    assert_eq!(replay.turns.len(), TURNS as usize);
    assert_eq!(replay.final_turn(), 200);
    assert_eq!(replay.verify().expect("recorded replay verifies"), live);
    // Verifying again is side-effect free.
    assert_eq!(replay.verify().expect("second verify"), live);
}

#[test]
fn tampered_command_fails_at_first_affected_checksum_turn() {
    let (mut replay, _live) = record_match();
    let (_, cmds) = replay
        .turns
        .iter_mut()
        .find(|(turn, _)| *turn == 50)
        .expect("turn 50 recorded");
    assert_eq!(cmds.len(), 1, "turn 50 carries the scripted Move");
    let units = match &cmds[0].1 {
        Command::Move { units, .. } => units.clone(),
        other => panic!("expected a Move command, got {other:?}"),
    };
    assert!(!units.is_empty(), "the scripted Move targets live units");
    // Replace the Move with a Delete so the state change persists past turn 60.
    cmds[0].1 = Command::Delete { entity: units[0] };
    // Turn 50 has no recorded checksum; the first one after it is turn 60.
    let error = replay.verify().expect_err("tampered replay must fail");
    assert!(
        error.starts_with("60 "),
        "error must start with the first affected checksum turn 60, got: {error}"
    );
    assert!(
        error.contains(" != "),
        "error must have the structured '<turn> <got> != <want>' form, got: {error}"
    );
}

#[test]
fn tampered_checksum_names_its_turn() {
    let (mut replay, _live) = record_match();
    let (_, hash) = replay
        .checksums
        .iter_mut()
        .find(|(turn, _)| *turn == 80)
        .expect("checksum at turn 80");
    *hash = hash.wrapping_add(1);
    let error = replay.verify().expect_err("tampered checksum must fail");
    assert!(
        error.starts_with("80 "),
        "unexpected checksum error: {error}"
    );
    assert!(error.contains(" != "), "unexpected checksum error: {error}");
}

#[test]
fn mismatch_error_is_turn_got_not_eq_want() {
    let settings = MatchSettings::default();
    let mut world = build_world(&settings, SEED, &TEAMS);
    let mut events = Vec::new();
    for _ in 0..TURN_TICKS {
        world.step(&[], &mut events);
    }
    let want = world.checksum();
    let got = want.wrapping_add(1);
    let mut replay = Replay::new(settings, SEED, DATA_HASH, TEAMS.to_vec());
    replay.record_turn(0, Vec::new());
    replay.record_checksum(0, got);
    let error = replay
        .verify()
        .expect_err("wrong turn 0 checksum must fail");
    assert_eq!(error, format!("0 {want} != {got}"));
}

#[test]
fn verify_fills_missing_turns_and_checks_gap_checksums() {
    let settings = MatchSettings::default();
    let mut world = build_world(&settings, SEED, &TEAMS);
    let mut events = Vec::new();
    let mut after = [0u64; 5];
    for slot in &mut after {
        for _ in 0..TURN_TICKS {
            world.step(&[], &mut events);
        }
        *slot = world.checksum();
    }
    let final_checksum = world.checksum();

    // Only turn 4 is recorded; turns 0..=3 must be filled with empty ticks.
    let mut replay = Replay::new(settings.clone(), SEED, DATA_HASH, TEAMS.to_vec());
    replay.record_turn(4, Vec::new());
    replay.record_checksum(2, after[2]);
    replay.record_checksum(4, after[4]);
    assert_eq!(replay.verify().expect("gap turns verify"), final_checksum);
    assert_eq!(replay.final_turn(), 5);

    // A checksum beyond the last recorded turn forces pending empty turns to run.
    let mut tail = Replay::new(settings, SEED, DATA_HASH, TEAMS.to_vec());
    tail.record_checksum(4, after[4]);
    assert_eq!(
        tail.verify().expect("tail checksum verifies"),
        final_checksum
    );
    assert_eq!(tail.final_turn(), 0);
}

#[test]
fn write_then_read_replay_roundtrips_and_verifies() {
    let (replay, live) = record_match();
    let file = TempFile::new("roundtrip");
    write_replay(file.path(), &replay).expect("write replay");
    let loaded = read_replay(file.path()).expect("read replay");
    assert_eq!(loaded.version, replay.version);
    assert_eq!(loaded.settings, replay.settings);
    assert_eq!(loaded.seed, replay.seed);
    assert_eq!(loaded.data_hash, replay.data_hash);
    assert_eq!(loaded.teams, replay.teams);
    assert_eq!(loaded.turns, replay.turns);
    assert_eq!(loaded.checksums, replay.checksums);
    assert_eq!(loaded.final_turn(), 200);
    assert_eq!(loaded.verify().expect("loaded replay verifies"), live);
}

#[test]
fn read_replay_rejects_bad_magic_version_truncation_and_missing_files() {
    let (replay, _live) = record_match();
    let source = TempFile::new("source");
    write_replay(source.path(), &replay).expect("write replay");
    let bytes = std::fs::read(source.path()).expect("read replay bytes");
    assert_eq!(&bytes[..4], &REPLAY_MAGIC);
    assert_eq!(&bytes[4..6], &REPLAY_VERSION.to_le_bytes());

    let bad_magic = TempFile::new("bad_magic");
    let mut modified = bytes.clone();
    modified[0] = b'X';
    std::fs::write(bad_magic.path(), &modified).expect("write bad magic");
    let error = read_replay(bad_magic.path()).expect_err("bad magic must fail");
    assert!(error.contains("magic"), "unexpected error: {error}");

    let bad_version = TempFile::new("bad_version");
    let mut modified = bytes.clone();
    modified[4..6].copy_from_slice(&(REPLAY_VERSION + 1).to_le_bytes());
    std::fs::write(bad_version.path(), &modified).expect("write bad version");
    let error = read_replay(bad_version.path()).expect_err("bad version must fail");
    assert!(error.contains("version"), "unexpected error: {error}");

    let short = TempFile::new("short");
    std::fs::write(short.path(), &bytes[..3]).expect("write short header");
    assert!(read_replay(short.path()).is_err(), "short header must fail");

    let empty = TempFile::new("empty");
    std::fs::write(empty.path(), b"").expect("write empty file");
    assert!(read_replay(empty.path()).is_err(), "empty file must fail");

    let truncated = TempFile::new("truncated");
    std::fs::write(truncated.path(), &bytes[..bytes.len() / 2]).expect("write truncated");
    assert!(
        read_replay(truncated.path()).is_err(),
        "truncated payload must fail"
    );

    let missing = TempFile::new("missing");
    let _ = std::fs::remove_file(missing.path());
    assert!(
        read_replay(missing.path()).is_err(),
        "missing file must fail"
    );
}
