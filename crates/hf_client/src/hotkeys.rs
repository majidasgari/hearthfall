//! Rebinnable keyboard shortcuts (M19 controls).
//!
//! Every action the client exposes is looked up through [`Hotkeys`], which maps a stable
//! action id to a [`KeyChord`]. Bindings are persisted as TOML at
//! `~/.config/hearthfall/hotkeys.toml`; a missing file is created with defaults and a
//! malformed file falls back to the defaults with a human-readable error, never a panic.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use macroquad::prelude::{KeyCode, is_key_down, is_key_pressed};
use serde::{Deserialize, Serialize};

/// One key plus its modifier state. `key` is the canonical macroquad `KeyCode` variant
/// name (`"Q"`, `"Period"`, `"Key0"`, `"Space"`, `"F3"`, ...).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct KeyChord {
    pub key: String,
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

/// Complete binding table keyed by action id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkeys {
    pub bindings: BTreeMap<String, KeyChord>,
}

/// Every bindable action as `(action id, display label)`, in menu order.
pub const ACTIONS: &[(&str, &str)] = &[
    ("idle_settler", "Idle settler"),
    ("idle_military", "Idle military"),
    ("go_hall", "Go to Hall"),
    ("jump_alert", "Jump to last alert"),
    ("chat", "Chat"),
    ("pause", "Pause"),
    ("attack_move", "Attack-move"),
    ("patrol", "Patrol"),
    ("guard", "Guard"),
    ("follow", "Follow"),
    ("stop", "Stop"),
    ("group_0", "Control group 0"),
    ("group_1", "Control group 1"),
    ("group_2", "Control group 2"),
    ("group_3", "Control group 3"),
    ("group_4", "Control group 4"),
    ("group_5", "Control group 5"),
    ("group_6", "Control group 6"),
    ("group_7", "Control group 7"),
    ("group_8", "Control group 8"),
    ("group_9", "Control group 9"),
    ("grid_0", "Command slot 1"),
    ("grid_1", "Command slot 2"),
    ("grid_2", "Command slot 3"),
    ("grid_3", "Command slot 4"),
    ("grid_4", "Command slot 5"),
    ("grid_5", "Command slot 6"),
    ("grid_6", "Command slot 7"),
    ("grid_7", "Command slot 8"),
    ("grid_8", "Command slot 9"),
    ("grid_9", "Command slot 10"),
    ("grid_10", "Command slot 11"),
    ("grid_11", "Command slot 12"),
    ("grid_12", "Command slot 13"),
    ("grid_13", "Command slot 14"),
    ("grid_14", "Command slot 15"),
    ("grid_15", "Command slot 16"),
    ("cancel_build", "Cancel build placement"),
];

const GRID_KEYS: [&str; 16] = [
    "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "A", "S", "D", "F", "G", "H",
];

fn plain(key: &str) -> KeyChord {
    KeyChord {
        key: key.to_owned(),
        ctrl: false,
        shift: false,
        alt: false,
    }
}

fn ctrl(key: &str) -> KeyChord {
    KeyChord {
        key: key.to_owned(),
        ctrl: true,
        shift: false,
        alt: false,
    }
}

/// Builds the default table directly. Two overlaps are intentional per the controls
/// contract: `attack_move` shares `A` with `grid_10`, and `stop` shares `S` with
/// `grid_11`; therefore defaults bypass [`Hotkeys::set`]'s duplicate check.
fn default_bindings() -> BTreeMap<String, KeyChord> {
    let fixed = [
        ("idle_settler", "Period"),
        ("idle_military", "Comma"),
        ("go_hall", "H"),
        ("jump_alert", "Space"),
        ("chat", "Enter"),
        ("pause", "F3"),
        ("attack_move", "A"),
        ("patrol", "V"),
        ("guard", "B"),
        ("follow", "N"),
        ("stop", "S"),
        ("cancel_build", "Escape"),
    ];
    let mut bindings = BTreeMap::new();
    for (action, key) in fixed {
        bindings.insert(action.to_owned(), plain(key));
    }
    for digit in 0..=9 {
        bindings.insert(format!("group_{digit}"), ctrl(&format!("Key{digit}")));
    }
    for (slot, key) in GRID_KEYS.iter().enumerate() {
        bindings.insert(format!("grid_{slot}"), plain(key));
    }
    bindings
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            bindings: default_bindings(),
        }
    }
}

