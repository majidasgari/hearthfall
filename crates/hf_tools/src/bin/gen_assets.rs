//! Deterministic placeholder art and sounds for Hearthfall.
//!
//! `gen_assets --out assets` writes `sprites/atlas.png`, `sprites/atlas.toml`
//! and 24 synthesized `sounds/*.wav` files. No clock, RNG state or hash-map
//! iteration order leaks into the output.

// `src/bin/gen_assets.rs` is a crate root, so child modules live beside it in
// `gen_assets/` only via explicit paths (which also keeps Cargo from treating
// them as extra binaries).
#[path = "gen_assets/art.rs"]
mod art;
#[path = "gen_assets/atlas.rs"]
mod atlas;
#[path = "../font5x7.rs"]
mod font5x7;
#[path = "gen_assets/sound.rs"]
mod sound;
#[cfg(test)]
#[path = "gen_assets/tests.rs"]
mod tests;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::art::build_frames;
use crate::atlas::{export_png, pack};
use crate::sound::{SOUNDS, wav_bytes};

struct Report {
    frames: usize,
    sounds: usize,
    atlas_w: usize,
    atlas_h: usize,
    bytes: u64,
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    fs::write(path, data).map_err(|e| format!("write {}: {e}", path.display()))
}

fn generate(out: &Path) -> Result<Report, String> {
    let data = hf_data::load_default().map_err(|e| format!("load data: {e}"))?;
    let frames = build_frames(&data);
    let atlas = pack(&frames)?;
    let (sprites, sounds) = (out.join("sprites"), out.join("sounds"));
    for dir in [&sprites, &sounds] {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    let png = sprites.join("atlas.png");
    export_png(&png, &atlas)?;
    let bytes = fs::metadata(&png)
        .map_err(|e| format!("stat {}: {e}", png.display()))?
        .len();
    write(&sprites.join("atlas.toml"), atlas.toml.as_bytes())?;
    for spec in &SOUNDS {
        write(&sounds.join(format!("{}.wav", spec.0)), &wav_bytes(spec))?;
    }
    Ok(Report {
        frames: atlas.frames.len(),
        sounds: SOUNDS.len(),
        atlas_w: atlas.w,
        atlas_h: atlas.h,
        bytes,
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(r) => {
            println!("frames: {}", r.frames);
            println!("sounds: {}", r.sounds);
            println!("atlas: {}x{}", r.atlas_w, r.atlas_h);
            println!("bytes: {}", r.bytes);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Report, String> {
    let mut out = PathBuf::from("assets");
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--out" {
            out = PathBuf::from(args.next().ok_or_else(usage)?);
        } else {
            return Err(usage());
        }
    }
    generate(&out)
}

fn usage() -> String {
    "usage: gen_assets [--out <dir>]".to_string()
}
