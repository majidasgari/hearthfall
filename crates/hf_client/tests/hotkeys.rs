//! Headless tests for the rebindable hotkey table (M19 controls, task 19.3).
//! Everything uses temp directories; nothing depends on `HOME` or a graphics context.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use hf_client::hotkeys::{ACTIONS, Hotkeys, KeyChord, default_path, load_from};
use macroquad::prelude::KeyCode;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "hearthfall_hotkeys_{tag}_{}_{id}",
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

/// Every action id the parent client looks up, written out independently of `ACTIONS`.
fn expected_action_ids() -> Vec<String> {
    let mut ids: Vec<String> = [
        "idle_settler",
        "idle_military",
        "go_hall",
        "jump_alert",
        "chat",
        "pause",
        "attack_move",
        "patrol",
        "guard",
        "follow",
        "stop",
        "cancel_build",
    ]
    .iter()
    .map(|id| (*id).to_owned())
    .collect();
    for digit in 0..=9 {
        ids.push(format!("group_{digit}"));
    }
    for slot in 0..16 {
        ids.push(format!("grid_{slot}"));
    }
    ids
}

#[test]
fn default_table_covers_every_action_id() {
    let ids = expected_action_ids();
    let action_ids: Vec<&str> = ACTIONS.iter().map(|(id, _)| *id).collect();
    assert_eq!(ACTIONS.len(), ids.len());
    assert_eq!(ACTIONS.len(), 38);
    for id in &ids {
        assert!(action_ids.contains(&id.as_str()), "ACTIONS lacks {id}");
        assert_eq!(
            action_ids.iter().filter(|other| **other == id).count(),
            1,
            "duplicate ACTIONS id {id}"
        );
    }
    for (id, label) in ACTIONS {
        assert!(!label.is_empty(), "empty label for {id}");
    }

    let hotkeys = Hotkeys::default();
    assert_eq!(hotkeys.bindings.len(), ids.len());
    for id in &ids {
        assert!(hotkeys.chord_for(id).is_some(), "default lacks {id}");
        assert!(hotkeys.label(id).is_some(), "default label lacks {id}");
    }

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
    for (id, key) in fixed {
        assert_eq!(hotkeys.chord_for(id), Some(plain(key)), "default {id}");
    }
    for digit in 0..=9 {
        assert_eq!(
            hotkeys.chord_for(&format!("group_{digit}")),
            Some(ctrl(&format!("Key{digit}"))),
            "default group_{digit}"
        );
    }
    let grid = [
        "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "A", "S", "D", "F", "G", "H",
    ];
    for (slot, key) in grid.iter().enumerate() {
        assert_eq!(
            hotkeys.chord_for(&format!("grid_{slot}")),
            Some(plain(key)),
            "default grid_{slot}"
        );
    }
}

