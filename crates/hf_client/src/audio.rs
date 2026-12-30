//! Sound loading and event-to-sound playback with a per-name throttle.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use hf_sim::{ProjectileKind, SimEvent};
use macroquad::audio::{
    PlaySoundParams, Sound, load_sound, load_sound_from_bytes, play_sound, set_sound_volume,
    stop_sound,
};
use macroquad::prelude::get_time;

/// Every sound loaded from `<assets_dir>/sounds/<name>.wav`, in file order.
pub const SOUND_NAMES: [&str; 24] = [
    "click",
    "select",
    "command_ack",
    "build_place",
    "build_done",
    "train_done",
    "attack_sword",
    "attack_arrow",
    "attack_siege",
    "hit_melee",
    "hit_building",
    "unit_die",
    "building_collapse",
    "gather_food",
    "gather_wood",
    "gather_gold",
    "gather_stone",
    "drop_off",
    "research_done",
    "era_up",
    "bell",
    "alert_attack",
    "convert",
    "fanfare",
];

/// Minimum time between two plays of the same sound, in seconds.
const THROTTLE_SECONDS: f64 = 0.080;
/// Volume passed to `play_sound`; each WAV already carries its own level.
const VOLUME: f32 = 1.0;

/// Loaded sound handles (a missing file is stored as `None` and plays silently).
pub struct Sounds {
    sounds: BTreeMap<&'static str, Option<Sound>>,
    /// Time of the last actual playback of each name, in seconds since startup.
    last_played: RefCell<BTreeMap<&'static str, f64>>,
    /// Current sfx gain (`master * sfx`), applied to every play call.
    gain: Cell<f32>,
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds {
            sounds: BTreeMap::new(),
            last_played: RefCell::new(BTreeMap::new()),
            gain: Cell::new(1.0),
        }
    }
}

/// Loads the 24 game sounds from `<assets_dir>/sounds/<name>.wav`.
///
/// A file that is missing or cannot be decoded becomes `None`, so playback of
/// that name is silently skipped instead of panicking.
pub async fn load_sounds(assets_dir: &str) -> Sounds {
    let mut sounds = BTreeMap::new();
    for name in SOUND_NAMES {
        let path = format!("{assets_dir}/sounds/{name}.wav");
        // `load_sound` is async and fails with an error for missing files.
        sounds.insert(name, load_sound(&path).await.ok());
    }
    Sounds {
        sounds,
        last_played: RefCell::new(BTreeMap::new()),
        gain: Cell::new(1.0),
    }
}

/// True when a sound last played at `last` is due again at `now`.
fn throttle_ready(last: Option<f64>, now: f64) -> bool {
    match last {
        Some(last) => now - last >= THROTTLE_SECONDS,
        None => true,
    }
}

/// True for projectile kinds that sound like an arrow or a bullet.
fn is_arrow_or_bullet(kind: u8) -> bool {
    kind == ProjectileKind::Arrow.code() || kind == ProjectileKind::Bullet.code()
}

/// Maps a simulation event to the sound that represents it.
///
/// `None` is returned for events without a sound of their own; `Attacked` and
/// `Dealt` both map to a sound so melee hits and projectile hits are covered.
pub fn sound_for_event(ev: &SimEvent) -> Option<&'static str> {
    match ev {
        SimEvent::Attacked { .. } => Some("attack_sword"),
        SimEvent::Dealt { .. } => Some("hit_melee"),
        SimEvent::ProjectileFired { kind, .. } => Some(if is_arrow_or_bullet(*kind) {
            "attack_arrow"
        } else {
            "attack_siege"
        }),
        SimEvent::ProjectileHit { kind, .. } => Some(if is_arrow_or_bullet(*kind) {
            "hit_melee"
        } else {
            "hit_building"
        }),
        SimEvent::Died { .. } => Some("unit_die"),
        SimEvent::Built { .. } => Some("build_done"),
        SimEvent::Trained { .. } => Some("train_done"),
        SimEvent::ResearchDone { .. } => Some("research_done"),
        SimEvent::Converted { .. } | SimEvent::Tribute { .. } => None,
        SimEvent::Deposited { .. } => Some("drop_off"),
        SimEvent::Victory { .. } => Some("fanfare"),
        SimEvent::Eliminated { .. }
        | SimEvent::Message { .. }
        | SimEvent::TriggerFired { .. }
        | SimEvent::MoveCamera { .. } => None,
    }
}

