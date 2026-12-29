//! Tests for the maps_b recipes: great_lake, walled_holds, highlands, coastline.

use hf_core::Tile;
use hf_mapgen::{SIZES, fairness, generate};
use hf_sim::{Map, Terrain};

const MAPS_B: [&str; 4] = ["great_lake", "walled_holds", "highlands", "coastline"];

fn count_terrain(map: &Map, terrain: Terrain) -> usize {
    let mut n = 0;
    for y in 0..map.height() {
        for x in 0..map.width() {
            if map.terrain(Tile { x, y }) == Some(terrain) {
                n += 1;
            }
        }
    }
    n
}

fn max_elevation(map: &Map) -> u8 {
    let mut m = 0;
    for y in 0..map.height() {
        for x in 0..map.width() {
            m = m.max(map.elevation(Tile { x, y }).unwrap_or(0));
        }
    }
    m
}

fn cheb(a: Tile, b: Tile) -> i32 {
    let dx = (i32::from(a.x) - i32::from(b.x)).abs();
    let dy = (i32::from(a.y) - i32::from(b.y)).abs();
    dx.max(dy)
}

fn land_passable(t: Terrain) -> bool {
    matches!(
        t,
        Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
    )
}

#[test]
fn dimensions_and_counts() {
    for &name in &MAPS_B {
        for &size in &SIZES {
            for &players in &[2u8, 8] {
                let g = generate(name, size, players, 17, &[]).expect("generate Some");
                assert_eq!(g.map.width(), size, "{name} {size} width");
                assert_eq!(g.map.height(), size, "{name} {size} height");
                assert_eq!(g.starts.len(), usize::from(players), "{name} {size} starts");
                for area in &g.starts {
                    assert_eq!(
                        area.nodes.len(),
                        40,
                        "{name} {size} {players} center {:?}",
                        area.center
                    );
                }
                assert_eq!(g.relics.len(), 5, "{name} {size} {players} relics");
                // Elevation always within 0..=7.
                assert!(max_elevation(&g.map) <= 7);
            }
        }
    }
}

#[test]
fn fairness_on_all_configs() {
    for &name in &MAPS_B {
        for &size in &SIZES {
            for &players in &[2u8, 4, 8] {
                for &seed in &[42u64, 0, 0xDEAD_BEEF] {
                    let g = generate(name, size, players, seed, &[]).expect("generate Some");
                    fairness::validate(name, &g)
                        .unwrap_or_else(|e| panic!("{name} {size} {players} seed {seed}: {e}"));
                    for area in &g.starts {
                        assert_eq!(area.nodes.len(), 40);
                    }
                }
            }
        }
    }
}

#[test]
fn great_lake_has_central_lake_and_land_shore() {
    let size = 168u16;
    let players = 4u8;
    let g = generate("great_lake", size, players, 99, &[]).expect("generate Some");
    let mid = size / 2;
    assert_eq!(
        g.map.terrain(Tile { x: mid, y: mid }),
        Some(Terrain::DeepWater),
        "centre should be deep water"
    );
    // A corner tile is land (annulus of land around the lake).
    assert!(
        g.map
            .terrain(Tile { x: 0, y: 0 })
            .is_some_and(land_passable),
        "corner should be land"
    );
    assert!(count_terrain(&g.map, Terrain::DeepWater) > 0);
    assert!(count_terrain(&g.map, Terrain::Shallows) > 0);
    assert!(
        count_terrain(&g.map, Terrain::Sand) > 0,
        "sand shore ring expected"
    );
    // Land near the edge, water in the middle.
    assert!(
        g.map
            .terrain(Tile { x: 0, y: 0 })
            .is_some_and(land_passable)
    );
    for &(key, t) in &g.extra_nodes {
        assert_eq!(key, "tree");
        assert!(g.map.terrain(t).is_some_and(land_passable));
    }
}

