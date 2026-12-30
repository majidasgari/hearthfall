use super::*;

fn spawn(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler definition");
    world.spawn_unit(def, owner, pos).expect("settler spawns")
}

#[test]
fn positions_default_to_full_alpha_and_the_current_position() {
    let mut world = World::new(7);
    let id = spawn(&mut world, PlayerId(0), Pos::new(1000, 2000));
    let interp = Positions::default();
    assert_eq!(interp.alpha(), 255);
    assert_eq!(interp.pos_of(id, &world, 128), Pos::new(1000, 2000));
    let unknown = EntityId {
        index: 9,
        generation: 1,
    };
    assert_eq!(interp.pos_of(unknown, &world, 128), Pos::default());
}

#[test]
fn pos_of_lerps_with_truncating_i64_math() {
    let mut world = World::new(7);
    let id = spawn(&mut world, PlayerId(0), Pos::new(0, 0));
    let mut interp = Positions::default();
    interp.snapshot(&world);
    world.entities.get_mut(id).expect("live").pos = Pos::new(1000, -301);
    assert_eq!(interp.pos_of(id, &world, 0), Pos::new(0, 0));
    assert_eq!(interp.pos_of(id, &world, 1), Pos::new(3, -1));
    assert_eq!(interp.pos_of(id, &world, 128), Pos::new(501, -151));
    assert_eq!(interp.pos_of(id, &world, 255), Pos::new(1000, -301));
}

#[test]
fn snapshot_replaces_previous_and_keeps_alpha() {
    let mut world = World::new(7);
    let id = spawn(&mut world, PlayerId(0), Pos::new(0, 0));
    let mut interp = Positions::default();
    interp.set_alpha(64);
    interp.snapshot(&world);
    assert_eq!(interp.alpha(), 64);
    world.entities.get_mut(id).expect("live").pos = Pos::new(200, 0);
    interp.snapshot(&world);
    world.entities.get_mut(id).expect("live").pos = Pos::new(260, 0);
    assert_eq!(interp.pos_of(id, &world, 0), Pos::new(200, 0));
    assert_eq!(interp.pos_of(id, &world, 255), Pos::new(260, 0));
    assert_eq!(interp.alpha(), 64);
}

#[test]
fn dead_or_unknown_entities_fall_back_to_previous_or_default() {
    let mut world = World::new(7);
    let id = spawn(&mut world, PlayerId(0), Pos::new(500, 700));
    let mut interp = Positions::default();
    interp.set_alpha(128);
    assert_eq!(interp.alpha(), 128);
    interp.snapshot(&world);
    assert!(world.entities.remove(id).is_some());
    for alpha in [0, 128, 255] {
        assert_eq!(interp.pos_of(id, &world, alpha), Pos::new(500, 700));
    }
    let unknown = EntityId {
        index: 42,
        generation: 5,
    };
    assert_eq!(interp.pos_of(unknown, &world, 128), Pos::default());
    let other = spawn(&mut world, PlayerId(0), Pos::new(1, 2));
    assert_ne!(other, id);
    assert_eq!(interp.pos_of(other, &world, 128), Pos::new(1, 2));
}

#[test]
fn entity_view_advances_and_wraps() {
    let mut view = EntityView::default();
    assert_eq!(view.anim_ms, 0);
    view.advance(120);
    assert_eq!(view.anim_ms, 120);
    view.advance(u32::MAX);
    assert_eq!(view.anim_ms, 119);
}

#[test]
fn owner_tint_uses_the_player_palette_and_white_fallback() {
    assert_eq!(owner_tint(PlayerId(0)), Color::new(0.85, 0.90, 1.0, 1.0));
    assert_eq!(owner_tint(PlayerId(1)), Color::new(1.0, 0.85, 0.80, 1.0));
    for (idx, expected) in [(2u8, 0.8_f32), (7, 0.55)] {
        let tint = owner_tint(PlayerId(idx));
        assert!((tint.r - 0.9).abs() < 1e-6);
        assert!((tint.g - 0.9).abs() < 1e-6);
        assert!((tint.b - expected).abs() < 1e-6, "owner {idx}: {tint:?}");
        assert_eq!(tint.a, 1.0);
    }
    assert_eq!(owner_tint(PlayerId::NATURE), WHITE);
    assert_eq!(owner_tint(PlayerId(8)), WHITE);
    assert_eq!(owner_tint(PlayerId(254)), WHITE);
}

#[test]
fn frame_index_and_key_follow_the_animation_tables() {
    assert_eq!(frame_index(Order::Idle, 0), ("idle", 0));
    assert_eq!(frame_index(Order::Idle, 119), ("idle", 0));
    assert_eq!(frame_index(Order::Idle, 120), ("idle", 1));
    assert_eq!(frame_index(Order::Idle, 240), ("idle", 0));
    let moving = Order::Move { to: Pos::new(1, 2) };
    assert_eq!(frame_index(moving, 0), ("move", 0));
    assert_eq!(frame_index(moving, 89), ("move", 0));
    assert_eq!(frame_index(moving, 90), ("move", 1));
    assert_eq!(frame_index(moving, 270), ("move", 3));
    assert_eq!(frame_index(moving, 360), ("move", 0));
    let gathering = Order::Gather {
        target: EntityId {
            index: 4,
            generation: 1,
        },
    };
    assert_eq!(frame_index(gathering, 0), ("gather", 0));
    assert_eq!(frame_index(gathering, 119), ("gather", 0));
    assert_eq!(frame_index(gathering, 120), ("gather", 1));
    assert_eq!(frame_index(gathering, 240), ("gather", 0));
    assert_eq!(frame_key("settler", "idle", 3, 1), "unit/settler/idle/3/1");
    assert_eq!(
        frame_key("war_galley", "move", 7, 3),
        "unit/war_galley/move/7/3"
    );
}

