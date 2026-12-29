//! Integration tests for `generate` validation and `spawn_world`.

use hf_core::{PlayerId, Pos, Tile};
use hf_mapgen::placement::land_passable;
use hf_mapgen::{GeneratedMap, MAP_NAMES, SIZES, generate, spawn_world};

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn chebyshev(a: Tile, b: Tile) -> i32 {
    i32::from(a.x)
        .abs_diff(i32::from(b.x))
        .max(i32::from(a.y).abs_diff(i32::from(b.y))) as i32
}

// ---------------------------------------------------------------------------
// 7. generate validation
// ---------------------------------------------------------------------------

#[test]
fn generate_rejects_invalid_inputs() {
    assert!(generate("no_such_map", 120, 2, 1, &[]).is_none());
    assert!(generate("Open_Plains", 120, 2, 1, &[]).is_none());
    for &bad_size in &[0u16, 100, 121, 143, 241] {
        assert!(
            generate("open_plains", bad_size, 2, 1, &[]).is_none(),
            "size {bad_size} should be rejected"
        );
    }
    assert!(generate("open_plains", 120, 0, 1, &[]).is_none());
    assert!(generate("open_plains", 120, 9, 1, &[]).is_none());
    assert!(generate("open_plains", 120, 255, 1, &[]).is_none());
}

#[test]
fn generate_accepts_all_maps_sizes_and_sampled_player_counts() {
    for &name in &MAP_NAMES {
        for &size in &SIZES {
            for &players in &[1u8, 2, 4, 8] {
                let generated = generate(name, size, players, 42, &[])
                    .unwrap_or_else(|| panic!("{name} {size} {players}p returned None"));
                assert_eq!(
                    generated.starts.len(),
                    usize::from(players),
                    "{name} {size} {players}p start count"
                );
                assert_eq!(
                    generated.relics.len(),
                    5,
                    "{name} {size} {players}p relic count"
                );
                assert_eq!(generated.map.width(), size);
                assert_eq!(generated.map.height(), size);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 8. spawn_world
// ---------------------------------------------------------------------------

fn node_key_of(world: &hf_sim::World, entity: &hf_sim::Entity) -> Option<String> {
    let resource = entity.resource.as_ref()?;
    world.data.node(resource.node).map(|d| d.key.clone())
}

#[test]
fn spawn_world_builds_halls_units_resources_and_relics() {
    let g: GeneratedMap = generate("open_plains", 120, 2, 7, &[]).expect("generated map");
    let players = [PlayerId(0), PlayerId(1)];
    let world = spawn_world(&g, 7, &players);

    assert_eq!(world.map.width(), g.map.width());
    assert_eq!(world.map.height(), g.map.height());
    assert_eq!(world.map, g.map);

    let hall_key = world.data.building_key("hall").expect("hall def");
    let hall_def = world.data.building(hall_key).expect("hall building def");

    for (index, &owner) in players.iter().enumerate() {
        let area = &g.starts[index];
        let center = area.center;

        // Exactly one hall per player, with a 4x4 footprint on passable land
        // around the start centre.
        let halls: Vec<_> = world
            .entities
            .iter()
            .filter(|e| {
                e.owner == owner
                    && e.building.is_some()
                    && world.data.building(e.def).is_some_and(|d| d.key == "hall")
            })
            .collect();
        assert_eq!(halls.len(), 1, "player {index} hall count");
        let cx = i32::from(center.x);
        let cy = i32::from(center.y);
        let max_x = i32::from(world.map.width().saturating_sub(1));
        let max_y = i32::from(world.map.height().saturating_sub(1));
        let top_left = tile(
            (cx - 2).clamp(0, max_x) as u16,
            (cy - 2).clamp(0, max_y) as u16,
        );
        let (tl, br) = hf_sim::building_footprint(hall_def, top_left);
        assert!(tl.x <= center.x && center.x <= br.x);
        assert!(tl.y <= center.y && center.y <= br.y);
        for y in tl.y..=br.y {
            for x in tl.x..=br.x {
                let t = tile(x, y);
                let terrain = world.map.terrain(t).expect("footprint in bounds");
                assert!(
                    land_passable(terrain),
                    "hall footprint tile {t:?} is {terrain:?}"
                );
            }
        }
        // Hall position matches the top-left origin used by spawn_world.
        assert_eq!(
            halls[0].pos,
            Pos::new(
                i32::from(top_left.x) * 1000 + i32::from(hall_def.w) * 500,
                i32::from(top_left.y) * 1000 + i32::from(hall_def.h) * 500,
            )
        );

        // Three settlers and one outrider on land tiles near the centre.
        let mut settlers = 0usize;
        let mut outriders = 0usize;
        for e in world
            .entities
            .iter()
            .filter(|e| e.owner == owner && e.unit.is_some())
        {
            let key = world
                .data
                .unit(e.def)
                .map(|d| d.key.as_str())
                .expect("unit def");
            let t = e.pos.tile();
            assert!(world.map.in_bounds(t), "unit {key} out of bounds {t:?}");
            let terrain = world.map.terrain(t).expect("unit tile terrain");
            assert!(land_passable(terrain), "unit {key} on {terrain:?}");
            let d = chebyshev(t, center);
            assert!(d <= 6, "unit {key} at {t:?} is {d} tiles from {center:?}");
            match key {
                "settler" => settlers += 1,
                "outrider" => outriders += 1,
                other => panic!("unexpected player unit {other}"),
            }
        }
        assert_eq!(settlers, 3, "player {index} settlers");
        assert_eq!(outriders, 1, "player {index} outriders");

        // Every start node is spawned on its exact tile, with exact counts.
        for &(key, at) in &area.nodes {
            let found = world
                .entities
                .iter()
                .filter(|e| {
                    e.resource.is_some()
                        && e.pos == Pos::tile_center(at)
                        && node_key_of(&world, e).as_deref() == Some(key)
                })
                .count();
            assert_eq!(found, 1, "player {index} node {key} at {at:?}");
        }
        let tiles_of = |key: &str| -> Vec<Tile> {
            area.nodes
                .iter()
                .filter(|(k, _)| *k == key)
                .map(|&(_, t)| t)
                .collect()
        };
        for (key, expected) in [
            ("goat", 6usize),
            ("tusker", 2),
            ("berry_bush", 6),
            ("gold", 4),
            ("stone", 4),
            ("tree", 18),
        ] {
            let node_tiles = tiles_of(key);
            assert_eq!(node_tiles.len(), expected, "generated {key} count");
            let spawned = world
                .entities
                .iter()
                .filter(|e| e.resource.is_some() && node_tiles.contains(&e.pos.tile()))
                .count();
            assert_eq!(
                spawned, expected,
                "player {index} spawned {key} resources near start"
            );
        }
    }

    // Five relic resource entities at the generated relic tiles.
    let relics: Vec<_> = world
        .entities
        .iter()
        .filter(|e| node_key_of(&world, e).as_deref() == Some("relic"))
        .collect();
    assert_eq!(relics.len(), 5);
    for &relic_tile in &g.relics {
        assert!(
            relics.iter().any(|e| e.pos == Pos::tile_center(relic_tile)),
            "no relic entity at {relic_tile:?}"
        );
    }

    // Every resource entity comes from the start nodes, extra nodes or relics.
    let total_resources = world
        .entities
        .iter()
        .filter(|e| e.resource.is_some())
        .count();
    assert_eq!(
        total_resources,
        g.starts.iter().map(|a| a.nodes.len()).sum::<usize>() + g.extra_nodes.len() + 5
    );
}