impl Sounds {
    /// Plays `name` unless the same name played within the last 80 ms.
    ///
    /// Unknown names and names whose file failed to load are ignored.
    pub fn play(&self, name: &str) {
        let Some((key, entry)) = self.sounds.get_key_value(name) else {
            return;
        };
        let Some(sound) = entry.as_ref() else {
            return;
        };
        let key = *key;
        let now = get_time();
        {
            let mut last_played = self.last_played.borrow_mut();
            if !throttle_ready(last_played.get(key).copied(), now) {
                return;
            }
            last_played.insert(key, now);
        }
        play_sound(
            sound,
            PlaySoundParams {
                looped: false,
                volume: VOLUME * self.gain.get(),
            },
        );
    }

    /// Sets the sfx amplitude multiplier (`0.0..=1.0`); non-finite values clamp to 0.
    pub fn set_gain(&self, gain: f32) {
        let value = if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.gain.set(value);
    }

    /// Current sfx gain.
    pub fn gain(&self) -> f32 {
        self.gain.get()
    }

    /// Maps a simulation event to its sound and plays it if it has one.
    pub fn play_for_event(&self, ev: &SimEvent) {
        if let Some(name) = sound_for_event(ev) {
            self.play(name);
        }
    }
}

/// Master/music/sfx volume settings in permille (`0..=1000`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Volumes {
    pub master: u32,
    pub music: u32,
    pub sfx: u32,
}

impl Volumes {
    fn clamped(master: u32, music: u32, sfx: u32) -> Self {
        Volumes {
            master: master.min(1000),
            music: music.min(1000),
            sfx: sfx.min(1000),
        }
    }

    fn sfx_gain(self) -> f32 {
        self.master as f32 / 1000.0 * (self.sfx as f32 / 1000.0)
    }

    fn music_gain(self) -> f32 {
        self.master as f32 / 1000.0 * (self.music as f32 / 1000.0)
    }
}

/// Sound effects plus one looping music track and their volume hooks (task 22.2).
pub struct Audio {
    sounds: Sounds,
    music: Option<Sound>,
    music_name: Option<String>,
    volumes: Volumes,
}

/// Polls a future that is ready immediately on native targets (`load_sound_from_bytes`).
fn poll_ready<F: Future>(future: F) -> Option<F::Output> {
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    match Pin::new(&mut future).poll(&mut cx) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

impl Audio {
    /// Loads the 24 game sounds and creates an audio state at full volume.
    pub async fn load(assets_dir: &str) -> Self {
        Audio {
            sounds: load_sounds(assets_dir).await,
            music: None,
            music_name: None,
            volumes: Volumes::clamped(1000, 1000, 1000),
        }
    }

    /// Sets master/music/sfx volumes in permille; applies sfx gain immediately and
    /// updates the playing music volume. Returns the resulting effective gains.
    pub fn set_volumes(&mut self, master: u32, music: u32, sfx: u32) {
        self.volumes = Volumes::clamped(master, music, sfx);
        self.sounds.set_gain(self.volumes.sfx_gain());
        if let Some(sound) = &self.music {
            set_sound_volume(sound, self.volumes.music_gain());
        }
    }

    /// Current volume configuration in permille.
    pub fn volumes(&self) -> Volumes {
        self.volumes
    }

    /// Name of the music track currently loaded, if any.
    pub fn music_name(&self) -> Option<&str> {
        self.music_name.as_deref()
    }

    /// True while a music track is loaded and playing.
    pub fn music_playing(&self) -> bool {
        self.music.is_some()
    }

    /// Loads and loops `assets_dir/music/<name>.wav` when the file exists.
    ///
    /// A missing or undecodable file is silently ignored (it stops any previous track).
    /// Calling this with the already playing track is a no-op.
    pub fn play_music(&mut self, assets_dir: &str, name: &str) {
        if self.music.is_some() && self.music_name.as_deref() == Some(name) {
            return;
        }
        self.stop_music();
        let path = format!("{assets_dir}/music/{name}.wav");
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let Some(Ok(sound)) = poll_ready(load_sound_from_bytes(&bytes)) else {
            return;
        };
        play_sound(
            &sound,
            PlaySoundParams {
                looped: true,
                volume: self.volumes.music_gain(),
            },
        );
        self.music = Some(sound);
        self.music_name = Some(name.to_owned());
    }

    /// Stops and unloads the current music track.
    pub fn stop_music(&mut self) {
        if let Some(sound) = self.music.take() {
            stop_sound(&sound);
        }
        self.music_name = None;
    }

    /// Plays a named sfx unless throttled or missing.
    pub fn play(&self, name: &str) {
        self.sounds.play(name);
    }

    /// Maps a simulation event to its sound and plays it.
    pub fn play_for_event(&self, ev: &SimEvent) {
        self.sounds.play_for_event(ev);
    }
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
