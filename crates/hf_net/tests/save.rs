//! Save-file round trip, continuation determinism and error handling.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::save::{SAVE_MAGIC, SAVE_VERSION, SaveError, SaveFile, read_save, write_save};
use hf_sim::{Command, World};

const SEED: u64 = 0x5eed_1234;
const SAVE_TICK: u32 = 400;
const EXTRA_TICKS: u32 = 200;

fn temp_path(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "hf_save_{tag}_{}_{}.hfsave",
        std::process::id(),
        nanos
    ))
}

struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> Self {
        Self(temp_path(tag))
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

struct Fixture {
    world: World,
    /// Per-player unit groups, indexed by player (0 and 1).
    groups: Vec<Vec<EntityId>>,
    halls: Vec<EntityId>,
}

fn build_fixture() -> Fixture {
    let mut world = World::new(SEED);
    let hall = world
        .data
        .building_key("hall")
        .expect("default data has a hall");
    let settler = world
        .data
        .unit_key("settler")
        .expect("default data has a settler");
    let hall_tiles = [Tile { x: 10, y: 10 }, Tile { x: 45, y: 45 }];
    let spawns: [[Pos; 3]; 2] = [
        [
            Pos::new(12_500, 12_500),
            Pos::new(13_500, 12_500),
            Pos::new(12_500, 13_500),
        ],
        [
            Pos::new(47_500, 47_500),
            Pos::new(48_500, 47_500),
            Pos::new(47_500, 48_500),
        ],
    ];
    let mut halls = Vec::new();
    let mut groups = Vec::new();
    for (index, player) in [PlayerId(0), PlayerId(1)].into_iter().enumerate() {
        let hall_id = world
            .spawn_building(hall, player, hall_tiles[index])
            .expect("hall spawns");
        halls.push(hall_id);
        let mut units = Vec::new();
        for pos in spawns[index] {
            let id = world
                .spawn_unit(settler, player, pos)
                .expect("settler spawns");
            units.push(id);
        }
        groups.push(units);
    }
    Fixture {
        world,
        groups,
        halls,
    }
}

/// Deterministic command script: every 40 ticks both players send one group
/// toward a new destination and queue a train order at their hall.
fn script_for_tick(fixture: &Fixture, tick: u32) -> Vec<(PlayerId, Command)> {
    if !tick.is_multiple_of(40) {
        return Vec::new();
    }
    let step = (tick / 40) as i32;
    let targets = [
        [
            Pos::new(16_500 + step * 500, 14_500),
            Pos::new(14_500, 16_500 + step * 500),
        ],
        [
            Pos::new(43_500 - step * 500, 45_500),
            Pos::new(45_500, 43_500 - step * 500),
        ],
    ];
    let mut commands = Vec::new();
    for (index, player) in [PlayerId(0), PlayerId(1)].into_iter().enumerate() {
        let target = targets[index][(step as usize) % 2];
        commands.push((
            player,
            Command::Move {
                units: fixture.groups[index].clone(),
                to: target,
                queue: false,
            },
        ));
        commands.push((
            player,
            Command::Train {
                building: fixture.halls[index],
                def: fixture.world.data.unit_key("settler").expect("settler def"),
                count: 1,
            },
        ));
    }
    commands
}

fn run_ticks(fixture: &Fixture, world: &mut World, ticks: u32) {
    let mut events = Vec::new();
    for _ in 0..ticks {
        let tick = world.tick;
        let commands = script_for_tick(fixture, tick);
        world.step(&commands, &mut events);
    }
}

fn make_save(world: &World) -> SaveFile {
    SaveFile {
        version: SAVE_VERSION,
        settings: world.settings.clone(),
        seed: SEED,
        data_hash: hf_data::data_hash(&hf_data::load_default().expect("default data loads")),
        world: world.clone(),
        saved_at_tick: SAVE_TICK,
    }
}

#[test]
fn round_trip_mid_match_world() {
    let fixture = build_fixture();
    let mut world = fixture.world.clone();
    run_ticks(&fixture, &mut world, SAVE_TICK);
    assert_eq!(world.tick, SAVE_TICK);
    let original_checksum = world.checksum();

    let file = TempFile::new("roundtrip");
    let save = make_save(&world);
    write_save(file.path(), &save).expect("save writes");
    let loaded = read_save(file.path()).expect("save reads");

    assert_eq!(loaded.version, SAVE_VERSION);
    assert_eq!(loaded.seed, SEED);
    assert_eq!(loaded.saved_at_tick, SAVE_TICK);
    assert_eq!(loaded.data_hash, save.data_hash);
    assert_eq!(loaded.world.checksum(), original_checksum);
    assert_eq!(loaded.settings, world.settings);
}

#[test]
fn continuing_after_load_matches_original() {
    let fixture = build_fixture();
    let mut original = fixture.world.clone();
    run_ticks(&fixture, &mut original, SAVE_TICK);

    let file = TempFile::new("continue");
    write_save(file.path(), &make_save(&original)).expect("save writes");
    let mut loaded = read_save(file.path()).expect("save reads").world;
    assert_eq!(loaded.checksum(), original.checksum());

    run_ticks(&fixture, &mut original, EXTRA_TICKS);
    run_ticks(&fixture, &mut loaded, EXTRA_TICKS);
    assert_eq!(original.tick, SAVE_TICK + EXTRA_TICKS);
    assert_eq!(loaded.tick, original.tick);
    assert_eq!(loaded.checksum(), original.checksum());
}

#[test]
fn wrong_magic_returns_bad_magic() {
    let file = TempFile::new("badmagic");
    std::fs::write(file.path(), b"XXXX\x01\x00rest").expect("write junk");
    let err = read_save(file.path()).expect_err("bad magic rejected");
    assert!(matches!(err, SaveError::BadMagic), "{err:?}");
}

#[test]
fn short_file_returns_bad_magic() {
    let file = TempFile::new("short");
    std::fs::write(file.path(), b"HFS").expect("write short file");
    let err = read_save(file.path()).expect_err("short file rejected");
    assert!(matches!(err, SaveError::BadMagic), "{err:?}");
}

#[test]
fn header_only_file_is_corrupt() {
    let file = TempFile::new("headeronly");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&SAVE_MAGIC);
    bytes.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    std::fs::write(file.path(), bytes).expect("write header");
    let err = read_save(file.path()).expect_err("empty payload rejected");
    assert!(matches!(err, SaveError::Corrupt(_)), "{err:?}");
}

