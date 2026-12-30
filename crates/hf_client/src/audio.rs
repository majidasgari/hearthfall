//! Sound loading and event-to-sound playback with a per-name throttle.

use std::cell::RefCell;
use std::collections::BTreeMap;

use hf_sim::{ProjectileKind, SimEvent};
use macroquad::audio::{PlaySoundParams, Sound, load_sound, play_sound};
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
#[derive(Default)]
pub struct Sounds {
    sounds: BTreeMap<&'static str, Option<Sound>>,
    /// Time of the last actual playback of each name, in seconds since startup.
    last_played: RefCell<BTreeMap<&'static str, f64>>,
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
                volume: VOLUME,
            },
        );
    }

    /// Maps a simulation event to its sound and plays it if it has one.
    pub fn play_for_event(&self, ev: &SimEvent) {
        if let Some(name) = sound_for_event(ev) {
            self.play(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{DefId, EntityId, PlayerId, Pos};
    use hf_sim::SimEvent;

    use super::{SOUND_NAMES, sound_for_event, throttle_ready};

    #[test]
    fn loads_exactly_the_24_spec_sounds() {
        let expected = [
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
        assert_eq!(SOUND_NAMES.len(), 24);
        assert_eq!(expected.len(), SOUND_NAMES.len());
        for name in expected {
            assert!(SOUND_NAMES.contains(&name), "missing sound name {name}");
        }
    }

    #[test]
    fn events_map_to_their_sounds() {
        let target = EntityId {
            index: 1,
            generation: 0,
        };
        let by = EntityId {
            index: 2,
            generation: 0,
        };
        let pos = Pos::new(1_000, 2_000);
        let projectile_fired = |kind: u8| SimEvent::ProjectileFired {
            from: pos,
            to: pos,
            kind,
        };
        let projectile_hit = |kind: u8| SimEvent::ProjectileHit { to: pos, kind };
        let cases = [
            (SimEvent::Attacked { target, by }, "attack_sword"),
            (
                SimEvent::Dealt {
                    target,
                    amount: 5,
                    by: PlayerId(0),
                },
                "hit_melee",
            ),
            (projectile_fired(0), "attack_arrow"),
            (projectile_fired(3), "attack_arrow"),
            (projectile_fired(1), "attack_siege"),
            (projectile_fired(2), "attack_siege"),
            (projectile_fired(4), "attack_siege"),
            (projectile_fired(5), "attack_siege"),
            (projectile_fired(6), "attack_siege"),
            (projectile_hit(0), "hit_melee"),
            (projectile_hit(3), "hit_melee"),
            (projectile_hit(1), "hit_building"),
            (projectile_hit(2), "hit_building"),
            (projectile_hit(4), "hit_building"),
            (projectile_hit(5), "hit_building"),
            (projectile_hit(6), "hit_building"),
            (SimEvent::Died { id: target }, "unit_die"),
            (SimEvent::Built { id: target }, "build_done"),
            (
                SimEvent::Trained {
                    player: PlayerId(0),
                    def: DefId(1),
                },
                "train_done",
            ),
            (
                SimEvent::ResearchDone {
                    player: PlayerId(0),
                    def: DefId(1),
                },
                "research_done",
            ),
        ];
        for (event, expected) in cases {
            assert_eq!(sound_for_event(&event), Some(expected), "{event:?}");
        }
    }

    #[test]
    fn throttle_allows_one_play_per_80_ms() {
        assert!(throttle_ready(None, 0.0));
        assert!(throttle_ready(None, 3.5));
        assert!(!throttle_ready(Some(10.0), 10.0));
        assert!(!throttle_ready(Some(10.0), 10.079));
        assert!(throttle_ready(Some(10.0), 10.081));
    }
}
