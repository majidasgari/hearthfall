//! Helpers for the client binary frame loop: settings sync, music and screenshot exit.

use hf_client::app::App;
use hf_client::audio::Audio;
use hf_client::frontend::Frontend;
use hf_client::settings::Settings;
use macroquad::prelude::*;

/// Keeps audio volumes, fullscreen and app settings in sync with the frontend.
pub struct SettingsSync {
    applied: Settings,
    fullscreen: bool,
}

impl SettingsSync {
    /// Applies the initial frontend settings to audio and window mode.
    pub fn new(settings: &Settings, audio: &mut Audio) -> Self {
        audio.set_volumes(
            settings.master_volume_permille,
            settings.music_volume_permille,
            settings.sfx_volume_permille,
        );
        if settings.fullscreen {
            set_fullscreen(true);
        }
        SettingsSync {
            applied: settings.clone(),
            fullscreen: settings.fullscreen,
        }
    }

    /// Pushes changed frontend settings to audio, the window and the active app.
    pub fn update(&mut self, frontend: &Frontend, audio: &mut Audio, app: Option<&mut App>) {
        if frontend.settings != self.applied {
            self.applied = frontend.settings.clone();
            audio.set_volumes(
                self.applied.master_volume_permille,
                self.applied.music_volume_permille,
                self.applied.sfx_volume_permille,
            );
            if self.applied.fullscreen != self.fullscreen {
                self.fullscreen = self.applied.fullscreen;
                set_fullscreen(self.fullscreen);
            }
        }
        if let Some(active) = app {
            active.settings = self.applied.clone();
            active.hotkeys = self.applied.hotkeys.clone();
        }
    }
}

/// Plays the menu ambient loop outside matches and stops music in a match/flow.
pub fn update_music(audio: &mut Audio, assets_dir: &str, in_match: bool) {
    if in_match {
        if audio.music_playing() {
            audio.stop_music();
        }
    } else {
        audio.play_music(assets_dir, "ambient");
    }
}

/// Draws the FPS counter in the bottom-right corner when enabled.
pub fn draw_fps(show: bool, vp: (f32, f32)) {
    if show {
        let label = format!("{:.0} FPS", get_fps());
        draw_text(&label, vp.0 - 96.0, vp.1 - 12.0, 18.0, WHITE);
    }
}

/// Exports the scheduled screenshot and exits once `frame + 1 >= frames`.
pub fn maybe_screenshot(path: Option<&str>, frame: u32, frames: u32, app: Option<&App>) -> bool {
    let Some(path) = path else {
        return false;
    };
    if frame + 1 < frames.max(1) {
        return false;
    }
    let image = get_screen_data();
    image.export_png(path);
    println!(
        "screenshot written: {} ({}x{})",
        path, image.width, image.height
    );
    if let Some(line) = app.and_then(|active| active.summary()) {
        println!("{line}");
    }
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(0);
}
