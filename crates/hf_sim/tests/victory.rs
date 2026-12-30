//! Integration tests for every victory condition (phase 19, task 18.1).

mod victory_support;
use victory_support::*;

use hf_sim::match_state::{MONUMENT_HOLD_TICKS, RELICS_HOLD_TICKS};
use hf_sim::{Command, GameState, PlayerId, SimEvent, Tile, VictoryCondition, World};

#[test]
fn conquest_eliminates_empty_players_and_last_standing_wins() {
    let mut world = World::new(1);
    world.victory.condition = VictoryCondition::Conquest;
    spawn_settler(&mut world, P0, Tile { x: 5, y: 5 });
    let p1_unit = spawn_settler(&mut world, P1, Tile { x: 10, y: 10 });

    // Slots 2..7 start active with no entities and are eliminated together.
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Eliminated { player: P2 })
    );
    assert!(world.players[2..].iter().all(|player| !player.active));
    assert!(world.is_running());
    assert_eq!(eval_next(&mut world), None);
    assert!(world.is_running());

    world.entities.get_mut(p1_unit).expect("unit alive").hp = 0;
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Conquest,
        })
    );
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Conquest,
        }
    );
}

#[test]
fn conquest_allies_share_a_team_win() {
    let mut world = World::new(2);
    world.victory.condition = VictoryCondition::Conquest;
    world.players[0].team = 3;
    world.players[1].team = 3;
    spawn_settler(&mut world, P0, Tile { x: 5, y: 5 });
    spawn_settler(&mut world, P1, Tile { x: 10, y: 10 });

    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Conquest,
        })
    );
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Conquest,
        }
    );
}

#[test]
fn conquest_everyone_resigns_ends_in_a_draw() {
    let mut world = World::new(3);
    world.victory.condition = VictoryCondition::Conquest;
    let commands: Vec<(PlayerId, Command)> =
        (0..8).map(|raw| (PlayerId(raw), Command::Resign)).collect();
    let mut events = Vec::new();
    world.step(&commands, &mut events);

    assert_eq!(
        world.state,
        GameState::Ended {
            winner: None,
            condition: VictoryCondition::Conquest,
        }
    );
    assert!(events.contains(&SimEvent::Victory {
        winner: None,
        condition: VictoryCondition::Conquest,
    }));
}

#[test]
fn monument_wins_after_holding_for_real_duration() {
    let mut world = World::new(4);
    world.victory.condition = VictoryCondition::Monument;
    world.victory.monument_hold_ticks = MONUMENT_HOLD_TICKS;
    let def = world
        .data
        .building_key("great_monument")
        .expect("monument def");
    world
        .spawn_building(def, P0, Tile { x: 10, y: 10 })
        .expect("monument spawns");

    let mut victories = Vec::new();
    for tick in 0..=12_000u32 {
        let mut events = Vec::new();
        world.step(&[], &mut events);
        for event in events {
            if matches!(event, SimEvent::Victory { .. }) {
                victories.push(event);
            }
        }
        if tick == 11_980 {
            assert!(world.is_running());
            assert_eq!(world.victory.hold[0], 11_980);
        }
    }
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Monument,
        }
    );
    assert_eq!(
        victories,
        vec![SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Monument,
        }]
    );
}

#[test]
fn monument_hold_resets_when_destroyed_and_rebuilt() {
    let mut world = World::new(5);
    world.victory.condition = VictoryCondition::Monument;
    world.victory.monument_hold_ticks = 100;
    let def = world
        .data
        .building_key("great_monument")
        .expect("monument def");
    let monument = world
        .spawn_building(def, P0, Tile { x: 10, y: 10 })
        .expect("monument spawns");

    set_build_ticks(&mut world, monument, 20);
    assert_eq!(eval_next(&mut world), None);
    assert_eq!(world.victory.hold[0], 0);
    set_build_ticks(&mut world, monument, 0);

    for _ in 0..3 {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hold[0], 60);

    assert!(world.entities.remove(monument).is_some());
    assert_eq!(eval_next(&mut world), None);
    assert_eq!(world.victory.hold[0], 0);

    world
        .spawn_building(def, P0, Tile { x: 10, y: 10 })
        .expect("monument spawns again");
    for _ in 0..4 {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hold[0], 80);
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Monument,
        })
    );
}

#[test]
fn relics_win_after_full_hold() {
    let mut world = World::new(6);
    world.victory.condition = VictoryCondition::Relics;
    world.victory.relics_hold_ticks = RELICS_HOLD_TICKS;
    world.players[0].relics = 5;

    let evals = RELICS_HOLD_TICKS / 20;
    for _ in 0..evals {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hold[0], RELICS_HOLD_TICKS - 20);
    assert!(world.is_running());
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Relics,
        })
    );
}

#[test]
fn timed_ends_at_limit_with_highest_score() {
    let mut world = World::new(7);
    world.victory.condition = VictoryCondition::Timed;
    world.victory.time_limit_ticks = 100;
    world.stats[0].kills = 10;
    world.stats[1].kills = 3;

    for _ in 0..100 {
        let mut events = Vec::new();
        world.step(&[], &mut events);
        assert!(world.is_running());
    }
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Timed,
        }
    );
    assert!(events.contains(&SimEvent::Victory {
        winner: Some(P0),
        condition: VictoryCondition::Timed,
    }));
}

#[test]
fn timed_tie_is_a_draw() {
    let mut world = World::new(8);
    world.victory.condition = VictoryCondition::Timed;
    world.victory.time_limit_ticks = 40;
    world.stats[0].pop_peak = 10;
    world.stats[1].pop_peak = 10;

    for _ in 0..=40 {
        let mut events = Vec::new();
        world.step(&[], &mut events);
    }
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: None,
            condition: VictoryCondition::Timed,
        }
    );
}

#[test]
fn score_target_highest_qualifier_wins() {
    let mut world = World::new(9);
    world.victory.condition = VictoryCondition::ScoreTarget;
    world.victory.score_target = 100;
    world.stats[0].kills = 3;
    world.stats[1].kills = 5;
    world.stats[2].kills = 8;

    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P2),
            condition: VictoryCondition::ScoreTarget,
        })
    );
}

#[test]
fn score_target_tie_is_a_draw() {
    let mut world = World::new(10);
    world.victory.condition = VictoryCondition::ScoreTarget;
    world.victory.score_target = 100;
    world.stats[1].kills = 5;
    world.stats[2].kills = 5;

    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: None,
            condition: VictoryCondition::ScoreTarget,
        })
    );
}
