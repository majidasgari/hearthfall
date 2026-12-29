//! Integration tests for fog of war (phase 11, task 10.1).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::World;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const MAP_TILES: usize = 64 * 64;
const SIGHT: i32 = 5;

fn all_tiles(world: &World) -> impl Iterator<Item = Tile> {
    let width = world.map.width();
    let height = world.map.height();
    (0..height).flat_map(move |y| (0..width).map(move |x| Tile { x, y }))
}

fn chebyshev(a: Tile, b: Tile) -> i32 {
    let dx = (i32::from(a.x) - i32::from(b.x)).abs();
    let dy = (i32::from(a.y) - i32::from(b.y)).abs();
    dx.max(dy)
}

fn in_square(tile: Tile, center: Tile, radius: i32) -> bool {
    chebyshev(tile, center) <= radius
}

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn visible_count(world: &World, player: PlayerId) -> usize {
    all_tiles(world)
        .filter(|&tile| world.is_visible(player, tile))
        .count()
}

fn explored_count(world: &World, player: PlayerId) -> usize {
    all_tiles(world)
        .filter(|&tile| world.is_explored(player, tile))
        .count()
}

fn spawn_settler(world: &mut World, owner: PlayerId, at: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(at))
        .expect("spawn settler")
}

fn step(world: &mut World) {
    world.step(&[], &mut Vec::new());
}

#[test]
fn settler_reveals_exactly_its_chebyshev_square() {
    let mut world = World::new(11);
    let center = tile(10, 10);
    spawn_settler(&mut world, P0, center);
    assert!(
        world.players[0].vision.is_empty(),
        "vision is empty until the first pass"
    );

    step(&mut world);

    assert_eq!(world.tick, 1, "the tick-0 step ran the first vision pass");
    assert_eq!(world.players[0].vision.len(), MAP_TILES);
    for t in all_tiles(&world) {
        let inside = in_square(t, center, SIGHT);
        assert_eq!(world.is_visible(P0, t), inside, "visible at {t:?}");
        assert_eq!(world.is_explored(P0, t), inside, "explored at {t:?}");
    }
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(explored_count(&world, P0), 121);
}

#[test]
fn moving_twenty_tiles_turns_the_old_square_into_explored_ground() {
    let mut world = World::new(12);
    let old = tile(10, 10);
    let new = tile(30, 10);
    let unit = spawn_settler(&mut world, P0, old);
    step(&mut world);
    assert_eq!(world.tick, 1);

    world.entities.get_mut(unit).expect("settler").pos = Pos::tile_center(new);
    assert_eq!(world.entities.get(unit).expect("settler").pos.tile(), new);

    for _ in 0..4 {
        step(&mut world);
    }
    assert_eq!(world.tick, 5, "the tick-4 step ran the second vision pass");
    assert_eq!(world.entities.get(unit).expect("settler").pos.tile(), new);

    for t in all_tiles(&world) {
        let old_square = in_square(t, old, SIGHT);
        let new_square = in_square(t, new, SIGHT);
        assert_eq!(world.is_visible(P0, t), new_square, "visible at {t:?}");
        assert_eq!(
            world.is_explored(P0, t),
            old_square || new_square,
            "explored at {t:?}"
        );
    }
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(explored_count(&world, P0), 242);
}

#[test]
fn players_have_independent_vision() {
    let mut world = World::new(13);
    let a = tile(10, 10);
    let b = tile(40, 40);
    spawn_settler(&mut world, P0, a);
    spawn_settler(&mut world, P1, b);
    assert!(world.players[1].active);

    step(&mut world);

    for t in all_tiles(&world) {
        let p0_here = in_square(t, a, SIGHT);
        let p1_here = in_square(t, b, SIGHT);
        assert_eq!(world.is_visible(P0, t), p0_here, "p0 visible at {t:?}");
        assert_eq!(world.is_visible(P1, t), p1_here, "p1 visible at {t:?}");
        assert_eq!(world.is_explored(P0, t), p0_here, "p0 explored at {t:?}");
        assert_eq!(world.is_explored(P1, t), p1_here, "p1 explored at {t:?}");
        if p0_here {
            assert!(!world.is_visible(P1, t), "p1 sees p0 tile {t:?}");
            assert!(!world.is_explored(P1, t), "p1 explored p0 tile {t:?}");
        }
        if p1_here {
            assert!(!world.is_visible(P0, t), "p0 sees p1 tile {t:?}");
            assert!(!world.is_explored(P0, t), "p0 explored p1 tile {t:?}");
        }
    }
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(visible_count(&world, P1), 121);
    assert_eq!(explored_count(&world, P0), 121);
    assert_eq!(explored_count(&world, P1), 121);
}