#[test]
fn truncated_payload_is_corrupt() {
    let fixture = build_fixture();
    let mut world = fixture.world.clone();
    run_ticks(&fixture, &mut world, SAVE_TICK);
    let file = TempFile::new("truncated");
    write_save(file.path(), &make_save(&world)).expect("save writes");
    let mut bytes = std::fs::read(file.path()).expect("read saved bytes");
    bytes.truncate(bytes.len() - 16);
    std::fs::write(file.path(), bytes).expect("write truncated save");
    let err = read_save(file.path()).expect_err("truncated payload rejected");
    assert!(matches!(err, SaveError::Corrupt(_)), "{err:?}");
}

#[test]
fn wrong_header_version_returns_version() {
    let fixture = build_fixture();
    let world = fixture.world.clone();
    let file = TempFile::new("badversion");
    write_save(file.path(), &make_save(&world)).expect("save writes");
    let mut bytes = std::fs::read(file.path()).expect("read saved bytes");
    bytes[4..6].copy_from_slice(&99u16.to_le_bytes());
    std::fs::write(file.path(), bytes).expect("write patched save");
    let err = read_save(file.path()).expect_err("wrong version rejected");
    assert!(matches!(err, SaveError::Version(99)), "{err:?}");
}

#[test]
fn decoded_version_mismatch_returns_version() {
    let fixture = build_fixture();
    let mut save = make_save(&fixture.world);
    save.version = 7;
    let payload = postcard::to_stdvec(&save).expect("payload encodes");
    let file = TempFile::new("decodedversion");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&SAVE_MAGIC);
    bytes.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    bytes.extend_from_slice(&payload);
    std::fs::write(file.path(), bytes).expect("write mismatched save");
    let err = read_save(file.path()).expect_err("mismatched payload version rejected");
    assert!(matches!(err, SaveError::Version(7)), "{err:?}");
}

#[test]
fn missing_file_returns_io() {
    let file = TempFile::new("missing");
    let err = read_save(file.path()).expect_err("missing file rejected");
    assert!(matches!(err, SaveError::Io(_)), "{err:?}");
}
