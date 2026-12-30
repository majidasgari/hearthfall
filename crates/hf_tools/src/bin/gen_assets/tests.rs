//! Tests for the generation pipeline and its deterministic artifacts.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use macroquad::texture::Image;

use super::art::{ANIMS, build_frames};
use super::atlas::{Frame, pack};
use super::generate;
use super::sound::{RATE, SOUNDS, wav_bytes};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// Unique temporary output directory, removed when the test ends.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(env::temp_dir().join(format!("hearthfall_gen_assets_{}_{n}", std::process::id())))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn loaded_frames() -> BTreeMap<(u8, String), Frame> {
    build_frames(&hf_data::load_default().unwrap())
}

#[test]
fn two_runs_are_identical_and_png_is_upright() {
    let (a, b) = (Temp::new(), Temp::new());
    let (ra, rb) = (generate(&a.0).unwrap(), generate(&b.0).unwrap());
    assert_eq!((ra.frames, ra.sounds), (6675, 24));
    assert_eq!(
        (ra.atlas_w, ra.atlas_h, ra.bytes),
        (rb.atlas_w, rb.atlas_h, rb.bytes)
    );
    assert!(ra.atlas_w > 0 && ra.atlas_w <= 4096 && ra.atlas_h > 0 && ra.atlas_h <= 4096);
    assert_eq!(fs::read_dir(a.0.join("sounds")).unwrap().count(), 24);
    for file in ["sprites/atlas.toml", "sprites/atlas.png"] {
        let (x, y) = (
            fs::read(a.0.join(file)).unwrap(),
            fs::read(b.0.join(file)).unwrap(),
        );
        assert_eq!(x, y, "{file}");
    }
    for spec in &SOUNDS {
        let file = format!("sounds/{}.wav", spec.0);
        let (x, y) = (
            fs::read(a.0.join(&file)).unwrap(),
            fs::read(b.0.join(&file)).unwrap(),
        );
        assert_eq!(x, y, "{file}");
    }
    let png = fs::read(a.0.join("sprites/atlas.png")).unwrap();
    assert_eq!(ra.bytes as usize, png.len());

    // The decoded PNG is top-down like the generator canvas. If macroquad's
    // export flip were not compensated, each frame region would be upside down.
    let frames = loaded_frames();
    let atlas = pack(&frames).unwrap();
    let img = Image::from_file_with_format(&png, None).unwrap();
    assert_eq!(
        (usize::from(img.width), usize::from(img.height)),
        (atlas.w, atlas.h)
    );
    for (kind, key) in [
        (0u8, "unit/settler/idle/0/0"),
        (0, "unit/war_galley/attack/3/2"),
        (1, "building/hall/2/0"),
    ] {
        let f = &frames[&(kind, key.to_string())];
        let p = atlas.frames.iter().find(|p| p.key == key).unwrap();
        for y in 0..f.h {
            let dst = ((p.y + y) * atlas.w + p.x) * 4;
            let src = y * f.w * 4;
            assert_eq!(
                &img.bytes[dst..dst + f.w * 4],
                &f.px[src..src + f.w * 4],
                "{key} row {y}"
            );
        }
    }
}

#[derive(serde::Deserialize)]
struct AtlasFile {
    image: String,
    frame: Vec<AtlasEntry>,
}