#[test]
fn chord_for_set_and_display() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(hotkeys.chord_for("no_such_action"), None);
    assert_eq!(hotkeys.label("no_such_action"), None);
    assert_eq!(hotkeys.label("stop").as_deref(), Some("S"));
    assert_eq!(hotkeys.label("group_0").as_deref(), Some("Ctrl+0"));
    assert_eq!(hotkeys.label("idle_settler").as_deref(), Some("."));
    assert_eq!(hotkeys.label("idle_military").as_deref(), Some(","));
    assert_eq!(hotkeys.label("jump_alert").as_deref(), Some("Space"));

    let chord = KeyChord::from_keycode(KeyCode::Z, true, true, false).unwrap();
    assert_eq!(chord.key, "Z");
    hotkeys.set("patrol", chord.clone()).unwrap();
    assert_eq!(hotkeys.chord_for("patrol"), Some(chord.clone()));
    assert_eq!(hotkeys.label("patrol").as_deref(), Some("Ctrl+Shift+Z"));

    let all_mods = KeyChord {
        key: "Key9".to_owned(),
        ctrl: true,
        shift: true,
        alt: true,
    };
    assert_eq!(all_mods.display(), "Ctrl+Shift+Alt+9");
    assert_eq!(plain("Period").display(), ".");
    assert_eq!(plain("Comma").display(), ",");
    assert_eq!(plain("Space").display(), "Space");
    assert_eq!(
        KeyChord::from_keycode(KeyCode::F3, false, false, false)
            .unwrap()
            .display(),
        "F3"
    );
    let alt_f3 = KeyChord::from_keycode(KeyCode::F3, false, false, true).unwrap();
    assert_eq!(alt_f3.display(), "Alt+F3");

    assert_eq!(chord.to_keycode(), Some(KeyCode::Z));
    assert_eq!(plain(".").to_keycode(), Some(KeyCode::Period));
    assert_eq!(plain(",").to_keycode(), Some(KeyCode::Comma));
    assert_eq!(
        KeyChord {
            key: "BackQuote".to_owned(),
            ..plain("x")
        }
        .to_keycode(),
        Some(KeyCode::GraveAccent)
    );
    assert_eq!(plain("NotAKey").to_keycode(), None);
    assert_eq!(
        KeyChord::from_keycode(KeyCode::LeftControl, true, false, false),
        None
    );
    assert_eq!(
        KeyChord::from_keycode(KeyCode::LeftShift, false, true, false),
        None
    );
    assert_eq!(
        KeyChord::from_keycode(KeyCode::LeftAlt, false, false, true),
        None
    );
    assert_eq!(
        KeyChord::from_keycode(KeyCode::Insert, false, false, false),
        None
    );
    assert_eq!(
        KeyChord::from_keycode(KeyCode::GraveAccent, false, false, false)
            .unwrap()
            .key,
        "GraveAccent"
    );
    assert_eq!(
        KeyChord::from_keycode(KeyCode::KpEnter, false, false, false)
            .unwrap()
            .key,
        "KpEnter"
    );
}

#[test]
fn save_and_load_round_trip() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path("nested/hotkeys.toml");

    let mut hotkeys = Hotkeys::default();
    hotkeys
        .set(
            "patrol",
            KeyChord::from_keycode(KeyCode::Z, true, true, false).unwrap(),
        )
        .unwrap();
    hotkeys
        .set(
            "follow",
            KeyChord::from_keycode(KeyCode::F5, false, false, true).unwrap(),
        )
        .unwrap();
    hotkeys.save_to(&path).unwrap();
    assert!(path.exists());

    let (loaded, error) = load_from(&path);
    assert_eq!(error, None);
    assert_eq!(loaded, hotkeys);
    assert_eq!(loaded.label("patrol").as_deref(), Some("Ctrl+Shift+Z"));
    assert_eq!(loaded.label("follow").as_deref(), Some("Alt+F5"));
    assert_eq!(loaded.chord_for("stop"), Some(plain("S")));
}

#[test]
fn missing_file_is_created_with_defaults() {
    let dir = TempDir::new("missing");
    let path = dir.path("deep/config/hotkeys.toml");
    assert!(!path.exists());

    let (loaded, error) = load_from(&path);
    assert_eq!(error, None);
    assert_eq!(loaded, Hotkeys::default());
    assert!(path.exists(), "load_from must create defaults on disk");

    let (again, error) = load_from(&path);
    assert_eq!(error, None);
    assert_eq!(again, Hotkeys::default());
}

#[test]
fn bad_file_falls_back_to_defaults() {
    let dir = TempDir::new("bad");

    let garbage = dir.path("garbage.toml");
    fs::write(&garbage, "bindings = [[[ not toml").unwrap();
    let (loaded, error) = load_from(&garbage);
    assert_eq!(loaded, Hotkeys::default());
    let error = error.expect("invalid TOML must report an error");
    assert!(!error.is_empty());

    let wrong_shape = dir.path("wrong_shape.toml");
    fs::write(&wrong_shape, "bindings = 5\n").unwrap();
    let (loaded, error) = load_from(&wrong_shape);
    assert_eq!(loaded, Hotkeys::default());
    assert!(error.is_some(), "wrong structure must report an error");

    let unknown_key = dir.path("unknown_key.toml");
    fs::write(
        &unknown_key,
        "[bindings.patrol]\nkey = \"NotAKey\"\nctrl = false\n",
    )
    .unwrap();
    let (loaded, error) = load_from(&unknown_key);
    assert!(error.is_some(), "unknown key name must report an error");
    assert_eq!(loaded, Hotkeys::default());
    assert_eq!(loaded.chord_for("patrol"), Some(plain("V")));
}