impl Hotkeys {
    /// Binding currently assigned to `action`, if any.
    pub fn chord_for(&self, action: &str) -> Option<KeyChord> {
        self.bindings.get(action).cloned()
    }

    /// Rebinds `action` to `chord`, rejecting a chord already used by any other action.
    /// On conflict the table is left unchanged and the error names every contradicting
    /// action id and the chord.
    pub fn set(&mut self, action: &str, chord: KeyChord) -> Result<(), String> {
        let conflicts: Vec<&str> = self
            .bindings
            .iter()
            .filter(|(id, existing)| id.as_str() != action && **existing == chord)
            .map(|(id, _)| id.as_str())
            .collect();
        if !conflicts.is_empty() {
            return Err(format!(
                "Hotkey {} is already bound to {}",
                chord.display(),
                conflicts.join(", ")
            ));
        }
        self.bindings.insert(action.to_owned(), chord);
        Ok(())
    }

    /// Restores every default binding.
    pub fn reset_defaults(&mut self) {
        self.bindings = default_bindings();
    }

    /// True when the chord bound to `action` is pressed this frame with exact modifiers.
    pub fn pressed(&self, action: &str) -> bool {
        self.chord_for(action)
            .is_some_and(|chord| chord.is_pressed())
    }

    /// Display string of the chord bound to `action`, for buttons and labels.
    pub fn label(&self, action: &str) -> Option<String> {
        self.chord_for(action).map(|chord| chord.display())
    }
}

/// Default configuration file: `$HOME/.config/hearthfall/hotkeys.toml`, with `.` as the
/// base directory when `HOME` is unset or empty.
pub fn default_path() -> PathBuf {
    let base = match std::env::var_os("HOME") {
        Some(home) if !home.is_empty() => PathBuf::from(home),
        _ => PathBuf::from("."),
    };
    base.join(".config").join("hearthfall").join("hotkeys.toml")
}

/// Loads bindings from `path`. A missing file is created with defaults; any invalid file
/// yields the defaults plus an error string. Never panics.
pub fn load_from(path: &Path) -> (Hotkeys, Option<String>) {
    match fs::read_to_string(path) {
        Ok(text) => match parse_and_merge(&text) {
            Ok(hotkeys) => (hotkeys, None),
            Err(error) => (Hotkeys::default(), Some(error)),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let hotkeys = Hotkeys::default();
            let error = hotkeys.save_to(path).err();
            (hotkeys, error)
        }
        Err(error) => (
            Hotkeys::default(),
            Some(format!("failed to read {}: {error}", path.display())),
        ),
    }
}

/// Loads bindings from [`default_path`].
pub fn load() -> (Hotkeys, Option<String>) {
    Hotkeys::load_from(&default_path())
}

impl Hotkeys {
    /// Loads bindings from [`default_path`] (same as the free [`load`] function).
    pub fn load() -> (Hotkeys, Option<String>) {
        load()
    }

    /// Loads bindings from `path` (same as the free [`load_from`] function).
    pub fn load_from(path: &Path) -> (Hotkeys, Option<String>) {
        load_from(path)
    }

    /// Writes bindings as TOML to `path`, creating parent directories as needed.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
        }
        let text =
            toml::to_string(self).map_err(|error| format!("failed to encode bindings: {error}"))?;
        fs::write(path, text)
            .map_err(|error| format!("failed to write {}: {error}", path.display()))
    }

    /// Saves bindings to [`default_path`].
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&default_path())
    }
}

fn parse_and_merge(text: &str) -> Result<Hotkeys, String> {
    let mut hotkeys: Hotkeys =
        toml::from_str(text).map_err(|error| format!("invalid hotkeys file: {error}"))?;
    for (action, chord) in &hotkeys.bindings {
        if keycode_from_name(&chord.key).is_none() {
            return Err(format!("unknown key '{}' for action '{action}'", chord.key));
        }
    }
    for (action, chord) in default_bindings() {
        hotkeys.bindings.entry(action).or_insert(chord);
    }
    Ok(hotkeys)
}

