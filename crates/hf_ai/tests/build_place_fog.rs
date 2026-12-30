//! Regression tests: hidden enemies must not block AI building placement.

use hf_ai::build_order::BuildPlan;
use hf_sim::{PlayerId, Pos, Tile, World};

const HOME: Tile = Tile { x: 20, y: 20 };
const PLAYER: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);

fn setup() -> World {
    let mut world = World::new(7);
    let hall = world.data.building_key("hall").unwrap();
    world.spawn_building(hall, PLAYER, HOME).unwrap();
    world
}

#[test]
fn hidden_enemy_unit_does_not_block_but_visible_unit_does() {
    let mut world = setup();
    let cottage = world.data.building_key("cottage").unwrap();
    let baseline =
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME).expect("baseline tile");
    let levy = world.data.unit_key("levy").unwrap();
    world
        .spawn_unit(levy, ENEMY, Pos::tile_center(baseline))
        .unwrap();
    assert!(!world.is_visible(PLAYER, baseline));
    assert_eq!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME),
        Some(baseline),
        "hidden enemy unit must not block or leak its existence"
    );
    world.reveal_owner_tiles(PLAYER, baseline, 1);
    assert!(world.is_visible(PLAYER, baseline));
    assert_ne!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME),
        Some(baseline),
        "visible enemy unit must block the footprint"
    );
}

#[test]
fn hidden_enemy_building_does_not_block_spawn_or_ring_but_visible_one_does() {
    let mut world = setup();
    let barracks = world.data.building_key("barracks").unwrap();
    let (w, h) = {
        let def = world.data.building(barracks).unwrap();
        (def.w, def.h)
    };
    let baseline = BuildPlan::find_build_tile_for(&world, PLAYER, true, barracks, HOME)
        .expect("baseline tile");
    let spawn = Tile {
        x: baseline.x + u16::from(w) / 2,
        y: baseline.y + u16::from(h),
    };
    let cottage = world.data.building_key("cottage").unwrap();
    let hidden = world.spawn_building(cottage, ENEMY, spawn).unwrap();
    let building_tile = world.entities.get(hidden).unwrap().pos.tile();
    assert!(!world.is_visible(PLAYER, building_tile));
    assert_eq!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, barracks, HOME),
        Some(baseline),
        "hidden enemy building must not block the training spawn or ring"
    );
    world.reveal_owner_tiles(PLAYER, building_tile, 0);
    assert!(world.is_visible(PLAYER, building_tile));
    assert_ne!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, barracks, HOME),
        Some(baseline),
        "visible enemy building on the spawn tile must block placement"
    );
}

#[test]
fn hidden_enemy_building_on_candidate_footprint_does_not_change_tile_but_visible_does() {
    let mut world = setup();
    let cottage = world.data.building_key("cottage").unwrap();
    let baseline =
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME).expect("baseline tile");
    let enemy = world.spawn_building(cottage, ENEMY, baseline).unwrap();
    let enemy_tile = world.entities.get(enemy).unwrap().pos.tile();
    assert!(!world.is_visible(PLAYER, baseline));
    assert_eq!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME),
        Some(baseline),
        "hidden enemy building footprint must not leak or change tile selection"
    );
    world.reveal_owner_tiles(PLAYER, enemy_tile, 0);
    assert!(world.is_visible(PLAYER, enemy_tile));
    assert_ne!(
        BuildPlan::find_build_tile_for(&world, PLAYER, true, cottage, HOME),
        Some(baseline),
        "visible enemy building on the candidate footprint must block placement"
    );
}