#[test]
fn partial_file_merges_missing_actions() {
    let dir = TempDir::new("partial");
    let path = dir.path("hotkeys.toml");
    fs::write(&path, "[bindings.patrol]\nkey = \"Z\"\nctrl = true\n").unwrap();

    let (loaded, error) = load_from(&path);
    assert_eq!(error, None);
    assert_eq!(loaded.chord_for("patrol"), Some(ctrl("Z")));
    assert_eq!(loaded.chord_for("follow"), Some(plain("N")));
    assert_eq!(loaded.chord_for("group_0"), Some(ctrl("Key0")));
    assert_eq!(loaded.chord_for("grid_15"), Some(plain("H")));
    assert_eq!(loaded.chord_for("cancel_build"), Some(plain("Escape")));
    assert_eq!(loaded.bindings.len(), ACTIONS.len());
}

#[test]
fn duplicate_rejection_names_conflict_and_keeps_bindings() {
    let mut hotkeys = Hotkeys::default();
    let before = hotkeys.clone();

    // "S" is intentionally shared by "stop" and "grid_11" in the defaults; the error
    // must name both conflicting action ids and the chord.
    let stop_chord = hotkeys.chord_for("stop").unwrap();
    let error = hotkeys.set("patrol", stop_chord).unwrap_err();
    assert!(error.contains("stop"), "error should name stop: {error}");
    assert!(
        error.contains("grid_11"),
        "error should name grid_11: {error}"
    );
    assert!(error.contains('S'), "error should name the chord: {error}");
    assert_eq!(hotkeys, before, "failed set must not change bindings");

    // A plain single conflict names its action id.
    let follow_chord = hotkeys.chord_for("follow").unwrap();
    let error = hotkeys.set("patrol", follow_chord).unwrap_err();
    assert!(
        error.contains("follow"),
        "error should name follow: {error}"
    );
    assert!(error.contains('N'), "error should name the chord: {error}");
    assert_eq!(hotkeys, before);

    // Rebinding an action to its own current chord is not a conflict.
    let patrol_chord = hotkeys.chord_for("patrol").unwrap();
    assert_eq!(hotkeys.set("patrol", patrol_chord), Ok(()));
    assert_eq!(hotkeys, before);

    // A rejected new action is not inserted.
    let error = hotkeys.set("new_action", hotkeys.chord_for("stop").unwrap());
    assert!(error.unwrap_err().contains("stop"));
    assert!(!hotkeys.bindings.contains_key("new_action"));

    // A fresh chord can be bound to one action, then conflicts for the next.
    let fresh = KeyChord::from_keycode(KeyCode::Z, true, false, false).unwrap();
    hotkeys.set("patrol", fresh.clone()).unwrap();
    let error = hotkeys.set("follow", fresh).unwrap_err();
    assert!(
        error.contains("patrol"),
        "error should name patrol: {error}"
    );
    assert_eq!(hotkeys.chord_for("follow"), Some(plain("N")));
}

#[test]
fn reset_defaults_restores_table() {
    let mut hotkeys = Hotkeys::default();
    let patrol = KeyChord::from_keycode(KeyCode::Z, true, false, false).unwrap();
    hotkeys.set("patrol", patrol).unwrap();
    let follow = KeyChord::from_keycode(KeyCode::Z, false, false, false).unwrap();
    hotkeys.set("follow", follow).unwrap();
    let go_hall = KeyChord::from_keycode(KeyCode::X, true, false, false).unwrap();
    hotkeys.set("go_hall", go_hall).unwrap();
    assert_ne!(hotkeys, Hotkeys::default());

    hotkeys.reset_defaults();
    assert_eq!(hotkeys, Hotkeys::default());
    assert_eq!(hotkeys.chord_for("patrol"), Some(plain("V")));
    assert_eq!(hotkeys.chord_for("go_hall"), Some(plain("H")));
    assert_eq!(hotkeys.chord_for("follow"), Some(plain("N")));
}

#[test]
fn default_path_points_into_config_dir() {
    let path = default_path();
    assert!(
        path.ends_with(".config/hearthfall/hotkeys.toml"),
        "{path:?}"
    );
}
