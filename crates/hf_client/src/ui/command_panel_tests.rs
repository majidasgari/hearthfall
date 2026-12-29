//! Headless tests for the command grid, its action builders and tooltips.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::World;
use macroquad::prelude::KeyCode;

use super::{
    BUTTON_COUNT, BUTTON_SIZE, GRID_MARGIN, HOTKEY_LABELS, HOTKEYS, Selection, button_at,
    button_rect, panel_applies, pointer_over,
};

const VIEWPORT: (f32, f32) = (1280.0, 720.0);
const OWNER: PlayerId = PlayerId(0);
const RICH: i64 = 10_000_000;

fn spawn_unit(world: &mut World, key: &str) -> EntityId {
    let def = world.data.unit_key(key).expect("unit");
    world
        .spawn_unit(def, OWNER, Pos::tile_center(Tile { x: 5, y: 5 }))
        .expect("spawn")
}

fn spawn_building(world: &mut World, key: &str) -> EntityId {
    let def = world.data.building_key(key).expect("building");
    world
        .spawn_building(def, OWNER, Tile { x: 10, y: 10 })
        .expect("spawn")
}

fn select(ids: &[EntityId]) -> Selection {
    Selection {
        units: ids.to_vec(),
    }
}

#[test]
fn button_geometry_matches_the_3x5_grid_plus_slot_fifteen() {
    let vp = VIEWPORT;
    let bottom = vp.1 - GRID_MARGIN - BUTTON_SIZE;
    assert_eq!((BUTTON_COUNT, BUTTON_SIZE, GRID_MARGIN), (16, 56.0, 12.0));
    assert_eq!(button_rect(0, vp), Some((12.0, 652.0, 56.0, 56.0)));
    assert_eq!(button_rect(4, vp).map(|r| r.0), Some(12.0 + 4.0 * 64.0));
    assert_eq!(button_rect(5, vp).map(|r| r.1), Some(bottom - 64.0));
    assert_eq!(button_rect(14, vp).map(|r| r.1), Some(bottom - 128.0));
    assert_eq!(
        button_rect(15, vp),
        Some((12.0, bottom - 192.0, 56.0, 56.0)),
        "slot 15 starts a fourth row in column 0"
    );
    assert_eq!(button_rect(16, vp), None);
    for index in 0..BUTTON_COUNT {
        let (x, y, w, h) = button_rect(index, vp).expect("slot");
        let centre = (x + w / 2.0, y + h / 2.0);
        assert_eq!(button_at(centre, vp), Some(index));
        assert_eq!(
            button_at((x + w, centre.1), vp),
            None,
            "right edge exclusive"
        );
        assert_eq!(
            button_at((centre.0, y - 0.01), vp),
            None,
            "top edge exclusive"
        );
    }
    assert_eq!(button_at((72.0, 680.0), vp), None, "gap between columns");
    assert_eq!(button_at((12.0, 652.0), vp), Some(0));
    assert_eq!(button_at((76.0, 680.0), vp), Some(1));
    assert_eq!(HOTKEY_LABELS.concat(), "QWERTYUIOPASDFGH");
    assert_eq!(HOTKEY_LABELS.len(), BUTTON_COUNT);
    assert_eq!(HOTKEYS.len(), BUTTON_COUNT);
    assert_eq!(
        (HOTKEYS[0], HOTKEYS[10], HOTKEYS[15]),
        (KeyCode::Q, KeyCode::A, KeyCode::H)
    );
}

