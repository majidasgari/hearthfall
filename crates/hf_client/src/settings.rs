//! Persistent client settings (M22 finish, task 22.1).
//!
//! Settings live in TOML at `~/.config/hearthfall/settings.toml`. A missing file is
//! created with defaults; a corrupt or unreadable file falls back to the defaults with a
//! human-readable error string and never panics. The struct is `#[serde(default)]` and
//! `[hotkeys]` is merged over the default table, so partial or older files still parse.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

use crate::hotkeys::{Hotkeys, KeyChord};

pub const DEFAULT_UI_SCALE_PERMILLE: u32 = 1000;
pub const MIN_UI_SCALE_PERMILLE: u32 = 750;
pub const MAX_UI_SCALE_PERMILLE: u32 = 1500;
pub const DEFAULT_MASTER_VOLUME: u32 = 800;
pub const DEFAULT_MUSIC_VOLUME: u32 = 700;
pub const DEFAULT_SFX_VOLUME: u32 = 800;

const MIN_WINDOW_WIDTH: u32 = 320;
const MAX_WINDOW_WIDTH: u32 = 7680;
const MIN_WINDOW_HEIGHT: u32 = 240;
const MAX_WINDOW_HEIGHT: u32 = 4320;

/// Tolerant shape of a `[hotkeys]` table: a missing `bindings` map (or missing
/// individual actions) falls back to [`Hotkeys::default`] entries.
#[derive(Default, Deserialize)]
struct HotkeyTable {
    #[serde(default)]
    bindings: BTreeMap<String, KeyChord>,
}

fn deserialize_hotkeys<'de, D>(deserializer: D) -> Result<Hotkeys, D::Error>
where
    D: Deserializer<'de>,
{
    let table = HotkeyTable::deserialize(deserializer)?;
    let mut hotkeys = Hotkeys::default();
    hotkeys.bindings.extend(table.bindings);
    Ok(hotkeys)
}

/// Every user-facing client option. Missing fields take their [`Settings::default`]
/// value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ui_scale_permille: u32,
    pub fullscreen: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub master_volume_permille: u32,
    pub music_volume_permille: u32,
    pub sfx_volume_permille: u32,
    pub colour_blind_palette: bool,
    pub edge_scroll: bool,
    pub show_fps: bool,
    #[serde(deserialize_with = "deserialize_hotkeys")]
    pub hotkeys: Hotkeys,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ui_scale_permille: DEFAULT_UI_SCALE_PERMILLE,
            fullscreen: false,
            window_width: 1280,
            window_height: 720,
            master_volume_permille: DEFAULT_MASTER_VOLUME,
            music_volume_permille: DEFAULT_MUSIC_VOLUME,
            sfx_volume_permille: DEFAULT_SFX_VOLUME,
            colour_blind_palette: false,
            edge_scroll: true,
            show_fps: false,
            hotkeys: Hotkeys::default(),
        }
    }
}

impl Settings {
    /// Clamps scale, volumes and window size into sane ranges; applied on load and save.
    pub fn clamp_values(&mut self) {
        self.ui_scale_permille = self
            .ui_scale_permille
            .clamp(MIN_UI_SCALE_PERMILLE, MAX_UI_SCALE_PERMILLE);
        self.master_volume_permille = self.master_volume_permille.min(1000);
        self.music_volume_permille = self.music_volume_permille.min(1000);
        self.sfx_volume_permille = self.sfx_volume_permille.min(1000);
        self.window_width = self.window_width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH);
        self.window_height = self
            .window_height
            .clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT);
    }
}

/// Multiplies a base pixel size by the UI scale (`ui_scale_permille / 1000`), with the
/// scale clamped to the supported 75%..=150% range.
pub fn scaled(px: f32, s: &Settings) -> f32 {
    let permille = s
        .ui_scale_permille
        .clamp(MIN_UI_SCALE_PERMILLE, MAX_UI_SCALE_PERMILLE);
    px * permille as f32 / 1000.0
}

/// Default settings file: `$HOME/.config/hearthfall/settings.toml`, with `.` as the
/// base directory when `HOME` is unset or empty.
pub fn default_path() -> PathBuf {
    let base = match std::env::var_os("HOME") {
        Some(home) if !home.is_empty() => PathBuf::from(home),
        _ => PathBuf::from("."),
    };
    base.join(".config")
        .join("hearthfall")
        .join("settings.toml")
}