#[test]
fn walled_holds_has_cliff_rings_gaps_and_plateau_relics() {
    let size = 168u16;
    let players = 4u8;
    let g = generate("walled_holds", size, players, 42, &[]).expect("generate Some");
    let mid = i32::from(size) / 2;
    let plateau = (i32::from(size) / 14).max(8);
    assert!(count_terrain(&g.map, Terrain::Cliff) > 0);
    for area in &g.starts {
        let cx = i32::from(area.center.x) - mid;
        let cy = i32::from(area.center.y) - mid;
        let mut cliffs = 0;
        let mut gaps = 0;
        for dy in -13i32..=13 {
            for dx in -13i32..=13 {
                if dx.abs().max(dy.abs()) != 13 {
                    continue;
                }
                let t = Tile {
                    x: (i32::from(area.center.x) + dx) as u16,
                    y: (i32::from(area.center.y) + dy) as u16,
                };
                match g.map.terrain(t) {
                    Some(Terrain::Cliff) => cliffs += 1,
                    Some(other) if land_passable(other) => gaps += 1,
                    other => panic!("unexpected terrain on wall ring: {other:?}"),
                }
            }
        }
        assert!(cliffs >= 80, "expected cliff ring around {:?}", area.center);
        assert_eq!(gaps, 3, "expected one 3-tile gap around {:?}", area.center);
        // Gap faces the map centre.
        let (gx, gy) = if cx.abs() >= cy.abs() {
            let sign = if cx >= 0 { 1 } else { -1 };
            (
                i32::from(area.center.x) + sign * 13,
                i32::from(area.center.y),
            )
        } else {
            let sign = if cy >= 0 { 1 } else { -1 };
            (
                i32::from(area.center.x),
                i32::from(area.center.y) + sign * 13,
            )
        };
        let gap_tile = Tile {
            x: gx as u16,
            y: gy as u16,
        };
        assert!(
            g.map.terrain(gap_tile).is_some_and(land_passable),
            "centre-side gap tile {gap_tile:?} should be passable"
        );
    }
    // Central plateau is elevated and holds all relics.
    let centre = Tile {
        x: (size / 2),
        y: (size / 2),
    };
    assert!(g.map.elevation(centre).unwrap_or(0) >= 3);
    assert_eq!(g.relics.len(), 5);
    for &r in &g.relics {
        assert!(
            cheb(r, centre) <= plateau,
            "relic {r:?} should sit on central plateau radius {plateau}"
        );
        assert!(
            g.map.elevation(r).unwrap_or(0) >= 3,
            "relic {r:?} should be elevated on the plateau"
        );
    }
}

#[test]
fn highlands_has_hills_snow_and_dirt() {
    let g = generate("highlands", 168, 4, 42, &[]).expect("generate Some");
    assert!(
        max_elevation(&g.map) >= 5,
        "expected hills up to at least elevation 5"
    );
    assert!(
        count_terrain(&g.map, Terrain::Snow) > 0,
        "expected snow caps"
    );
    assert!(
        count_terrain(&g.map, Terrain::Dirt) > 0,
        "expected dirt valleys"
    );
}

#[test]
fn coastline_has_sea_on_one_edge_beach_and_land() {
    let size = 168u16;
    let g = generate("coastline", size, 4, 42, &[]).expect("generate Some");
    let mut top_water = 0;
    let mut bottom_land = 0;
    let mut bottom_water = 0;
    for x in 0..size {
        for y in 0..4u16 {
            if g.map.terrain(Tile { x, y }).is_some_and(Terrain::is_water) {
                top_water += 1;
            }
        }
        for y in size - 4..size {
            match g.map.terrain(Tile { x, y }) {
                Some(t) if t.is_water() => bottom_water += 1,
                Some(t) if land_passable(t) => bottom_land += 1,
                _ => {}
            }
        }
    }
    assert!(top_water > 0, "expected sea along the top edge");
    assert_eq!(bottom_water, 0, "expected no sea along the bottom edge");
    assert!(bottom_land > 0, "expected land along the bottom edge");
    assert!(
        count_terrain(&g.map, Terrain::Sand) > 0,
        "expected a sand beach"
    );
}
