//! Vision world-helper, serialization and step-wiring tests (task 10.1).
//!
//! Entity sight behaviour lives in `tests/vision.rs`; this file covers the
//! `World` helpers, the vision grid as serialized state and the every-4-ticks
//! refresh wiring.

use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Map, Terrain, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn visible_count(world: &World, player: PlayerId) -> usize {
    let mut count = 0;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            if world.is_visible(player, tile(x, y)) {
                count += 1;
            }
        }
    }
    count
}

fn explored_count(world: &World, player: PlayerId) -> usize {
    let mut count = 0;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            if world.is_explored(player, tile(x, y)) {
                count += 1;
            }
        }
    }
    count
}

fn grid_world(size: u16) -> World {
    let mut world = World::new(7);
    world.map = Map::new(size, size, Terrain::Grass);
    world
}

fn spawn_settler(world: &mut World, owner: PlayerId, at: Tile) -> hf_core::EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, owner, Pos::tile_center(at))
        .expect("settler spawns")
}

#[test]
fn fresh_world_has_empty_vision_and_sees_nothing() {
    let world = World::new(7);
    for (index, player) in world.players.iter().enumerate() {
        assert!(player.vision.is_empty(), "player {index} starts empty");
    }
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            assert!(!world.is_visible(P0, tile(x, y)));
            assert!(!world.is_explored(P0, tile(x, y)));
        }
    }
    // Off-map coordinates and non-player ids never report vision.
    assert!(!world.is_visible(P0, Tile { x: 64, y: 0 }));
    assert!(!world.is_explored(P0, Tile { x: 0, y: 64 }));
    assert!(!world.is_visible(PlayerId::NATURE, tile(0, 0)));
    assert!(!world.is_explored(PlayerId::NATURE, tile(0, 0)));
    assert!(!world.is_visible(PlayerId(8), tile(0, 0)));
    assert!(!world.is_explored(PlayerId(254), tile(0, 0)));
}

#[test]
fn reveal_owner_tiles_marks_the_chebyshev_square_and_keeps_old_tiles() {
    let mut world = grid_world(48);
    world.reveal_owner_tiles(P0, tile(24, 24), 5);
    let player = world.player(P0).expect("player 0");
    assert_eq!(player.vision.len(), 48 * 48);
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(explored_count(&world, P0), 121);
    for y in 0..48u16 {
        for x in 0..48u16 {
            let t = tile(x, y);
            let inside = (i32::from(x) - 24).abs() <= 5 && (i32::from(y) - 24).abs() <= 5;
            assert_eq!(world.is_visible(P0, t), inside, "({x},{y})");
            assert_eq!(world.is_explored(P0, t), inside, "({x},{y})");
            let expected = if inside { 2 } else { 0 };
            assert_eq!(
                world.players[0].vision[usize::from(y) * 48 + usize::from(x)],
                expected
            );
        }
    }

    // A second reveal adds its square without downgrading the first one and
    // leaves the other player's grid alone.
    world.reveal_owner_tiles(P0, tile(30, 24), 1);
    assert_eq!(visible_count(&world, P0), 121 + 6, "3x3 square, 3 overlap");
    assert!(world.is_visible(P0, tile(19, 19)), "old corner kept");
    assert!(world.is_visible(P0, tile(24, 24)), "old centre kept");
    assert!(world.is_visible(P0, tile(31, 25)));
    assert!(world.players[1].vision.is_empty());
    assert_eq!(visible_count(&world, P1), 0);
    assert!(!world.is_visible(P1, tile(24, 24)));
    assert!(!world.is_explored(P1, tile(24, 24)));
}

#[test]
fn reveal_owner_tiles_clips_to_the_map_corners() {
    let mut world = grid_world(48);
    world.reveal_owner_tiles(P0, tile(0, 0), 2);
    assert_eq!(visible_count(&world, P0), 9);
    assert!(world.is_visible(P0, tile(0, 0)));
    assert!(world.is_visible(P0, tile(2, 2)));
    assert!(!world.is_visible(P0, tile(3, 0)));
    assert!(!world.is_visible(P0, tile(0, 3)));
    assert!(!world.is_visible(P0, Tile { x: 48, y: 0 }));

    world.reveal_owner_tiles(P1, tile(47, 47), 2);
    assert_eq!(visible_count(&world, P1), 9);
    assert!(world.is_visible(P1, tile(47, 47)));
    assert!(world.is_visible(P1, tile(45, 45)));
    assert!(!world.is_visible(P1, tile(44, 47)));
    assert!(!world.is_visible(P1, tile(47, 44)));
    assert!(!world.is_visible(P1, tile(2, 2)));
    assert_eq!(visible_count(&world, P0), 9, "player 1 clipped separately");
}

#[test]
fn reveal_owner_tiles_of_zero_or_negative_radius_marks_only_the_centre() {
    let mut world = grid_world(48);
    world.reveal_owner_tiles(P0, tile(10, 10), 0);
    assert_eq!(visible_count(&world, P0), 1);
    assert!(world.is_visible(P0, tile(10, 10)));

    world.reveal_owner_tiles(P0, tile(20, 20), -3);
    assert_eq!(visible_count(&world, P0), 2);
    assert!(world.is_visible(P0, tile(20, 20)));
    assert!(world.is_visible(P0, tile(10, 10)));
    assert!(!world.is_visible(P0, tile(21, 20)));
    assert!(!world.is_visible(P0, tile(19, 20)));
}

