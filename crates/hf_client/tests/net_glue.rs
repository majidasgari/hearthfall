//! Headless checks for the network glue: the in-process loopback match, the shared
//! starting world and the desync dump written by the app.

use hf_client::net_play::{demo_net_match, net_game, write_desync_dump};
use hf_sim::World;

#[test]
fn in_process_net_match_finishes_after_five_hundred_turns() {
    let (turn, _checksum) = demo_net_match().expect("two loopback clients complete a match");
    assert_eq!(turn, 500);
}

#[test]
fn net_game_is_deterministic_and_seed_dependent() {
    let first = net_game(7);
    let second = net_game(7);
    let other = net_game(8);
    assert_eq!(first.world.checksum(), second.world.checksum());
    assert_ne!(first.world.checksum(), other.world.checksum());
    assert_eq!(first.world.tick, 0);
}

#[test]
fn desync_dump_contains_the_world_and_its_checksum() {
    let world = World::new(3);
    let turn = 987_654;
    let slot = 5;
    write_desync_dump(&world, turn, slot);
    let path = format!("logs/desync_{turn}_slot{slot}.txt");
    let text = std::fs::read_to_string(&path).expect("desync dump exists");
    assert!(text.contains(&format!("turn {turn}")));
    assert!(text.contains(&format!("slot {slot}")));
    assert!(text.contains(&format!("checksum {}", world.checksum())));
    assert!(text.contains("World"));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir("logs");
}
