use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_sim::SimEvent;

use super::{SOUND_NAMES, Volumes, sound_for_event, throttle_ready};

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
fn volumes_scale_sfx_and_music_and_clamp_to_1000() {
    let full = Volumes::clamped(1000, 1000, 1000);
    assert_eq!((full.sfx_gain(), full.music_gain()), (1.0, 1.0));
    let half = Volumes::clamped(1000, 500, 250);
    assert!((half.sfx_gain() - 0.25).abs() < 1e-6);
    assert!((half.music_gain() - 0.5).abs() < 1e-6);
    let master_half = Volumes::clamped(500, 1000, 1000);
    assert!((master_half.sfx_gain() - 0.5).abs() < 1e-6);
    assert!((master_half.music_gain() - 0.5).abs() < 1e-6);
    let over = Volumes::clamped(5000, 5000, 5000);
    assert_eq!(
        over,
        Volumes {
            master: 1000,
            music: 1000,
            sfx: 1000
        }
    );
}

#[test]
fn throttle_allows_one_play_per_80_ms() {
    assert!(throttle_ready(None, 0.0));
    assert!(throttle_ready(None, 3.5));
    assert!(!throttle_ready(Some(10.0), 10.0));
    assert!(!throttle_ready(Some(10.0), 10.079));
    assert!(throttle_ready(Some(10.0), 10.081));
}

#[test]
fn audio_missing_music_file_is_not_an_error() {
    let mut audio = super::Audio {
        sounds: super::Sounds::default(),
        music: None,
        music_name: None,
        volumes: super::Volumes::default(),
    };
    audio.play_music("/no/such/hearthfall/assets", "ambient");
    assert!(!audio.music_playing());
    assert_eq!(audio.music_name(), None);
    audio.set_volumes(500, 400, 300);
    assert_eq!(
        audio.volumes(),
        super::Volumes {
            master: 500,
            music: 400,
            sfx: 300
        }
    );
    assert!((audio.sounds.gain() - 0.15).abs() < 1e-6);
    audio.stop_music();
}
