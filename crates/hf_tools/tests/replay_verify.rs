//! Integration tests for the `replay_verify` binary output contract.

use std::path::{Path, PathBuf};
use std::process::Command;

use hf_core::consts::TURN_TICKS;
use hf_net::replay::{Replay, build_world, write_replay};
use hf_sim::MatchSettings;

const SEED: u64 = 42;
const DATA_HASH: u64 = 0x5EED_1234_ABCD_0001;

struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "hf_tools_replay_verify_{tag}_{}.hfr",
            std::process::id()
        ));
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

/// Checksum of the canonical world after one empty turn (four ticks).
fn turn0_checksum(settings: &MatchSettings, teams: &[u8]) -> u64 {
    let mut world = build_world(settings, SEED, teams);
    let mut events = Vec::new();
    for _ in 0..TURN_TICKS {
        world.step(&[], &mut events);
    }
    world.checksum()
}

#[test]
fn binary_reports_structured_mismatch_and_ok_contracts() {
    let settings = MatchSettings::default();
    let teams: Vec<u8> = (0..8).map(|slot| slot / 2).collect();
    let good = turn0_checksum(&settings, &teams);
    let bad = good.wrapping_add(1);

    let mut failing = Replay::new(settings.clone(), SEED, DATA_HASH, teams.clone());
    failing.record_turn(0, Vec::new());
    failing.record_checksum(0, bad);
    let fail_file = TempFile::new("fail");
    write_replay(fail_file.path(), &failing).expect("write failing replay");
    let out = Command::new(env!("CARGO_BIN_EXE_replay_verify"))
        .arg(fail_file.path())
        .output()
        .expect("run replay_verify on failing replay");
    assert!(!out.status.success(), "failing replay must exit nonzero");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let trimmed = stdout.trim();
    assert_eq!(trimmed, format!("replay FAIL 0 {good} != {bad}"));

    let mut passing = Replay::new(settings, SEED, DATA_HASH, teams);
    passing.record_turn(0, Vec::new());
    passing.record_checksum(0, good);
    let ok_file = TempFile::new("ok");
    write_replay(ok_file.path(), &passing).expect("write passing replay");
    let out = Command::new(env!("CARGO_BIN_EXE_replay_verify"))
        .arg(ok_file.path())
        .output()
        .expect("run replay_verify on passing replay");
    assert!(out.status.success(), "passing replay must exit zero");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let trimmed = stdout.trim();
    assert_eq!(trimmed, format!("replay ok turn 1 checksum {good}"));
}
