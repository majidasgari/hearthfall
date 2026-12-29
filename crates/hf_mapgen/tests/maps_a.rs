use hf_core::Tile;
use hf_mapgen::placement::land_passable;
use hf_mapgen::{GeneratedMap, fairness, generate};
use hf_sim::Terrain;

const NAMES: [&str; 4] = ["open_plains", "deepwood", "islands", "twin_rivers"];

fn make_map(name: &str, size: u16, players: u8, seed: u64) -> GeneratedMap {
    generate(name, size, players, seed, &[])
        .unwrap_or_else(|| panic!("generate returned None for {name} {size} {players}"))
}

fn count_terrain(g: &GeneratedMap, terrain: Terrain) -> usize {
    let mut count = 0;
    for y in 0..g.map.height() {
        for x in 0..g.map.width() {
            if g.map.terrain(Tile { x, y }) == Some(terrain) {
                count += 1;
            }
        }
    }
    count
}

fn cheb(a: Tile, b: Tile) -> i32 {
    i32::from(a.x)
        .abs_diff(i32::from(b.x))
        .max(i32::from(a.y).abs_diff(i32::from(b.y))) as i32
}

/// Extra nodes are unique `tree` nodes on land, away from starts, nodes, relics.
fn check_extra_trees(g: &GeneratedMap, min_dist: i32) {
    let w = usize::from(g.map.width());
    let h = usize::from(g.map.height());
    let mut seen = vec![false; w * h];
    let mut start_tiles: Vec<Tile> = Vec::new();
    for area in &g.starts {
        for &(_, t) in &area.nodes {
            start_tiles.push(t);
        }
    }
    for &(key, t) in &g.extra_nodes {
        assert_eq!(key, "tree", "only decorative trees belong in extra_nodes");
        assert!(g.map.in_bounds(t), "extra tree out of bounds: {t:?}");
        let terrain = g.map.terrain(t).expect("in bounds");
        assert!(land_passable(terrain), "extra tree on {terrain:?} at {t:?}");
        let idx = usize::from(t.y) * w + usize::from(t.x);
        assert!(!seen[idx], "duplicate extra tree at {t:?}");
        seen[idx] = true;
        assert!(!start_tiles.contains(&t), "extra tree on start node {t:?}");
        assert!(!g.relics.contains(&t), "extra tree on relic {t:?}");
        for area in &g.starts {
            let d = cheb(t, area.center);
            assert!(d >= min_dist, "extra tree {t:?} is {d} from start");
        }
    }
}

#[test]
fn basic_contract_and_fairness() {
    for name in NAMES {
        for (size, players, seed) in [(120u16, 2u8, 7u64), (168, 4, 42), (200, 8, 99)] {
            let g = make_map(name, size, players, seed);
            assert_eq!(u32::from(g.map.width()), u32::from(size));
            assert_eq!(u32::from(g.map.height()), u32::from(size));
            assert_eq!(g.starts.len(), usize::from(players));
            for area in &g.starts {
                assert_eq!(area.nodes.len(), 40, "{name} start node count");
            }
            assert_eq!(g.relics.len(), 5, "{name} relic count");
            for y in 0..g.map.height() {
                for x in 0..g.map.width() {
                    let elev = g.map.elevation(Tile { x, y }).expect("in bounds");
                    assert!(elev <= 7);
                }
            }
            if size == 168 {
                assert_eq!(
                    g,
                    make_map(name, size, players, seed),
                    "{name} not deterministic"
                );
                fairness::validate(name, &g)
                    .unwrap_or_else(|e| panic!("{name} {size} {players}: {e}"));
            }
        }
    }
}

#[test]
fn open_plains_recipe() {
    let (size, players) = (168u16, 4u8);
    let g = make_map("open_plains", size, players, 42);
    let total = usize::from(size) * usize::from(size);
    let grass = count_terrain(&g, Terrain::Grass);
    let dirt = count_terrain(&g, Terrain::Dirt);
    assert!(grass * 2 > total, "grass {grass} not majority of {total}");
    assert!(dirt > 0, "open_plains should have dirt patches");
    for y in 0..g.map.height() {
        for x in 0..g.map.width() {
            let elev = g.map.elevation(Tile { x, y }).expect("in bounds");
            assert!(elev <= 2, "gentle elevation expected, got {elev}");
        }
    }
    assert!(
        !g.extra_nodes.is_empty(),
        "open_plains should have scattered woods"
    );
    check_extra_trees(&g, 17);
    for &(_, t) in &g.extra_nodes {
        assert!(matches!(
            g.map.terrain(t),
            Some(Terrain::Grass | Terrain::Dirt)
        ));
    }
    fairness::validate("open_plains", &g).expect("fairness");
}