/// Loads settings from [`default_path`], creating defaults when the file is missing.
pub fn load() -> (Settings, Option<String>) {
    load_from(&default_path())
}

/// Loads settings from `path`. A missing file is created with defaults; a corrupt or
/// unreadable file yields [`Settings::default`] plus an error string. Never panics.
pub fn load_from(path: &Path) -> (Settings, Option<String>) {
    match fs::read_to_string(path) {
        Ok(text) => match toml::from_str::<Settings>(&text) {
            Ok(mut settings) => {
                settings.clamp_values();
                (settings, None)
            }
            Err(error) => (
                Settings::default(),
                Some(format!("invalid settings file {}: {error}", path.display())),
            ),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let settings = Settings::default();
            let error = settings.save_to(path).err();
            (settings, error)
        }
        Err(error) => (
            Settings::default(),
            Some(format!("failed to read {}: {error}", path.display())),
        ),
    }
}

/// Saves settings to [`default_path`].
pub fn save(settings: &Settings) -> Result<(), String> {
    settings.save_to(&default_path())
}

impl Settings {
    /// Loads settings from [`default_path`] (same as the free [`load`] function).
    pub fn load() -> (Settings, Option<String>) {
        load()
    }

    /// Loads settings from `path` (same as the free [`load_from`] function).
    pub fn load_from(path: &Path) -> (Settings, Option<String>) {
        load_from(path)
    }

