use super::*;

const ME: PlayerId = PlayerId(0);

/// Writes one vision cell directly, allocating an all-zero grid first.
fn set_vision(world: &mut World, player: PlayerId, tile: Tile, state: u8) {
    let width = usize::from(world.map.width());
    let height = usize::from(world.map.height());
    let slot = &mut world.players[player.index()];
    if slot.vision.len() != width * height {
        slot.vision = vec![0; width * height];
    }
    slot.vision[usize::from(tile.y) * width + usize::from(tile.x)] = state;
}

#[test]
fn minimap_fog_colors_match_vision_states() {
    assert_eq!(minimap_fog_color(0), Some(Color::new(0.0, 0.0, 0.0, 1.0)));
    assert_eq!(minimap_fog_color(1), Some(Color::new(0.0, 0.0, 0.0, 0.55)));
    assert_eq!(minimap_fog_color(2), None);
    // Unexpected values are treated as unexplored, never as visible.
    assert_eq!(minimap_fog_color(9), Some(UNEXPLORED_FOG));
}

#[test]
fn minimap_fog_state_follows_the_world_vision_grid() {
    let mut world = World::new(7);
    let tiles = [
        (Tile { x: 3, y: 3 }, 0u8, 0u8),
        (Tile { x: 4, y: 3 }, 1, 1),
        (Tile { x: 5, y: 3 }, 2, 2),
    ];
    for &(tile, state, _) in &tiles {
        set_vision(&mut world, ME, tile, state);
    }
    for &(tile, _, expected) in &tiles {
        assert_eq!(
            minimap_fog_state(&world, ME, tile),
            expected,
            "tile ({},{})",
            tile.x,
            tile.y
        );
    }
    // An empty vision grid, and a player id outside the eight slots, make
    // visible tiles count as unexplored.
    let empty = World::new(7);
    let visible = Tile { x: 5, y: 3 };
    assert_eq!(minimap_fog_state(&empty, ME, visible), 0);
    assert_eq!(minimap_fog_state(&world, PlayerId(200), visible), 0);
}

#[test]
fn ping_normalisation_covers_origin_and_full_extent() {
    assert_eq!(ping_normalised(Pos::new(0, 0), 48, 48), (0.0, 0.0));
    assert_eq!(
        ping_normalised(Pos::new(48_000, 48_000), 48, 48),
        (1.0, 1.0)
    );
    assert_eq!(
        ping_normalised(Pos::new(24_000, 12_000), 48, 48),
        (0.5, 0.25)
    );
}

#[test]
fn ping_normalisation_clamps_into_the_box() {
    assert_eq!(ping_normalised(Pos::new(-5_000, -1), 48, 48), (0.0, 0.0));
    assert_eq!(
        ping_normalised(Pos::new(1_000_000, 1_000_000), 48, 48),
        (1.0, 1.0)
    );
    assert_eq!(ping_normalised(Pos::new(96_000, -1), 48, 48), (1.0, 0.0));
}

#[test]
fn ping_normalisation_handles_empty_maps() {
    // An empty map counts as one tile per axis: no NaN, no panic, clamped.
    assert_eq!(ping_normalised(Pos::new(0, 0), 0, 0), (0.0, 0.0));
    assert_eq!(
        ping_normalised(Pos::new(250_000, 250_000), 0, 0),
        (1.0, 1.0)
    );
    assert_eq!(ping_normalised(Pos::new(-1, -1), 0, 0), (0.0, 0.0));
    // One position unit one thousandth of the single-tile axis.
    let (x, y) = ping_normalised(Pos::new(500, 250), 0, 0);
    assert!((x - 0.5).abs() < 1e-6 && (y - 0.25).abs() < 1e-6);
}

#[test]
fn minimap_hit_test_maps_inside_and_rejects_outside() {
    let vp = (800.0, 600.0);
    let (box_x, box_y) = minimap_origin(vp);
    let cell = MINIMAP_SIZE / 48.0;
    let inside = (box_x + 5.5 * cell, box_y + 7.5 * cell);
    assert_eq!(
        minimap_tile_at(inside, vp, 48, 48),
        Some(Tile { x: 5, y: 7 })
    );
    assert_eq!(minimap_tile_at((0.0, 0.0), vp, 48, 48), None);
    assert_eq!(minimap_tile_at((box_x - 0.1, inside.1), vp, 48, 48), None);
    assert_eq!(
        minimap_tile_at((inside.0, box_y + MINIMAP_SIZE), vp, 48, 48),
        None
    );
    assert_eq!(minimap_tile_at(inside, vp, 0, 48), None);
}

#[test]
fn minimap_edges_tile_the_box_exactly() {
    let (box_x, box_y) = minimap_origin((800.0, 600.0));
    assert_eq!((box_x, box_y), (592.0, 392.0));
    for tiles in [1u16, 3, 48, 240, 1000] {
        assert_eq!(minimap_edge(box_x, 0, tiles), box_x);
        let last = minimap_edge(box_x, tiles, tiles);
        assert!(
            (last - (box_x + MINIMAP_SIZE)).abs() < 0.01,
            "last edge {last} for {tiles} tiles"
        );
        for i in 0..tiles {
            let left = minimap_edge(box_x, i, tiles);
            let right = minimap_edge(box_x, i + 1, tiles);
            assert!(left >= box_x && right <= box_x + MINIMAP_SIZE);
            assert!(right > left, "edge {i} of {tiles} tiles");
        }
    }
    assert_eq!(minimap_edge(10.0, 3, 0), 10.0);
}
