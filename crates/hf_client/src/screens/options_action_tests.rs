//! Headless tests for Options page actions, audio sliders and persistence (task 22.1).

use super::panel::PAGES;
use super::*;
use crate::hotkeys::{ACTIONS, Hotkeys, KeyChord};
use crate::settings::Settings;
use macroquad::prelude::KeyCode;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const VP: (f32, f32) = (1280.0, 720.0);

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "hearthfall_options_{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn state(settings: Settings) -> OptionsState {
    OptionsState {
        settings,
        page: OptionsPage::Video,
        capture: None,
        scroll: 0.0,
        error: None,
        status: None,
        dragging: None,
        save_path: None,
    }
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0)
}

fn rects_at(scale: u32, page: OptionsPage) -> (Settings, OptionsRects) {
    let settings = Settings {
        ui_scale_permille: scale,
        ..Settings::default()
    };
    let rects = options_rects(VP, &settings, page, 0.0);
    (settings, rects)
}

#[test]
fn tabs_and_page_controls_resolve_to_actions() {
    let (_, video) = rects_at(1000, OptionsPage::Video);
    for (index, tab) in video.tabs.iter().enumerate() {
        assert_eq!(
            options_actions(&video, center(*tab)),
            Some(OptionAction::ShowPage(PAGES[index]))
        );
    }
    assert_eq!(
        options_actions(&video, center(video.video_rows[0])),
        Some(OptionAction::ToggleFullscreen)
    );
    assert_eq!(
        options_actions(&video, center(video.scale_down)),
        Some(OptionAction::UiScaleDown)
    );
    assert_eq!(
        options_actions(&video, center(video.scale_up)),
        Some(OptionAction::UiScaleUp)
    );
    assert_eq!(
        options_actions(&video, center(video.video_rows[2])),
        Some(OptionAction::ToggleFps)
    );
    assert_eq!(
        options_actions(&video, center(video.save)),
        Some(OptionAction::Save)
    );
    assert_eq!(
        options_actions(&video, center(video.back)),
        Some(OptionAction::Back)
    );
    assert_eq!(options_actions(&video, (640.0, 400.0)), None);

    let (_, gameplay) = rects_at(1000, OptionsPage::Gameplay);
    assert_eq!(
        options_actions(&gameplay, center(gameplay.gameplay_rows[0])),
        Some(OptionAction::ToggleColourBlind)
    );
    assert_eq!(
        options_actions(&gameplay, center(gameplay.gameplay_rows[1])),
        Some(OptionAction::ToggleEdgeScroll)
    );
}

#[test]
fn video_and_gameplay_actions_mutate_and_clamp() {
    let mut st = state(Settings::default());
    assert_eq!(
        apply_option(&mut st, OptionAction::ToggleFullscreen),
        OptionsAction::None
    );
    assert!(st.settings.fullscreen);
    apply_option(&mut st, OptionAction::ToggleFps);
    assert!(st.settings.show_fps);
    apply_option(&mut st, OptionAction::UiScaleDown);
    assert_eq!(st.settings.ui_scale_permille, 975);
    for _ in 0..20 {
        apply_option(&mut st, OptionAction::UiScaleDown);
    }
    assert_eq!(st.settings.ui_scale_permille, 750);
    for _ in 0..40 {
        apply_option(&mut st, OptionAction::UiScaleUp);
    }
    assert_eq!(st.settings.ui_scale_permille, 1500);
    apply_option(&mut st, OptionAction::ToggleColourBlind);
    assert!(st.settings.colour_blind_palette);
    apply_option(&mut st, OptionAction::ToggleEdgeScroll);
    assert!(!st.settings.edge_scroll);
    apply_option(&mut st, OptionAction::ShowPage(OptionsPage::Audio));
    assert_eq!(st.page, OptionsPage::Audio);
    assert_eq!(st.settings.ui_scale_permille, 1500);
}