    /// Saves these settings to [`default_path`], creating parent directories as needed.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&default_path())
    }

    /// Saves these settings as TOML to `path`, creating parent directories as needed.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
        }
        let mut clean = self.clone();
        clean.clamp_values();
        let text = toml::to_string(&clean)
            .map_err(|error| format!("failed to encode settings: {error}"))?;
        fs::write(path, text)
            .map_err(|error| format!("failed to write {}: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "hearthfall_settings_{tag}_{}_{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn path(&self, file: &str) -> PathBuf {
            self.0.join(file)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn defaults_match_the_contract() {
        let s = Settings::default();
        assert_eq!(s.ui_scale_permille, 1000);
        assert!(!s.fullscreen);
        assert_eq!((s.window_width, s.window_height), (1280, 720));
        assert_eq!(s.master_volume_permille, 800);
        assert_eq!(s.music_volume_permille, 700);
        assert_eq!(s.sfx_volume_permille, 800);
        assert!(!s.colour_blind_palette);
        assert!(s.edge_scroll);
        assert!(!s.show_fps);
        assert_eq!(s.hotkeys, Hotkeys::default());
    }

    #[test]
    fn save_load_round_trip_preserves_every_field() {
        let dir = TempDir::new("roundtrip");
        let path = dir.path("nested/settings.toml");
        let mut settings = Settings {
            ui_scale_permille: 1250,
            fullscreen: true,
            window_width: 1600,
            window_height: 900,
            master_volume_permille: 550,
            music_volume_permille: 250,
            sfx_volume_permille: 1000,
            colour_blind_palette: true,
            edge_scroll: false,
            show_fps: true,
            hotkeys: Hotkeys::default(),
        };
        let chord = KeyChord {
            key: "Z".to_owned(),
            ctrl: true,
            shift: false,
            alt: false,
        };
        settings.hotkeys.set("patrol", chord).unwrap();
        settings.save_to(&path).unwrap();
        assert!(path.exists());

        let (loaded, error) = load_from(&path);
        assert_eq!(error, None);
        assert_eq!(loaded, settings);
        assert_eq!(loaded.hotkeys.label("patrol").as_deref(), Some("Ctrl+Z"));
    }

    #[test]
    fn missing_file_is_created_with_defaults() {
        let dir = TempDir::new("missing");
        let path = dir.path("deep/config/settings.toml");
        assert!(!path.exists());
        let (loaded, error) = load_from(&path);
        assert_eq!(error, None);
        assert_eq!(loaded, Settings::default());
        assert!(path.exists(), "load_from must create defaults on disk");
        let (again, error) = load_from(&path);
        assert_eq!(error, None);
        assert_eq!(again, Settings::default());
    }

    #[test]
    fn corrupt_or_unreadable_file_falls_back_without_panicking() {
        let dir = TempDir::new("bad");
        let garbage = dir.path("garbage.toml");
        fs::write(&garbage, "ui_scale_permille = [[[ not toml").unwrap();
        let (loaded, error) = load_from(&garbage);
        assert_eq!(loaded, Settings::default());
        assert!(error.is_some_and(|e| !e.is_empty()));

        let wrong_type = dir.path("wrong_type.toml");
        fs::write(&wrong_type, "fullscreen = \"yes\"\n").unwrap();
        let (loaded, error) = load_from(&wrong_type);
        assert_eq!(loaded, Settings::default());
        assert!(error.is_some());

        // A directory cannot be read as a file.
        let (loaded, error) = load_from(&dir.0);
        assert_eq!(loaded, Settings::default());
        assert!(error.is_some());
    }

    #[test]
    fn partial_files_use_defaults_for_every_missing_field() {
        let dir = TempDir::new("partial");
        let empty = dir.path("empty.toml");
        fs::write(&empty, "").unwrap();
        let (loaded, error) = load_from(&empty);
        assert_eq!(error, None);
        assert_eq!(loaded, Settings::default());

        let one_field = dir.path("one.toml");
        fs::write(&one_field, "fullscreen = true\n").unwrap();
        let (loaded, error) = load_from(&one_field);
        assert_eq!(error, None);
        assert_eq!(
            loaded,
            Settings {
                fullscreen: true,
                ..Settings::default()
            }
        );

        let partial_hotkeys = dir.path("hotkeys.toml");
        fs::write(
            &partial_hotkeys,
            "[hotkeys.bindings.patrol]\nkey = \"Z\"\nctrl = true\n",
        )
        .unwrap();
        let (loaded, error) = load_from(&partial_hotkeys);
        assert_eq!(error, None);
        assert_eq!(loaded.hotkeys.label("patrol").as_deref(), Some("Ctrl+Z"));
        assert_eq!(loaded.hotkeys.label("follow").as_deref(), Some("N"));
        assert_eq!(loaded.hotkeys.bindings.len(), crate::hotkeys::ACTIONS.len());

        let empty_hotkeys = dir.path("empty_hotkeys.toml");
        fs::write(&empty_hotkeys, "[hotkeys]\n").unwrap();
        let (loaded, error) = load_from(&empty_hotkeys);
        assert_eq!(error, None);
        assert_eq!(loaded.hotkeys, Hotkeys::default());
    }

    #[test]
    fn load_clamps_scale_volumes_and_window_size() {
        let dir = TempDir::new("clamp");
        let low = dir.path("low.toml");
        fs::write(
            &low,
            "ui_scale_permille = 100\nwindow_width = 0\nwindow_height = 99999\n\
             master_volume_permille = 4000\nmusic_volume_permille = 1200\nsfx_volume_permille = 5\n",
        )
        .unwrap();
        let (loaded, error) = load_from(&low);
        assert_eq!(error, None);
        assert_eq!(loaded.ui_scale_permille, 750);
        assert_eq!(loaded.window_width, 320);
        assert_eq!(loaded.window_height, 4320);
        assert_eq!(loaded.master_volume_permille, 1000);
        assert_eq!(loaded.music_volume_permille, 1000);
        assert_eq!(loaded.sfx_volume_permille, 5);

        let high = dir.path("high.toml");
        fs::write(&high, "ui_scale_permille = 9000\n").unwrap();
        let (loaded, error) = load_from(&high);
        assert_eq!(error, None);
        assert_eq!(loaded.ui_scale_permille, 1500);
    }

    #[test]
    fn scaled_multiplies_and_clamps_to_supported_range() {
        let mut s = Settings::default();
        assert!((scaled(100.0, &s) - 100.0).abs() < 1e-4);
        s.ui_scale_permille = 1500;
        assert!((scaled(100.0, &s) - 150.0).abs() < 1e-4);
        s.ui_scale_permille = 750;
        assert!((scaled(100.0, &s) - 75.0).abs() < 1e-4);
        s.ui_scale_permille = 5000;
        assert!((scaled(100.0, &s) - 150.0).abs() < 1e-4);
        s.ui_scale_permille = 1;
        assert!((scaled(100.0, &s) - 75.0).abs() < 1e-4);
    }

    #[test]
    fn default_path_points_into_config_dir() {
        let path = default_path();
        assert!(
            path.ends_with(".config/hearthfall/settings.toml"),
            "{path:?}"
        );
    }
}