#[test]
fn reveal_owner_tiles_ignores_unknown_players() {
    let mut world = grid_world(48);
    world.reveal_owner_tiles(P0, tile(5, 5), 2);
    let before = world.checksum();
    world.reveal_owner_tiles(PlayerId(200), tile(20, 20), 4);
    world.reveal_owner_tiles(PlayerId::NATURE, tile(20, 20), 4);
    assert_eq!(world.checksum(), before);
    assert_eq!(visible_count(&world, P0), 25);
    for player in &world.players {
        if player.id != P0 {
            assert!(player.vision.is_empty());
        }
    }
}

#[test]
fn vision_survives_postcard_roundtrip_and_changes_the_checksum() {
    let mut revealed = World::new(7);
    let blank = revealed.checksum();
    revealed.reveal_owner_tiles(P0, tile(5, 5), 2);
    assert_eq!(visible_count(&revealed, P0), 25);

    let bytes = postcard::to_allocvec(&revealed).expect("serialize world");
    let restored: World = postcard::from_bytes(&bytes).expect("deserialize world");
    assert_eq!(restored.players[0].vision, revealed.players[0].vision);
    assert_eq!(restored.checksum(), revealed.checksum());
    assert!(restored.is_visible(P0, tile(5, 5)));
    assert_eq!(visible_count(&restored, P0), 25);

    let mut untouched = World::new(7);
    assert_eq!(untouched.checksum(), blank);
    assert!(untouched.players[0].vision.is_empty());
    assert_ne!(
        revealed.checksum(),
        untouched.checksum(),
        "the vision grid is part of world state"
    );
    // Giving the touched world the same grid makes the checksums match again.
    untouched.reveal_owner_tiles(P0, tile(5, 5), 2);
    assert_eq!(revealed.checksum(), untouched.checksum());
}

#[test]
fn step_runs_vision_only_on_multiples_of_four() {
    let mut world = World::new(7);
    let id = spawn_settler(&mut world, P0, tile(10, 10));
    let mut events = Vec::new();

    // Pre-tick 0 runs the first vision pass.
    world.step(&[], &mut events);
    assert_eq!(world.tick, 1);
    assert_eq!(world.players[0].vision.len(), 64 * 64);
    assert!(world.is_visible(P0, tile(10, 10)));
    assert_eq!(visible_count(&world, P0), 121);

    world.entities.get_mut(id).expect("settler is alive").pos = Pos::tile_center(tile(30, 10));
    // Pre-ticks 1, 2 and 3 must not refresh.
    for expected_tick in 2..=4u32 {
        world.step(&[], &mut events);
        assert_eq!(world.tick, expected_tick);
        assert!(world.is_visible(P0, tile(10, 10)));
        assert!(!world.is_visible(P0, tile(30, 10)));
    }
    // Pre-tick 4 refreshes.
    world.step(&[], &mut events);
    assert_eq!(world.tick, 5);
    assert!(!world.is_visible(P0, tile(10, 10)));
    assert!(world.is_explored(P0, tile(10, 10)));
    assert!(world.is_visible(P0, tile(30, 10)));
    assert!(world.players[0].vision.iter().all(|&value| value <= 2));

    // Only tiles seen at some point hold a non-zero value.
    for y in 0..64u16 {
        for x in 0..64u16 {
            let value = world.players[0].vision[usize::from(y) * 64 + usize::from(x)];
            assert!(
                value == 0 || world.is_explored(P0, tile(x, y)),
                "value {value} at ({x},{y})"
            );
        }
    }
}

#[test]
fn inactive_players_keep_no_grid_while_active_players_get_zero_grids() {
    let mut world = World::new(7);
    world.players[7].active = false;
    let _idle = spawn_settler(&mut world, PlayerId(7), tile(10, 10));
    for _ in 0..8 {
        world.step(&[], &mut Vec::new());
    }
    assert!(
        world.players[7].vision.is_empty(),
        "inactive player skipped"
    );
    assert_eq!(visible_count(&world, PlayerId(7)), 0);
    for index in 0..7 {
        assert_eq!(world.players[index].vision.len(), 64 * 64);
        assert!(world.players[index].vision.iter().all(|&value| value == 0));
    }
}

#[test]
fn vision_is_deterministic_across_identical_runs() {
    fn run(seed: u64) -> World {
        let mut world = World::new(seed);
        let _settler = spawn_settler(&mut world, P0, tile(10, 10));
        let _enemy = spawn_settler(&mut world, P1, tile(40, 40));
        for _ in 0..12 {
            world.step(&[], &mut Vec::new());
        }
        world
    }
    let first = run(7);
    let second = run(7);
    assert_eq!(first.players[0].vision, second.players[0].vision);
    assert_eq!(first.players[1].vision, second.players[1].vision);
    assert_eq!(first.checksum(), second.checksum());
    assert_eq!(visible_count(&first, P0), 121);
    assert_eq!(visible_count(&first, P1), 121);
    assert!(first.players[0].vision.len() == 64 * 64);
}
