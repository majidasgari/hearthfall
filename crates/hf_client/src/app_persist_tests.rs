//! Tests for replay metadata, save seeding and replay recording integrity.

use hf_ai::Game;
use hf_core::consts::TURN_TICKS;
use hf_core::{PlayerId, Pos};
use hf_net::LocalSession;
use hf_net::replay::build_world;
use hf_net::save::{SAVE_VERSION, SaveFile, read_save};
use hf_sim::{Command, GameState, MatchSettings, VictoryCondition};

use super::ReplayMeta;
use crate::app::{App, Demo};

#[test]
fn demo_metadata_uses_real_seed_and_save_keeps_it() {
    let match_app = App::new(Demo::Match);
    assert_eq!(match_app.replay_meta.seed, 7);
    assert!(!match_app.replay_meta.can_record);

    let battle = App::new(Demo::Battle);
    assert_eq!(battle.replay_meta.seed, 29);
    assert!(!battle.replay_meta.can_record);

    let saves_existed = std::path::Path::new("saves").exists();
    let mut app = App::new(Demo::Match);
    let path = app.save_game().expect("save_game writes");
    let save = read_save(&path).expect("save reads back");
    assert_eq!(save.seed, 7);
    let _ = std::fs::remove_file(&path);
    if !saves_existed {
        let _ = std::fs::remove_dir("saves");
    }
}

#[test]
fn resumed_save_is_not_recordable_and_writes_no_replay() {
    let mut world = build_world(&MatchSettings::default(), 5, &[]);
    world.state = GameState::Ended {
        winner: None,
        condition: VictoryCondition::Conquest,
    };
    let save = SaveFile {
        version: SAVE_VERSION,
        settings: world.settings.clone(),
        seed: 5,
        data_hash: 0,
        saved_at_tick: world.tick,
        world,
    };
    let mut app = App::from_save(save, 0);
    assert_eq!(app.replay_meta.seed, 5);
    assert!(!app.replay_meta.can_record);
    let tick_before = app.session.as_ref().expect("session").world().tick;
    let mut events = Vec::new();
    assert!(app.update_replay_recording(&mut events).is_none());
    assert!(app.replay_saved);
    assert_eq!(
        app.session.as_ref().expect("session").world().tick,
        tick_before
    );
    assert!(app.replay_checksums.is_empty());
}

#[test]
fn canonical_recording_verifies_with_final_checksum_and_mid_turn_end() {
    let settings = MatchSettings {
        cheats: true,
        ..Default::default()
    };
    let world = build_world(&settings, 42, &[]);
    let unit = world
        .entities
        .iter()
        .find(|entity| entity.owner == PlayerId(0) && entity.unit.is_some())
        .map(|entity| entity.id)
        .expect("player 0 unit");
    let session = LocalSession::new(Game::from_world(world), PlayerId(0));
    let mut app = App::new(Demo::Terrain);
    app.session = Some(session.into());
    app.replay_meta = ReplayMeta::canonical(app.session.as_ref().expect("session").world(), 42);

    let mut events = Vec::new();
    let mut replay = None;
    let mut ended_mid_turn = false;
    for _ in 0..200 {
        let submit = {
            let session = app.session.as_ref().expect("session");
            if session.turn() == 20 && session.tick_in_turn() == 0 {
                Some(vec![Command::Move {
                    units: vec![unit],
                    to: Pos::new(25_500, 22_500),
                    queue: false,
                }])
            } else if session.turn() == 23 && session.tick_in_turn() == 0 {
                Some(vec![Command::Cheat { code: 4 }])
            } else {
                None
            }
        };
        if let Some(cmds) = submit {
            app.session.as_mut().expect("session").submit(cmds);
        }
        app.session
            .as_mut()
            .expect("session")
            .step_tick(&mut events);
        {
            let world = app.session.as_ref().expect("session").world();
            if matches!(world.state, GameState::Ended { .. })
                && !world.tick.is_multiple_of(TURN_TICKS)
            {
                ended_mid_turn = true;
            }
        }
        if let Some(finished) = app.update_replay_recording(&mut events) {
            replay = Some(finished);
            break;
        }
    }

    let replay = replay.expect("replay recorded");
    assert!(ended_mid_turn, "match must end mid-turn");
    let live = app.session.as_ref().expect("session").world();
    assert!(live.tick.is_multiple_of(TURN_TICKS));
    assert!(matches!(live.state, GameState::Ended { .. }));
    assert_eq!(replay.final_turn(), 26);
    assert_eq!(replay.turns.len(), 26);
    let checksum_turns: Vec<u32> = replay.checksums.iter().map(|&(turn, _)| turn).collect();
    assert_eq!(checksum_turns, vec![0, 20, 25]);
    assert_eq!(replay.verify().expect("replay verifies"), live.checksum());

    let mut tampered = replay.clone();
    let (_, cmds) = tampered
        .turns
        .iter_mut()
        .find(|(turn, _)| *turn == 22)
        .expect("turn 22 recorded");
    *cmds = vec![(0, Command::Delete { entity: unit })];
    let error = tampered.verify().expect_err("tampered replay fails");
    assert!(
        error
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| part == "25"),
        "{error}"
    );
}