#[test]
fn patrol_follow_and_guard_pick_move_and_idle_frames() {
    let target = EntityId {
        index: 4,
        generation: 1,
    };
    let patrol = Order::Patrol {
        a: Pos::new(0, 0),
        b: Pos::new(1000, 0),
        going_to_b: true,
    };
    assert_eq!(frame_index(patrol, 0), ("move", 0));
    assert_eq!(frame_index(patrol, 90), ("move", 1));
    assert_eq!(frame_index(Order::Follow { target }, 180), ("move", 2));
    assert_eq!(frame_index(Order::Guard { target }, 0), ("idle", 0));
    assert_eq!(frame_index(Order::Guard { target }, 120), ("idle", 1));
}

#[test]
fn range_circle_has_48_closed_segments_and_scales_with_zoom() {
    let center = Pos::new(500, 500);
    let vp = (800.0, 600.0);
    let (ix, iy) = pos_to_iso(center.x, center.y);
    // Largest iso-space stretch of a 4000-unit circle is sqrt(0.002048).
    let unit_max = 0.002_048_f32.sqrt();
    let mut previous_max = 0.0_f32;
    for zoom in [0.5_f32, 1.0, 2.0] {
        let cam = Camera { x: ix, y: iy, zoom };
        let points = range_circle_points(center, 4000, &cam, vp);
        assert_eq!(points.len(), 49);
        assert_eq!(points[0], points[48]);
        let mid = cam.screen_of((ix, iy), vp);
        let mut max_dist = 0.0_f32;
        for (x, y) in &points {
            let dist = ((x - mid.0).powi(2) + (y - mid.1).powi(2)).sqrt();
            max_dist = max_dist.max(dist);
        }
        let expected = 4000.0 * unit_max * zoom;
        assert!(
            (max_dist - expected).abs() < 0.2,
            "zoom {zoom}: max {max_dist}, expected {expected}"
        );
        assert!((points[0].0 - mid.0).abs() > 0.0);
        if previous_max > 0.0 {
            assert!((max_dist / previous_max - 2.0).abs() < 0.01);
        }
        previous_max = max_dist;
    }
}

#[test]
fn health_fraction_is_clamped_and_guards_zero_max() {
    assert_eq!(health_fraction(30, 30), 1.0);
    assert_eq!(health_fraction(15, 30), 0.5);
    assert_eq!(health_fraction(-5, 30), 0.0);
    assert_eq!(health_fraction(45, 30), 1.0);
    assert_eq!(health_fraction(10, 0), 0.0);
    assert_eq!(health_fraction(10, -3), 0.0);
}

#[test]
fn garrisoned_units_are_hidden_and_others_are_not() {
    let mut world = World::new(7);
    let id = spawn(&mut world, PlayerId(0), Pos::new(1000, 2000));
    let entity = world.entities.get(id).expect("live").clone();
    assert!(!unit_hidden(&entity));
    let building = EntityId {
        index: 3,
        generation: 1,
    };
    world
        .entities
        .get_mut(id)
        .expect("live")
        .unit
        .as_mut()
        .expect("unit")
        .garrisoned = Some(building);
    let hidden = world.entities.get(id).expect("live").clone();
    assert!(unit_hidden(&hidden));
}

#[test]
fn ship_draw_position_comes_from_positions_interpolation() {
    let mut world = World::new(7);
    let def = world.data.unit_key("war_galley").expect("war_galley def");
    assert!(
        world
            .data
            .unit(def)
            .expect("war_galley")
            .tags
            .iter()
            .any(|tag| tag == "ship")
    );
    let start = Pos::new(2000, 3000);
    let id = world
        .spawn_unit(def, PlayerId(0), start)
        .expect("ship spawns");
    let entity = world.entities.get(id).expect("live").clone();
    assert!(!unit_hidden(&entity));
    let mut interp = Positions::default();
    interp.snapshot(&world);
    world.entities.get_mut(id).expect("live").pos = Pos::new(4000, 3000);
    assert_eq!(interp.pos_of(id, &world, 0), start);
    assert_eq!(interp.pos_of(id, &world, 255), Pos::new(4000, 3000));
    let mid = interp.pos_of(id, &world, 128);
    assert_eq!(mid, Pos::new(3003, 3000));
    assert_eq!(pos_to_iso(mid.x, mid.y), pos_to_iso(3003, 3000));
}

#[test]
fn selection_ring_is_four_arcs_on_the_ellipse() {
    let (sx, sy) = (100.0_f32, 50.0_f32);
    for (from, to) in selection_ring(sx, sy) {
        for (x, y) in [from, to] {
            let dx = (x - sx) / 14.0;
            let dy = (y - sy) / 7.0;
            assert!((dx * dx + dy * dy - 1.0).abs() < 1e-4, "point {x},{y}");
        }
        assert!((from.0 - to.0).abs() + (from.1 - to.1).abs() > 1.0);
    }
}
