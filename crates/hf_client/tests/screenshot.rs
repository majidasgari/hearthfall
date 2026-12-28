//! Integration test: the client renders both demo maps to PNG under Xvfb.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// Xvfb server arguments: `xvfb-run -s` takes the whole string as one argument.
const XVFB_SERVER_ARGS: &str = "-screen 0 1280x720x24";

/// Runs the built client headlessly for eight frames and saves a screenshot.
fn run_client(screenshot: &Path, demo: &str) -> Result<Output, std::io::Error> {
    Command::new("xvfb-run")
        .arg("-a")
        .arg("-s")
        .arg(XVFB_SERVER_ARGS)
        .arg(env!("CARGO_BIN_EXE_hf_client"))
        .arg("--frames")
        .arg("8")
        .arg("--screenshot")
        .arg(screenshot)
        .arg("--demo")
        .arg(demo)
        .output()
}

fn assert_success(what: &str, output: &Output) {
    assert!(
        output.status.success(),
        "{what} failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn demo_maps_render_to_png() {
    let dir =
        std::env::temp_dir().join(format!("hearthfall_screenshot_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp directory");
    let terrain_path = dir.join("terrain.png");
    let empty_path = dir.join("empty.png");

    let terrain = match run_client(&terrain_path, "terrain") {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!("skipping screenshot test: xvfb-run not found on PATH");
            return;
        }
        Err(error) => panic!("failed to spawn xvfb-run: {error}"),
    };
    assert_success("terrain demo", &terrain);
    let empty = run_client(&empty_path, "empty").expect("spawn empty demo");
    assert_success("empty demo", &empty);

    let terrain_png = fs::read(&terrain_path).expect("read terrain screenshot");
    let empty_png = fs::read(&empty_path).expect("read empty screenshot");

    assert!(
        terrain_png.starts_with(&PNG_MAGIC),
        "terrain screenshot is not a PNG"
    );
    assert!(
        empty_png.starts_with(&PNG_MAGIC),
        "empty screenshot is not a PNG"
    );
    assert!(
        terrain_png.len() > 10_000,
        "terrain screenshot is only {} bytes",
        terrain_png.len()
    );
    assert_ne!(
        terrain_png, empty_png,
        "terrain and empty screenshots are identical"
    );

    let _ = fs::remove_dir_all(&dir);
}
