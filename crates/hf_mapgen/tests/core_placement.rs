//! Placement, carving, flood fill and start-set integration tests.

use hf_core::Tile;
use hf_mapgen::StartArea;
use hf_mapgen::placement::{
    carve_area, carve_river, flood_connected, flood_fill, land_passable, place_cluster,
    place_relics, populate_starts, scatter_line, start_positions,
};
use hf_sim::{Map, Terrain};

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn chebyshev(a: Tile, b: Tile) -> i32 {
    i32::from(a.x)
        .abs_diff(i32::from(b.x))
        .max(i32::from(a.y).abs_diff(i32::from(b.y))) as i32
}

/// 8-connected Chebyshev components of a tile set.
fn components(tiles: &[Tile]) -> Vec<usize> {
    let mut seen = vec![false; tiles.len()];
    let mut sizes = Vec::new();
    for i in 0..tiles.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut stack = vec![i];
        let mut size = 0;
        while let Some(k) = stack.pop() {
            size += 1;
            for j in 0..tiles.len() {
                if seen[j] || chebyshev(tiles[k], tiles[j]) > 1 {
                    continue;
                }
                seen[j] = true;
                stack.push(j);
            }
        }
        sizes.push(size);
    }
    sizes
}

// ---------------------------------------------------------------------------
// 4. terrain carving and flood fill
// ---------------------------------------------------------------------------

#[test]
fn carve_area_paints_a_filled_circle_and_clips_at_bounds() {
    let mut map = Map::new(32, 32, Terrain::Grass);
    carve_area(&mut map, tile(16, 16), 4, Terrain::Sand);
    let mut painted = 0;
    for y in 0..32 {
        for x in 0..32 {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            let inside = dx * dx + dy * dy <= 16;
            assert_eq!(
                map.terrain(tile(x, y)) == Some(Terrain::Sand),
                inside,
                "tile ({x},{y})"
            );
            if inside {
                painted += 1;
            }
        }
    }
    assert!(painted > 40);

    // Radius zero paints only the centre.
    let mut small = Map::new(8, 8, Terrain::Grass);
    carve_area(&mut small, tile(4, 4), 0, Terrain::Road);
    let road: Vec<(u16, u16)> = (0..8)
        .flat_map(|y| (0..8).map(move |x| (x, y)))
        .filter(|&(x, y)| small.terrain(tile(x, y)) == Some(Terrain::Road))
        .collect();
    assert_eq!(road, vec![(4, 4)]);

    // Clipping at corners and negative radius never panic.
    carve_area(&mut map, tile(0, 0), 3, Terrain::Dirt);
    assert_eq!(map.terrain(tile(0, 0)), Some(Terrain::Dirt));
    assert_eq!(map.terrain(tile(3, 0)), Some(Terrain::Dirt));
    assert_eq!(map.terrain(tile(4, 0)), Some(Terrain::Grass));
    carve_area(&mut map, tile(31, 31), 2, Terrain::Snow);
    assert_eq!(map.terrain(tile(31, 31)), Some(Terrain::Snow));
    carve_area(&mut map, tile(10, 10), -3, Terrain::Cliff);
    assert_eq!(map.terrain(tile(10, 10)), Some(Terrain::Cliff));
}

#[test]
fn carve_river_paints_a_connected_line_between_endpoints() {
    let mut map = Map::new(64, 64, Terrain::Grass);
    let from = tile(5, 5);
    let to = tile(50, 40);
    carve_river(&mut map, from, to, 1, Terrain::DeepWater);
    assert_eq!(map.terrain(from), Some(Terrain::DeepWater));
    assert_eq!(map.terrain(to), Some(Terrain::DeepWater));
    // Width 1 paints a plus-shaped neighbourhood around the line.
    assert_eq!(map.terrain(tile(6, 5)), Some(Terrain::DeepWater));
    let reach = flood_fill(&map, from, &|t| t == Terrain::DeepWater);
    assert!(reach.contains(&to), "river endpoints are not connected");
    assert!(reach.len() > 45);
    assert_eq!(map.terrain(tile(60, 5)), Some(Terrain::Grass));

    // Boundary-clipped river is safe.
    let mut edge = Map::new(16, 16, Terrain::Grass);
    carve_river(&mut edge, tile(0, 0), tile(6, 6), 2, Terrain::Shallows);
    assert_eq!(edge.terrain(tile(0, 0)), Some(Terrain::Shallows));
    assert_eq!(edge.terrain(tile(6, 6)), Some(Terrain::Shallows));
    let reach = flood_fill(&edge, tile(0, 0), &|t| t == Terrain::Shallows);
    assert!(reach.contains(&tile(6, 6)));
}