#[test]
fn vision_pass_fires_only_on_ticks_divisible_by_four() {
    let mut world = World::new(14);
    let old = tile(10, 10);
    let new = tile(30, 10);
    let unit = spawn_settler(&mut world, P0, old);
    step(&mut world);
    assert_eq!(world.tick, 1);

    world.entities.get_mut(unit).expect("settler").pos = Pos::tile_center(new);

    // The steps starting at ticks 1, 2 and 3 do not refresh vision, so the
    // last of them leaves the world at tick 4 with the old square still visible.
    for tick_after in 2..=4 {
        step(&mut world);
        assert_eq!(world.tick, tick_after);
        for t in all_tiles(&world) {
            let old_square = in_square(t, old, SIGHT);
            assert_eq!(
                world.is_visible(P0, t),
                old_square,
                "visible at {t:?} while tick is {tick_after}"
            );
            assert_eq!(
                world.is_explored(P0, t),
                old_square,
                "explored at {t:?} while tick is {tick_after}"
            );
        }
        assert_eq!(visible_count(&world, P0), 121);
        assert_eq!(explored_count(&world, P0), 121);
    }

    // The step starting at tick 4 runs the refresh for the unit's new position.
    step(&mut world);
    assert_eq!(world.tick, 5);
    for t in all_tiles(&world) {
        let old_square = in_square(t, old, SIGHT);
        let new_square = in_square(t, new, SIGHT);
        assert_eq!(
            world.is_visible(P0, t),
            new_square,
            "visible at {t:?} after the tick-4 pass"
        );
        assert_eq!(
            world.is_explored(P0, t),
            old_square || new_square,
            "explored at {t:?} after the tick-4 pass"
        );
    }
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(explored_count(&world, P0), 242);
    assert_eq!(world.entities.get(unit).expect("settler").pos.tile(), new);
}

#[test]
fn reveal_owner_tiles_allocates_the_grid_and_never_downgrades() {
    let mut world = World::new(15);
    let center = tile(20, 20);
    assert!(
        world.players[0].vision.is_empty(),
        "vision is empty until first use"
    );
    assert!(!world.is_visible(P0, center));
    assert!(!world.is_explored(P0, center));

    world.reveal_owner_tiles(P0, center, 2);
    assert_eq!(world.players[0].vision.len(), MAP_TILES);
    for t in all_tiles(&world) {
        let inside = in_square(t, center, 2);
        assert_eq!(world.is_visible(P0, t), inside, "visible at {t:?}");
        assert_eq!(world.is_explored(P0, t), inside, "explored at {t:?}");
    }
    assert!(world.is_explored(P0, center), "a visible tile is explored");
    assert_eq!(visible_count(&world, P0), 25);
    assert_eq!(explored_count(&world, P0), 25);

    // A smaller second reveal must not clear the tiles the first one marked.
    world.reveal_owner_tiles(P0, center, 0);
    for t in all_tiles(&world) {
        let inside = in_square(t, center, 2);
        assert_eq!(
            world.is_visible(P0, t),
            inside,
            "visible after smaller reveal at {t:?}"
        );
        assert_eq!(
            world.is_explored(P0, t),
            inside,
            "explored after smaller reveal at {t:?}"
        );
    }
    assert_eq!(visible_count(&world, P0), 25);
    assert_eq!(explored_count(&world, P0), 25);
    assert!(world.is_explored(P0, center));
}

#[test]
fn buildings_use_their_sight_and_player_owned_fields_reveal_nothing() {
    let mut world = World::new(16);
    let tower_at = tile(20, 20);
    let tower = world
        .data
        .building_key("watchtower")
        .expect("watchtower definition");
    world
        .spawn_building(tower, P0, tower_at)
        .expect("spawn watchtower");
    let field_at = tile(40, 40);
    let field = world.data.building_key("field").expect("field definition");
    world
        .spawn_building(field, P1, field_at)
        .expect("spawn field");

    step(&mut world);

    // The watchtower is 1x1, so its entity tile is `tower_at`; its sight is 9.
    for t in all_tiles(&world) {
        let inside = in_square(t, tower_at, 9);
        assert_eq!(world.is_visible(P0, t), inside, "p0 visible at {t:?}");
        assert_eq!(world.is_explored(P0, t), inside, "p0 explored at {t:?}");
        assert!(!world.is_visible(P1, t), "p1 sees the field at {t:?}");
        assert!(!world.is_explored(P1, t), "p1 explored the field at {t:?}");
    }
    assert_eq!(visible_count(&world, P0), 361);
    assert_eq!(explored_count(&world, P0), 361);
    assert_eq!(visible_count(&world, P1), 0);
    assert_eq!(explored_count(&world, P1), 0);
}