impl KeyChord {
    /// Human-readable chord such as `"Ctrl+Q"`, `"A"`, `"Space"` or `"."`.
    pub fn display(&self) -> String {
        let mut out = String::new();
        if self.ctrl {
            out.push_str("Ctrl+");
        }
        if self.shift {
            out.push_str("Shift+");
        }
        if self.alt {
            out.push_str("Alt+");
        }
        out.push_str(&key_display(&self.key));
        out
    }

    /// Builds a chord from a macroquad key plus modifier state; `None` for modifier
    /// keys and keys outside the bindable set.
    pub fn from_keycode(key: KeyCode, ctrl: bool, shift: bool, alt: bool) -> Option<KeyChord> {
        Some(KeyChord {
            key: canonical_name(key)?.to_owned(),
            ctrl,
            shift,
            alt,
        })
    }

    /// Macroquad key for this chord's key name, accepting `.`, `,` and `BackQuote` as
    /// aliases for `Period`, `Comma` and `GraveAccent`.
    pub fn to_keycode(&self) -> Option<KeyCode> {
        keycode_from_name(&self.key)
    }

    /// True when the key was pressed this frame and the held modifiers match exactly.
    pub fn is_pressed(&self) -> bool {
        let Some(key) = self.to_keycode() else {
            return false;
        };
        if !is_key_pressed(key) {
            return false;
        }
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
        ctrl == self.ctrl && shift == self.shift && alt == self.alt
    }
}

fn key_display(key: &str) -> String {
    match key {
        "Period" | "." => ".".to_owned(),
        "Comma" | "," => ",".to_owned(),
        other => match other.strip_prefix("Key") {
            Some(digit) if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                digit.to_owned()
            }
            _ => other.to_owned(),
        },
    }
}

/// Generates both directions of the bindable-key table so they can never drift apart.
/// `GraveAccent` is macroquad's variant for the backquote key; `"BackQuote"` is accepted
/// as an input alias in [`keycode_from_name`].
macro_rules! key_table {
    ($($name:literal => $variant:ident),* $(,)?) => {
        fn canonical_name(key: KeyCode) -> Option<&'static str> {
            match key {
                $(KeyCode::$variant => Some($name),)*
                _ => None,
            }
        }

        fn keycode_from_name(name: &str) -> Option<KeyCode> {
            match name {
                "." => Some(KeyCode::Period),
                "," => Some(KeyCode::Comma),
                "BackQuote" | "`" => Some(KeyCode::GraveAccent),
                $($name => Some(KeyCode::$variant),)*
                _ => None,
            }
        }
    };
}

key_table! {
    "A" => A, "B" => B, "C" => C, "D" => D, "E" => E, "F" => F, "G" => G, "H" => H,
    "I" => I, "J" => J, "K" => K, "L" => L, "M" => M, "N" => N, "O" => O, "P" => P,
    "Q" => Q, "R" => R, "S" => S, "T" => T, "U" => U, "V" => V, "W" => W, "X" => X,
    "Y" => Y, "Z" => Z,
    "Key0" => Key0, "Key1" => Key1, "Key2" => Key2, "Key3" => Key3, "Key4" => Key4,
    "Key5" => Key5, "Key6" => Key6, "Key7" => Key7, "Key8" => Key8, "Key9" => Key9,
    "Period" => Period, "Comma" => Comma, "Space" => Space, "Enter" => Enter,
    "Escape" => Escape, "F1" => F1, "F2" => F2, "F3" => F3, "F4" => F4, "F5" => F5,
    "F6" => F6, "F7" => F7, "F8" => F8, "F9" => F9, "F10" => F10, "F11" => F11,
    "F12" => F12, "Tab" => Tab, "Backspace" => Backspace, "Slash" => Slash,
    "Semicolon" => Semicolon, "Apostrophe" => Apostrophe, "LeftBracket" => LeftBracket,
    "RightBracket" => RightBracket, "Minus" => Minus, "Equal" => Equal,
    "GraveAccent" => GraveAccent, "KpEnter" => KpEnter,
}