#[test]
fn scatter_line_and_place_cluster_are_deterministic() {
    let mut a = Map::new(64, 64, Terrain::Grass);
    scatter_line(&mut a, tile(4, 30), tile(60, 30), Terrain::Dirt, 77);
    let mut b = Map::new(64, 64, Terrain::Grass);
    scatter_line(&mut b, tile(4, 30), tile(60, 30), Terrain::Dirt, 77);
    assert_eq!(a, b);
    let mut c = Map::new(64, 64, Terrain::Grass);
    scatter_line(&mut c, tile(4, 30), tile(60, 30), Terrain::Dirt, 78);
    assert_ne!(a, c);

    let mut dirt = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            if a.terrain(tile(x, y)) == Some(Terrain::Dirt) {
                dirt.push(tile(x, y));
            }
        }
    }
    assert!(!dirt.is_empty());
    // Horizontal line only jitters in y by at most one tile.
    for &t in &dirt {
        assert!(t.y >= 29 && t.y <= 31, "off-line jitter {t:?}");
    }
    for x in 4..=60u16 {
        assert!(
            dirt.iter().any(|t| t.x == x),
            "scatter_line skipped column {x}"
        );
    }
    // Different seeds produce a different scatter.
    let mut c_dirt = 0usize;
    for y in 0..64 {
        for x in 0..64 {
            if c.terrain(tile(x, y)) == Some(Terrain::Dirt) {
                c_dirt += 1;
            }
        }
    }
    assert_eq!(c_dirt, dirt.len());

    let mut ca = Map::new(48, 48, Terrain::Grass);
    let changed_a = place_cluster(&mut ca, tile(24, 24), 6, Terrain::Dirt, 99);
    let mut cb = Map::new(48, 48, Terrain::Grass);
    let changed_b = place_cluster(&mut cb, tile(24, 24), 6, Terrain::Dirt, 99);
    assert_eq!(ca, cb);
    assert_eq!(changed_a, changed_b);
    let mut cc = Map::new(48, 48, Terrain::Grass);
    place_cluster(&mut cc, tile(24, 24), 6, Terrain::Dirt, 100);
    assert_ne!(ca, cc);

    let total_inside = (0..48)
        .flat_map(|y| (0..48).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let dx = x - 24;
            let dy = y - 24;
            dx * dx + dy * dy <= 36
        })
        .count();
    assert!(changed_a.len() > total_inside * 6 / 10);
    assert!(changed_a.len() < total_inside * 8 / 10);
    let mut seen = Vec::new();
    for (y, x) in (0..48).flat_map(|y| (0..48).map(move |x| (x, y))) {
        let t = tile(x, y);
        let is_dirt = ca.terrain(t) == Some(Terrain::Dirt);
        assert_eq!(is_dirt, changed_a.contains(&t), "cluster tile {t:?}");
        if is_dirt {
            assert!(chebyshev(t, tile(24, 24)) <= 6);
            assert!(!seen.contains(&t));
            seen.push(t);
        }
    }
    assert_eq!(seen.len(), changed_a.len());

    // Corner cluster clips safely.
    let mut edge = Map::new(16, 16, Terrain::Grass);
    place_cluster(&mut edge, tile(0, 0), 3, Terrain::Sand, 5);
    assert_eq!(edge.terrain(tile(0, 0)), Some(Terrain::Sand));
}

#[test]
fn flood_fill_and_flood_connected_respect_walls_and_passability() {
    let mut map = Map::new(20, 20, Terrain::Grass);
    for y in 0..20 {
        map.set_terrain(tile(10, y), Terrain::Cliff);
    }
    let left = flood_fill(&map, tile(0, 0), &|t| land_passable(t));
    assert_eq!(left.len(), 200);
    let mut unique = left.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), left.len());
    assert!(left.contains(&tile(0, 0)));
    assert!(left.contains(&tile(9, 19)));
    assert!(!left.contains(&tile(10, 19)));
    assert!(left.iter().all(|t| t.x < 10));

    assert!(flood_fill(&map, tile(10, 5), &|t| land_passable(t)).is_empty());
    assert!(flood_fill(&map, tile(20, 0), &|t| land_passable(t)).is_empty());
    assert!(
        flood_fill(&Map::new(4, 4, Terrain::DeepWater), tile(2, 2), &|t| {
            land_passable(t)
        })
        .is_empty()
    );

    // Amphibious-style passability crosses no wall because Cliff blocks it.
    assert!(flood_connected(
        &map,
        &[tile(0, 0), tile(9, 19), tile(0, 19)],
        &|t| land_passable(t)
    ));
    assert!(!flood_connected(&map, &[tile(0, 0), tile(11, 0)], &|t| {
        land_passable(t)
    }));
    assert!(flood_connected(&map, &[], &|t| land_passable(t)));
    assert!(flood_connected(&map, &[tile(0, 0)], &|t| land_passable(t)));
    assert!(flood_connected(
        &map,
        &[tile(0, 0), tile(5, 5), tile(0, 0)],
        &|t| land_passable(t)
    ));
    assert!(!flood_connected(&map, &[tile(10, 5), tile(10, 5)], &|t| {
        land_passable(t)
    }));

    // A wall-free map connects everything under land passability.
    let open = Map::new(12, 12, Terrain::Grass);
    assert!(flood_connected(
        &open,
        &[tile(0, 0), tile(11, 11), tile(5, 7)],
        &|t| land_passable(t)
    ));
}

