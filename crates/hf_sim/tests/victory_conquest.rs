//! Integration tests for crown, hilltop, and remaining conquest victory conditions.

mod victory_support;
use victory_support::*;

use hf_sim::match_state::HILL_HOLD_TICKS;
use hf_sim::{GameState, Pos, SimEvent, Tile, VictoryCondition, World};

#[test]
fn crown_eliminates_players_when_monarch_dies() {
    let mut world = World::new(11);
    world.victory.condition = VictoryCondition::Crown;
    activate_only(&mut world, &[P0, P1, P2]);
    let monarch = world.data.unit_key("monarch").expect("monarch def");
    let p0 = world
        .spawn_unit(monarch, P0, Pos::tile_center(Tile { x: 5, y: 5 }))
        .expect("monarch spawns");
    let p1 = world
        .spawn_unit(monarch, P1, Pos::tile_center(Tile { x: 10, y: 5 }))
        .expect("monarch spawns");
    let p2 = world
        .spawn_unit(monarch, P2, Pos::tile_center(Tile { x: 15, y: 5 }))
        .expect("monarch spawns");
    world.crown_unit[0] = Some(p0);
    world.crown_unit[1] = Some(p1);
    world.crown_unit[2] = Some(p2);

    assert_eq!(eval_next(&mut world), None);
    world.entities.get_mut(p1).expect("monarch alive").hp = 0;
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Eliminated { player: P1 })
    );
    assert!(!world.players[1].active);
    assert!(world.is_running());

    assert!(world.entities.remove(p2).is_some());
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Crown,
        })
    );
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Crown,
        }
    );
}

#[test]
fn hilltop_wins_after_3600_held_ticks_and_contested_resets() {
    let mut world = World::new(12);
    world.victory.condition = VictoryCondition::Hilltop;
    world.victory.hill_hold_ticks = HILL_HOLD_TICKS;
    world.victory.hill_center = Tile { x: 32, y: 32 };
    world.victory.hill_radius = 3;
    activate_only(&mut world, &[P0, P1]);
    spawn_settler(&mut world, P0, Tile { x: 32, y: 32 });
    spawn_settler(&mut world, P1, Tile { x: 5, y: 5 });

    for _ in 0..100 {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hill_holder, Some(P0));
    assert_eq!(world.victory.hold[0], 1980);

    let intruder = spawn_settler(&mut world, P1, Tile { x: 34, y: 35 });
    assert_eq!(eval_next(&mut world), None);
    assert_eq!(world.victory.hill_holder, None);
    assert_eq!(world.victory.hold, [0; 8]);
    assert!(world.is_running());

    world.entities.get_mut(intruder).expect("intruder alive").hp = 0;
    for _ in 0..179 {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hold[0], HILL_HOLD_TICKS - 20);
    assert_eq!(world.victory.hold[0], 3580);
    assert!(world.is_running());
    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Hilltop,
        })
    );
    assert_eq!(world.victory.hold[0], HILL_HOLD_TICKS);
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Hilltop,
        }
    );
}

#[test]
fn conquest_three_player_simultaneous_wipe_ends_with_last_survivor() {
    let mut world = World::new(13);
    world.victory.condition = VictoryCondition::Conquest;
    activate_only(&mut world, &[P0, P1, P2]);
    spawn_settler(&mut world, P0, Tile { x: 5, y: 5 });
    let p1 = spawn_settler(&mut world, P1, Tile { x: 10, y: 5 });
    let p2 = spawn_settler(&mut world, P2, Tile { x: 15, y: 5 });
    assert!(world.participants[0] && world.participants[1] && world.participants[2]);

    world.entities.get_mut(p1).expect("p1 unit alive").hp = 0;
    world.entities.get_mut(p2).expect("p2 unit alive").hp = 0;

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
fn conquest_mutual_wipe_ends_in_a_draw() {
    let mut world = World::new(14);
    world.victory.condition = VictoryCondition::Conquest;
    activate_only(&mut world, &[P0, P1]);
    let p0 = spawn_settler(&mut world, P0, Tile { x: 5, y: 5 });
    let p1 = spawn_settler(&mut world, P1, Tile { x: 10, y: 5 });
    assert!(world.participants[0] && world.participants[1]);

    world.entities.get_mut(p0).expect("p0 unit alive").hp = 0;
    world.entities.get_mut(p1).expect("p1 unit alive").hp = 0;

    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: None,
            condition: VictoryCondition::Conquest,
        })
    );
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: None,
            condition: VictoryCondition::Conquest,
        }
    );
}

#[test]
fn hilltop_allied_players_do_not_contest() {
    let mut world = World::new(15);
    world.victory.condition = VictoryCondition::Hilltop;
    world.victory.hill_hold_ticks = 100;
    world.victory.hill_center = Tile { x: 32, y: 32 };
    world.victory.hill_radius = 3;
    world.players[0].team = 1;
    world.players[1].team = 1;
    activate_only(&mut world, &[P0, P1]);
    spawn_settler(&mut world, P0, Tile { x: 32, y: 32 });
    spawn_settler(&mut world, P1, Tile { x: 33, y: 33 });

    for _ in 0..5 {
        assert_eq!(eval_next(&mut world), None);
    }
    assert_eq!(world.victory.hill_holder, Some(P0));
    assert_eq!(world.victory.hold[0], 80);
    assert!(world.is_running());

    assert_eq!(
        eval_next(&mut world),
        Some(SimEvent::Victory {
            winner: Some(P0),
            condition: VictoryCondition::Hilltop,
        })
    );
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Hilltop,
        }
    );
}
