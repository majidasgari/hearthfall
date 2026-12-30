//! Hand-parsed client command line: window size, demo selection and headless network modes.

use macroquad::prelude::Conf;

use crate::app::Demo;

const DEFAULT_WIDTH: i32 = 1280;
const DEFAULT_HEIGHT: i32 = 720;
const DEFAULT_FRAMES: u32 = 30;

/// Headless modes that run before any window is created.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Headless {
    /// `--demo net`: an in-process two-client loopback match.
    DemoNet,
    /// `--net-host <port>`: host one scripted smoke client.
    Host(u16),
    /// `--net-connect <addr>`: guest scripted smoke client.
    Connect(String),
}

/// Everything the binary reads from the command line.
pub struct Cli {
    pub screenshot: Option<String>,
    pub frames: u32,
    pub demo: Demo,
    /// Whether `--demo` was given explicitly.
    pub demo_given: bool,
    pub headless: Option<Headless>,
    pub click: Option<(f32, f32)>,
    pub assets: Option<String>,
    pub width: i32,
    pub height: i32,
    /// When set, every frame advances the simulation clock by this many ms.
    pub fixed_dt: Option<u32>,
    /// Map name for `--demo maps`.
    pub map_name: String,
    /// Player count for `--demo maps`.
    pub map_players: u8,
    /// Seed for `--demo maps`.
    pub map_seed: u64,
    /// Map side length for `--demo maps`.
    pub map_size: u16,
    /// Replay file to open directly (`--replay <file>`).
    pub replay: Option<String>,
}

impl Cli {
    /// Reads `std::env::args()`, keeping defaults for missing or invalid values.
    pub fn parse() -> Self {
        let mut cli = Self {
            screenshot: None,
            frames: DEFAULT_FRAMES,
            demo: Demo::Terrain,
            demo_given: false,
            headless: None,
            click: None,
            assets: None,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            fixed_dt: None,
            map_name: "great_lake".to_owned(),
            map_players: 4,
            map_seed: 1,
            map_size: 168,
            replay: None,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--screenshot" => {
                    if let Some(path) = args.next() {
                        cli.screenshot = Some(path);
                    }
                }
                "--frames" => {
                    if let Some(frames) = args.next().and_then(|value| value.parse().ok()) {
                        cli.frames = frames;
                    }
                }
                "--demo" => {
                    if let Some(value) = args.next() {
                        cli.demo_given = true;
                        if value == "net" {
                            cli.headless = Some(Headless::DemoNet);
                        } else {
                            cli.demo = Demo::parse(&value);
                        }
                    }
                }
                "--net-host" => {
                    if let Some(port) = args.next().and_then(|value| value.parse().ok()) {
                        cli.headless = Some(Headless::Host(port));
                    }
                }
                "--net-connect" => {
                    if let Some(addr) = args.next() {
                        cli.headless = Some(Headless::Connect(addr));
                    }
                }
                "--fixed-dt" => {
                    if let Some(ms) = args.next().and_then(|value| value.parse().ok()) {
                        cli.fixed_dt = Some(ms);
                    }
                }
                "--click" => {
                    let sx = args.next().and_then(|value| value.parse::<f32>().ok());
                    let sy = args.next().and_then(|value| value.parse::<f32>().ok());
                    if let (Some(sx), Some(sy)) = (sx, sy)
                        && sx.is_finite()
                        && sy.is_finite()
                    {
                        cli.click = Some((sx, sy));
                    }
                }
                "--assets" => {
                    if let Some(dir) = args.next() {
                        cli.assets = Some(dir);
                    }
                }
                "--size" => {
                    if let Some(value) = args.next() {
                        if let Some((width, height)) = parse_size(&value) {
                            cli.width = width;
                            cli.height = height;
                        } else if let Ok(size) = value.parse::<u16>() {
                            cli.map_size = size;
                        }
                    }
                }
                "--replay" => {
                    if let Some(path) = args.next() {
                        cli.replay = Some(path);
                        cli.demo_given = true;
                    }
                }
                "--map" => {
                    if let Some(value) = args.next() {
                        cli.map_name = value;
                    }
                }
                "--players" => {
                    if let Some(players) = args.next().and_then(|value| value.parse().ok()) {
                        cli.map_players = players;
                    }
                }
                "--seed" => {
                    if let Some(seed) = args.next().and_then(|value| value.parse().ok()) {
                        cli.map_seed = seed;
                    }
                }
                _ => {}
            }
        }
        cli
    }
}

/// Parses `WxH` into positive window dimensions.
pub fn parse_size(value: &str) -> Option<(i32, i32)> {
    let (w, h) = value.split_once('x').or_else(|| value.split_once('X'))?;
    let w: i32 = w.parse().ok()?;
    let h: i32 = h.parse().ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

/// Picks the assets directory: `--assets`, then `assets` in the cwd, then the repo copy.
pub fn resolve_assets_dir(argument: Option<&str>) -> String {
    if let Some(dir) = argument {
        return dir.to_owned();
    }
    if std::path::Path::new("assets/sprites/atlas.toml").exists() {
        return "assets".to_owned();
    }
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_owned()
}

/// Window configuration for non-headless runs.
pub fn window_conf(width: i32, height: i32) -> Conf {
    Conf {
        window_title: "Hearthfall".to_owned(),
        window_width: width,
        window_height: height,
        window_resizable: true,
        ..Default::default()
    }
}