#[test]
fn panel_applies_to_own_live_units_or_own_complete_building() {
    let mut world = World::new(7);
    let owner = OWNER;
    let empty = Selection::default();
    let settler = spawn_unit(&mut world, "settler");
    let second = spawn_unit(&mut world, "settler");
    let levy = spawn_unit(&mut world, "levy");
    let enemy_def = world.data.unit_key("settler").expect("unit");
    let enemy = world
        .spawn_unit(
            enemy_def,
            PlayerId(1),
            Pos::tile_center(Tile { x: 20, y: 20 }),
        )
        .expect("enemy");
    let hall = spawn_building(&mut world, "hall");
    let hall_def = world.data.building_key("hall").expect("building");
    let enemy_hall = world
        .spawn_building(hall_def, PlayerId(1), Tile { x: 30, y: 30 })
        .expect("enemy building");

    assert!(!panel_applies(&world, owner, &empty, None));
    assert!(panel_applies(&world, owner, &select(&[settler]), None));
    assert!(panel_applies(
        &world,
        owner,
        &select(&[settler, second]),
        None
    ));
    assert!(panel_applies(
        &world,
        owner,
        &select(&[settler, levy]),
        None
    ));
    assert!(panel_applies(&world, owner, &select(&[levy]), None));
    assert!(!panel_applies(
        &world,
        owner,
        &select(&[settler, enemy]),
        None
    ));
    assert!(!panel_applies(
        &world,
        PlayerId(1),
        &select(&[settler]),
        None
    ));
    assert!(panel_applies(&world, owner, &empty, Some(hall)));
    assert!(!panel_applies(&world, owner, &empty, Some(enemy_hall)));
    assert!(
        panel_applies(&world, owner, &select(&[levy]), Some(hall)),
        "a valid non-empty selection uses unit mode even with a building"
    );
    assert!(
        !panel_applies(&world, owner, &select(&[settler, enemy]), Some(hall)),
        "an invalid non-empty selection does not fall back to the building"
    );

    {
        let state = world
            .entities
            .get_mut(hall)
            .and_then(|entity| entity.building.as_mut())
            .expect("hall state");
        state.build_ticks_left = 5;
    }
    assert!(!panel_applies(&world, owner, &empty, Some(hall)));
    world
        .entities
        .get_mut(hall)
        .and_then(|entity| entity.building.as_mut())
        .expect("hall state")
        .build_ticks_left = 0;
    world.entities.get_mut(hall).expect("hall").hp = 0;
    assert!(!panel_applies(&world, owner, &empty, Some(hall)));

    let def = world.data.unit_key("settler").expect("unit");
    let phantom = world
        .entities
        .insert(def, owner, Pos::new(9_500, 10_500), 100);
    assert!(!panel_applies(&world, owner, &select(&[phantom]), None));
    assert!(world.entities.remove(second).is_some());
    assert!(!panel_applies(
        &world,
        owner,
        &select(&[settler, second]),
        None
    ));
    let goat_def = world.data.node_key("goat").expect("goat");
    let goat = world
        .spawn_resource(goat_def, Tile { x: 25, y: 25 })
        .expect("goat");
    world.entities.get_mut(goat).expect("goat").owner = owner;
    assert!(!panel_applies(&world, owner, &select(&[goat]), None));
    world.entities.get_mut(settler).expect("settler").unit = None;
    assert!(!panel_applies(&world, owner, &select(&[settler]), None));
    let building_def = world.data.building_key("cottage").expect("building");
    let plain = world
        .entities
        .insert(building_def, owner, Pos::new(12_500, 10_500), 100);
    assert!(!panel_applies(&world, owner, &empty, Some(plain)));
}

#[test]
fn pointer_over_only_hits_used_slots() {
    let mut world = World::new(7);
    let settler = spawn_unit(&mut world, "settler");
    let levy = spawn_unit(&mut world, "levy");
    let centre = |index: usize| {
        let (x, y, w, h) = button_rect(index, VIEWPORT).expect("slot");
        (x + w / 2.0, y + h / 2.0)
    };
    {
        let over = |sel: &Selection, index: usize| {
            pointer_over(&world, OWNER, sel, None, centre(index), VIEWPORT)
        };
        for index in 0..BUTTON_COUNT {
            assert!(
                over(&select(&[settler]), index),
                "settler panel slot {index}"
            );
        }
        for index in 0..11 {
            assert!(
                !over(&select(&[levy]), index),
                "levy panel has no slot {index}"
            );
        }
        for index in 11..BUTTON_COUNT {
            assert!(over(&select(&[levy]), index), "levy panel slot {index}");
        }
    }
    let hall = spawn_building(&mut world, "hall");
    world.players[OWNER.index()].resources = [RICH; 4];
    let empty = Selection::default();
    assert!(pointer_over(
        &world,
        OWNER,
        &empty,
        Some(hall),
        centre(0),
        VIEWPORT
    ));
    assert!(!pointer_over(
        &world,
        OWNER,
        &empty,
        Some(hall),
        centre(15),
        VIEWPORT
    ));
}