// ---------------------------------------------------------------------------
// 5. populate_starts
// ---------------------------------------------------------------------------

#[test]
fn populate_starts_places_exact_start_set_deterministically() {
    let map = Map::new(144, 144, Terrain::Grass);
    let centers = start_positions(144, 4, &[]);
    assert_eq!(centers.len(), 4);

    let starts = populate_starts(&map, 12345, &centers);
    assert_eq!(starts.len(), 4);
    let mut global_tiles = Vec::new();
    for (index, area) in starts.iter().enumerate() {
        assert_eq!(area.center, centers[index]);
        assert_eq!(area.nodes.len(), 40, "start {index} node count");

        let count = |key: &str| area.nodes.iter().filter(|(k, _)| *k == key).count();
        assert_eq!(count("goat"), 6);
        assert_eq!(count("tusker"), 2);
        assert_eq!(count("berry_bush"), 6);
        assert_eq!(count("gold"), 4);
        assert_eq!(count("stone"), 4);
        assert_eq!(count("tree"), 18);

        let tiles_for = |key: &str| -> Vec<Tile> {
            area.nodes
                .iter()
                .filter(|(k, _)| *k == key)
                .map(|&(_, t)| t)
                .collect()
        };
        let gold = tiles_for("gold");
        assert_eq!(components(&gold), vec![2, 2], "gold patches {gold:?}");
        let stone = tiles_for("stone");
        assert_eq!(components(&stone), vec![2, 2], "stone patches {stone:?}");
        let trees = tiles_for("tree");
        assert_eq!(components(&trees), vec![6, 6, 6], "woodlines");

        let mut local = Vec::new();
        for &(key, t) in &area.nodes {
            assert!(map.in_bounds(t), "node {key} out of bounds {t:?}");
            let terrain = map.terrain(t).expect("in bounds terrain");
            assert!(land_passable(terrain), "node {key} at {t:?} on {terrain:?}");
            assert!(
                chebyshev(t, area.center) >= 3,
                "node {key} at {t:?} too close to {:?}",
                area.center
            );
            assert!(
                chebyshev(t, area.center) <= 12,
                "node {key} at {t:?} too far from {:?}",
                area.center
            );
            assert!(!local.contains(&t), "duplicate node tile {t:?}");
            assert!(!global_tiles.contains(&t), "tile {t:?} used by two starts");
            local.push(t);
            global_tiles.push(t);
        }
    }

    let same = populate_starts(&map, 12345, &centers);
    assert_eq!(starts, same);
    let different = populate_starts(&map, 99999, &centers);
    assert_ne!(starts, different);
}

// ---------------------------------------------------------------------------
// 6. place_relics
// ---------------------------------------------------------------------------

#[test]
fn place_relics_picks_distinct_land_tiles_outside_starts_and_respects_zone() {
    let mut map = Map::new(80, 80, Terrain::DeepWater);
    let center = tile(40, 40);
    carve_area(&mut map, center, 20, Terrain::Grass);
    let starts = vec![StartArea {
        center,
        nodes: Vec::new(),
    }];

    let relics = place_relics(&map, 42, &starts, None);
    assert_eq!(relics.len(), 5);
    for (i, &t) in relics.iter().enumerate() {
        assert!(map.in_bounds(t));
        assert_eq!(
            map.terrain(t),
            Some(Terrain::Grass),
            "relic {t:?} not on land"
        );
        assert!(
            chebyshev(t, center) > 8,
            "relic {t:?} within 8 tiles of start"
        );
        assert!(chebyshev(t, center) <= 20, "relic {t:?} off the island");
        for &other in &relics[(i + 1)..] {
            assert_ne!(t, other, "duplicate relic tile");
        }
    }

    let zone_center = tile(40, 26);
    let zone_radius = 8;
    let zoned = place_relics(&map, 7, &starts, Some((zone_center, zone_radius)));
    assert_eq!(zoned.len(), 5);
    for (i, &t) in zoned.iter().enumerate() {
        assert!(map.in_bounds(t));
        assert_eq!(map.terrain(t), Some(Terrain::Grass));
        assert!(chebyshev(t, center) > 8);
        assert!(
            chebyshev(t, zone_center) <= zone_radius,
            "relic {t:?} outside zone around {zone_center:?}"
        );
        for &other in &zoned[(i + 1)..] {
            assert_ne!(t, other);
        }
    }

    // Deterministic for the same seed.
    assert_eq!(relics, place_relics(&map, 42, &starts, None));
    assert_eq!(
        zoned,
        place_relics(&map, 7, &starts, Some((zone_center, zone_radius)))
    );
}