#[test]
fn audio_sliders_map_pointer_x_to_permille() {
    let (settings, rects) = rects_at(1000, OptionsPage::Audio);
    let (hit, track) = rects.sliders[0];
    let y = track.1 + track.3 / 2.0;
    assert_eq!(
        options_actions(&rects, (track.0 + track.2 * 0.5, y)),
        Some(OptionAction::SetVolume(Volume::Master, 500))
    );
    assert_eq!(
        options_actions(&rects, (hit.0 + 1.0, y)),
        Some(OptionAction::SetVolume(Volume::Master, 0))
    );
    assert_eq!(
        options_actions(&rects, (track.0 + track.2, y)),
        Some(OptionAction::SetVolume(Volume::Master, 1000))
    );
    assert_eq!(volume_at(track, track.0 - 50.0), 0);
    assert_eq!(volume_at(track, track.0 + track.2 + 50.0), 1000);

    let (_, music) = rects.sliders[1];
    let p = (music.0 + music.2 * 0.25, music.1 + music.3 / 2.0);
    match options_actions(&rects, p) {
        Some(OptionAction::SetVolume(Volume::Music, v)) => {
            assert!((v as i32 - 250).abs() <= 1, "{v}");
        }
        other => panic!("expected music volume, got {other:?}"),
    }
    let (_, sfx) = rects.sliders[2];
    let p = (sfx.0 + sfx.2 * 0.75, sfx.1 + sfx.3 / 2.0);
    match options_actions(&rects, p) {
        Some(OptionAction::SetVolume(Volume::Sfx, v)) => {
            assert!((v as i32 - 750).abs() <= 1, "{v}");
        }
        other => panic!("expected sfx volume, got {other:?}"),
    }
    // The label area left of a track is not a slider hit.
    let label = (rects.audio_rows[0].0 + 5.0, rects.audio_rows[0].1 + 5.0);
    assert_eq!(options_actions(&rects, label), None);

    let mut st = state(settings);
    apply_option(&mut st, OptionAction::SetVolume(Volume::Music, 123));
    assert_eq!(st.settings.music_volume_permille, 123);
    assert_eq!(st.settings.master_volume_permille, 800);
    assert_eq!(st.settings.sfx_volume_permille, 800);
    apply_option(&mut st, OptionAction::SetVolume(Volume::Master, 5000));
    assert_eq!(st.settings.master_volume_permille, 1000);
}

#[test]
fn hotkey_capture_reset_and_save_persist_settings() {
    let dir = TempDir::new("persist");
    let path = dir.0.join("nested/settings.toml");
    let mut st = state(Settings::default());
    st.save_path = Some(path.clone());
    st.page = OptionsPage::Hotkeys;
    let rects = options_rects(VP, &st.settings, OptionsPage::Hotkeys, 0.0);
    let patrol_index = ACTIONS
        .iter()
        .position(|(id, _)| *id == "patrol")
        .expect("patrol action");
    let row = rects
        .hotkeys
        .iter()
        .find(|(index, _)| *index == patrol_index)
        .expect("patrol row visible")
        .1;
    let action = options_actions(&rects, center(row));
    assert_eq!(action, Some(OptionAction::Capture(patrol_index)));
    apply_option(&mut st, action.unwrap());
    assert_eq!(st.capture.as_deref(), Some("patrol"));
    // A second row click does not replace a pending capture.
    apply_option(&mut st, OptionAction::Capture(0));
    assert_eq!(st.capture.as_deref(), Some("patrol"));

    // Rebinding through Hotkeys::set + persist (what handle_capture_keys does).
    let chord = KeyChord::from_keycode(KeyCode::Z, true, false, false).unwrap();
    st.capture = None;
    st.settings.hotkeys.set("patrol", chord).unwrap();
    st.persist();
    assert_eq!(st.error, None);
    let (loaded, error) = Settings::load_from(&path);
    assert_eq!(error, None);
    assert_eq!(loaded.hotkeys.label("patrol").as_deref(), Some("Ctrl+Z"));

    // Save persists non-hotkey changes too and returns Save.
    st.settings.fullscreen = true;
    assert_eq!(
        apply_option(&mut st, OptionAction::Save),
        OptionsAction::Save
    );
    let (loaded, _) = Settings::load_from(&path);
    assert!(loaded.fullscreen);
    assert_eq!(loaded.hotkeys.label("patrol").as_deref(), Some("Ctrl+Z"));

    // ResetHotkeys restores defaults and writes the file.
    assert_eq!(
        apply_option(&mut st, OptionAction::ResetHotkeys),
        OptionsAction::None
    );
    assert_eq!(st.settings.hotkeys, Hotkeys::default());
    let (loaded, _) = Settings::load_from(&path);
    assert_eq!(loaded.hotkeys, Hotkeys::default());
    assert!(st.status.is_some());
    assert_eq!(
        apply_option(&mut st, OptionAction::Back),
        OptionsAction::Back
    );
    assert_eq!(st.capture, None);
}

#[test]
fn save_failure_is_reported_in_error() {
    let dir = TempDir::new("savefail");
    let mut st = state(Settings::default());
    st.save_path = Some(dir.0.clone());
    assert_eq!(
        apply_option(&mut st, OptionAction::Save),
        OptionsAction::Save
    );
    assert!(st.error.is_some(), "write failure must be reported");
    assert!(st.status.is_none());
}