#[derive(serde::Deserialize)]
struct AtlasEntry {
    key: String,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[test]
fn frame_keys_sizes_and_packing_match_contract() {
    let frames = loaded_frames();
    assert_eq!(frames.len(), 6675);
    let atlas = pack(&frames).unwrap();
    assert!((1..=4096).contains(&atlas.w) && (1..=4096).contains(&atlas.h));
    assert_eq!(atlas.frames.len(), 6675);
    for key in [
        "unit/settler/idle/0/0",
        "unit/horsebow/attack/7/2",
        "unit/war_galley/die/6/3",
        "unit/chaplain/gather/3/1",
        "building/hall/0/0",
        "building/hall/2/0",
        "building/timber_gate/1/0",
        "building/great_monument/2/0",
    ] {
        assert!(atlas.frames.iter().any(|p| p.key == key), "missing {key}");
    }
    let parsed: AtlasFile = toml::from_str(&atlas.toml).unwrap();
    assert_eq!(parsed.image, "atlas.png");
    assert_eq!(parsed.frame.len(), 6675);
    for (p, e) in atlas.frames.iter().zip(&parsed.frame) {
        assert_eq!(
            (
                p.key.as_str(),
                p.x as u32,
                p.y as u32,
                p.w as u32,
                p.h as u32
            ),
            (e.key.as_str(), e.x, e.y, e.w, e.h)
        );
    }
    let size = |kind: u8, key: &str| {
        let f = &frames[&(kind, key.to_string())];
        (f.w, f.h)
    };
    assert_eq!(size(0, "unit/settler/idle/0/0"), (32, 48));
    assert_eq!(size(1, "building/hall/0/0"), (256, 160));
    assert_eq!(size(1, "building/timber_gate/1/0"), (160, 112));
    assert_eq!(size(1, "building/great_monument/2/0"), (320, 192));
    // All 15 frames of each direction differ for a sample of classes.
    for unit in ["settler", "horsebow", "war_galley"] {
        for dir in 0..8 {
            let mut distinct = BTreeSet::new();
            for (_, name, count) in ANIMS {
                for idx in 0..count {
                    let key = (0, format!("unit/{unit}/{name}/{dir}/{idx}"));
                    assert!(
                        distinct.insert(&frames[&key].px),
                        "{unit} {name}/{dir}/{idx}"
                    );
                }
            }
            assert_eq!(distinct.len(), 15);
        }
    }
    // Every frame is RGBA and unit/building frames have art, letter and a
    // transparent corner.
    for f in frames.values() {
        assert_eq!(f.px.len(), f.w * f.h * 4);
    }
    for (kind, key) in [(0u8, "unit/settler/idle/0/0"), (1, "building/hall/2/0")] {
        let f = &frames[&(kind, key.to_string())];
        assert_eq!(f.px[..4], [0, 0, 0, 0], "{key} background");
        assert!(
            f.px.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] == 255 && p[2] == 217),
            "{key} player fill"
        );
        assert!(
            f.px.as_chunks::<4>().0.contains(&[255, 255, 255, 255]),
            "{key} white letter"
        );
    }
}

#[test]
fn saved_repo_atlas_has_idle_frames_for_every_unit_def() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites/atlas.toml");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    let atlas: AtlasFile = toml::from_str(&text).unwrap();
    assert!(!atlas.frame.is_empty(), "saved atlas has no frames");
    let keys: BTreeSet<&str> = atlas.frame.iter().map(|entry| entry.key.as_str()).collect();
    let data = hf_data::load_default().unwrap();
    let mut checked = 0usize;
    for unit in data.units() {
        checked += 1;
        let prefix = format!("unit/{}/idle/", unit.key);
        assert!(
            keys.iter().any(|key| key.starts_with(&prefix)),
            "saved atlas missing idle frames for unit {}",
            unit.key
        );
    }
    assert!(checked > 0, "no unit definitions loaded");
}

#[test]
fn wav_files_have_valid_headers_and_lengths() {
    assert_eq!(SOUNDS.len(), 24);
    let mut names: Vec<&str> = SOUNDS.iter().map(|s| s.0).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "alert_attack",
            "attack_arrow",
            "attack_siege",
            "attack_sword",
            "bell",
            "build_done",
            "build_place",
            "building_collapse",
            "click",
            "command_ack",
            "convert",
            "drop_off",
            "era_up",
            "fanfare",
            "gather_food",
            "gather_gold",
            "gather_stone",
            "gather_wood",
            "hit_building",
            "hit_melee",
            "research_done",
            "select",
            "train_done",
            "unit_die",
        ]
    );
    for spec in &SOUNDS {
        let w = wav_bytes(spec);
        assert!(w.starts_with(b"RIFF") && &w[8..16] == b"WAVEfmt " && &w[36..40] == b"data");
        let u32_at = |o: usize| u32::from_le_bytes(w[o..o + 4].try_into().unwrap());
        let u16_at = |o: usize| u16::from_le_bytes(w[o..o + 2].try_into().unwrap());
        assert_eq!(
            (
                u16_at(20),
                u16_at(22),
                u32_at(24),
                u32_at(28),
                u16_at(32),
                u16_at(34)
            ),
            (1, 1, RATE, RATE * 2, 2, 16),
            "{}",
            spec.0
        );
        let data = u32_at(40) as usize;
        assert_eq!(data, w.len() - 44, "{}", spec.0);
        assert_eq!(u32_at(4) as usize, w.len() - 8, "{}", spec.0);
        let samples = data / 2;
        assert!((1764..=19845).contains(&samples), "{} {samples}", spec.0);
        assert!(w[44..].iter().any(|b| *b != 0), "{} is silent", spec.0);
    }
}