#[test]
fn open_plains_dirt_and_forests_across_many_seeds() {
    const SEEDS: [u64; 7] = [0, 1, 42, 99, 12345, 0xDEAD_BEEF, u64::MAX];
    const SIZES_TO_CHECK: [u16; 3] = [120, 168, 240];
    const PLAYERS: [u8; 3] = [2, 4, 8];
    let mut configs = 0usize;
    for &seed in &SEEDS {
        for &size in &SIZES_TO_CHECK {
            for &players in &PLAYERS {
                let g = make_map("open_plains", size, players, seed);
                let ctx = format!("open_plains size={size} players={players} seed={seed}");
                assert!(
                    count_terrain(&g, Terrain::Dirt) > 0,
                    "{ctx}: open_plains should have dirt patches"
                );
                assert!(
                    !g.extra_nodes.is_empty(),
                    "{ctx}: open_plains should have scattered woods"
                );
                check_extra_trees(&g, 17);
                for &(_, t) in &g.extra_nodes {
                    assert!(
                        matches!(g.map.terrain(t), Some(Terrain::Grass | Terrain::Dirt)),
                        "{ctx}: extra tree on {:?} at {t:?}",
                        g.map.terrain(t)
                    );
                }
                for y in 0..g.map.height() {
                    for x in 0..g.map.width() {
                        let elev = g.map.elevation(Tile { x, y }).expect("in bounds");
                        assert!(elev <= 2, "{ctx}: gentle elevation expected, got {elev}");
                    }
                }
                fairness::validate("open_plains", &g).unwrap_or_else(|e| panic!("{ctx}: {e}"));
                configs += 1;
            }
        }
    }
    eprintln!("open_plains_dirt_and_forests_across_many_seeds: {configs} configs checked");
}

#[test]
fn deepwood_recipe() {
    let g = make_map("deepwood", 200, 4, 42);
    assert!(
        g.extra_nodes.len() > 300,
        "deepwood should have many extra trees, got {}",
        g.extra_nodes.len()
    );
    check_extra_trees(&g, 17);
    for &(_, t) in &g.extra_nodes {
        assert_eq!(g.map.terrain(t), Some(Terrain::Grass));
    }
    assert!(
        count_terrain(&g, Terrain::Dirt) > 0,
        "deepwood needs dirt paths"
    );
    for y in 0..g.map.height() {
        for x in 0..g.map.width() {
            let elev = g.map.elevation(Tile { x, y }).expect("in bounds");
            assert!(elev <= 2, "gentle elevation expected, got {elev}");
        }
    }
    fairness::validate("deepwood", &g).expect("fairness");
}

#[test]
fn islands_recipe() {
    let (size, players) = (168u16, 4u8);
    let g = make_map("islands", size, players, 42);
    let total = usize::from(size) * usize::from(size);
    let water = count_terrain(&g, Terrain::Shallows) + count_terrain(&g, Terrain::DeepWater);
    assert!(
        water * 2 > total,
        "islands should be mostly water, got {water}/{total}"
    );
    let lo = size / 3;
    let hi = size * 2 / 3;
    for &t in &g.relics {
        let terrain = g.map.terrain(t).expect("relic in bounds");
        assert!(
            land_passable(terrain),
            "relic on non-land {terrain:?} at {t:?}"
        );
        assert!(
            t.x >= lo && t.x <= hi && t.y >= lo && t.y <= hi,
            "relic {t:?} outside central third {lo}..={hi}"
        );
    }
    let centers: Vec<Tile> = g.starts.iter().map(|a| a.center).collect();
    for &c in &centers {
        assert!(
            g.map.terrain(c).is_some_and(land_passable),
            "start centre {c:?} on water"
        );
    }
    assert!(
        fairness::map_connected("islands", &g.map, &centers),
        "islands should be amphibiously connected"
    );
    fairness::validate("islands", &g).expect("fairness");
}

#[test]
fn twin_rivers_recipe() {
    let (size, players) = (168u16, 4u8);
    let g = make_map("twin_rivers", size, players, 42);
    let shallows = count_terrain(&g, Terrain::Shallows);
    let deep = count_terrain(&g, Terrain::DeepWater);
    let road = count_terrain(&g, Terrain::Road);
    assert!(shallows > 0, "twin_rivers needs Shallows");
    assert!(deep > 0, "twin_rivers needs DeepWater");
    assert!(road > 0, "twin_rivers needs Road fords");
    let centers: Vec<Tile> = g.starts.iter().map(|a| a.center).collect();
    for &c in &centers {
        assert!(
            g.map.terrain(c).is_some_and(land_passable),
            "start centre {c:?} not land"
        );
    }
    assert!(
        fairness::all_connected(&g.map, &centers, &land_passable),
        "twin_rivers starts must be land-connected across fords"
    );
    fairness::validate("twin_rivers", &g).expect("fairness");
}
