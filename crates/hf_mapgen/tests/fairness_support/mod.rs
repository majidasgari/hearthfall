use hf_core::Tile;
use hf_mapgen::{GeneratedMap, StartArea};
use hf_sim::{Entity, Map, Terrain, World};
use std::collections::BTreeSet;

pub fn land(t: Terrain) -> bool {
    matches!(
        t,
        Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
    )
}

pub fn amphibious(t: Terrain) -> bool {
    t != Terrain::Cliff
}

#[track_caller]
pub fn assert_land(map: &Map, t: Tile, ctx: &str) {
    assert!(
        map.in_bounds(t) && map.terrain(t).is_some_and(land),
        "{ctx}: {t:?} not passable land"
    );
}

pub fn cheb(a: Tile, b: Tile) -> u32 {
    u32::from(a.x.abs_diff(b.x)).max(u32::from(a.y.abs_diff(b.y)))
}

pub fn flood(map: &Map, start: Tile, passable: fn(Terrain) -> bool) -> Vec<bool> {
    let (w, h) = (usize::from(map.width()), usize::from(map.height()));
    let mut seen = vec![false; w * h];
    if !map.in_bounds(start) || !map.terrain(start).is_some_and(passable) {
        return seen;
    }
    let idx = |t: Tile| usize::from(t.y) * w + usize::from(t.x);
    let mut stack = vec![start];
    seen[idx(start)] = true;
    while let Some(t) = stack.pop() {
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = i32::from(t.x) + dx;
                let ny = i32::from(t.y) + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let n = Tile {
                    x: nx as u16,
                    y: ny as u16,
                };
                if !seen[idx(n)] && map.terrain(n).is_some_and(passable) {
                    seen[idx(n)] = true;
                    stack.push(n);
                }
            }
        }
    }
    seen
}

pub fn reached(map: &Map, seen: &[bool], t: Tile) -> bool {
    map.in_bounds(t) && seen[usize::from(t.y) * usize::from(map.width()) + usize::from(t.x)]
}

pub fn components(tiles: &[Tile]) -> Vec<usize> {
    let (mut seen, mut sizes) = (vec![false; tiles.len()], Vec::new());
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
                if !seen[j] && cheb(tiles[k], tiles[j]) <= 1 {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        sizes.push(size);
    }
    sizes
}

pub fn two_separate_pairs(tiles: &[Tile]) -> bool {
    if tiles.len() != 4 {
        return false;
    }
    let mut sizes = components(tiles);
    sizes.sort_unstable();
    sizes.as_slice() == [2, 2]
}

pub fn within_15_percent(values: &[i64]) -> bool {
    let min = *values.iter().min().unwrap_or(&0);
    let max = *values.iter().max().unwrap_or(&0);
    max * 10_000 <= min * 13_225
}

pub fn check_start(area: &StartArea, map: &Map, ctx: &str) {
    hf_mapgen::fairness::validate_start(area).unwrap_or_else(|e| panic!("{ctx}: {e}"));
    assert_land(map, area.center, ctx);
    assert_eq!(area.nodes.len(), 40, "{ctx}: node count");
    for &(key, t) in &area.nodes {
        assert!(
            ["goat", "tusker", "berry_bush", "gold", "stone", "tree"].contains(&key),
            "{ctx}: unknown start node key {key}"
        );
        assert_land(map, t, ctx);
        assert!(
            cheb(t, area.center) >= 3,
            "{ctx}: {key} at {t:?} near centre"
        );
    }
    let count = |k: &str| area.nodes.iter().filter(|(key, _)| *key == k).count();
    assert_eq!(count("goat"), 6, "{ctx}: goats");
    assert_eq!(count("tusker"), 2, "{ctx}: tuskers");
    assert_eq!(count("berry_bush"), 6, "{ctx}: berry bushes");
    let tiles_of = |k: &str| -> Vec<Tile> {
        area.nodes
            .iter()
            .filter(|(key, _)| *key == k)
            .map(|&(_, t)| t)
            .collect()
    };
    for kind in ["gold", "stone"] {
        let tiles = tiles_of(kind);
        assert_eq!(tiles.len(), 4, "{ctx}: {kind} count");
        assert!(
            two_separate_pairs(&tiles),
            "{ctx}: {kind} {tiles:?} bad pairs"
        );
    }
    let trees = tiles_of("tree");
    assert_eq!(trees.len(), 18, "{ctx}: tree count");
    let comps = components(&trees);
    assert!(
        comps.len() == 3 && comps.iter().all(|&s| s >= 6),
        "{ctx}: tree components {comps:?}"
    );
}

pub fn check_generated(name: &str, size: u16, players: u8, seed: u64, g: &GeneratedMap) {
    let ctx = format!("{name} size={size} players={players} seed={seed}");
    let map = &g.map;
    assert_eq!(
        (map.width(), map.height()),
        (size, size),
        "{ctx}: dimensions"
    );
    for y in 0..size {
        for x in 0..size {
            let t = Tile { x, y };
            let terrain = map
                .terrain(t)
                .unwrap_or_else(|| panic!("{ctx}: missing terrain {t:?}"));
            assert_eq!(
                Terrain::from_u8(terrain.as_u8()),
                Some(terrain),
                "{ctx}: invalid terrain at {t:?}"
            );
            assert!(
                matches!(map.elevation(t), Some(e) if e <= 7),
                "{ctx}: elevation out of range at {t:?}"
            );
        }
    }
    assert_eq!(g.starts.len(), usize::from(players), "{ctx}: start count");
    let mut all_nodes: BTreeSet<Tile> = BTreeSet::new();
    let mut centers = Vec::new();
    for area in &g.starts {
        check_start(area, map, &ctx);
        centers.push(area.center);
        for &(key, t) in &area.nodes {
            assert!(
                all_nodes.insert(t),
                "{ctx}: duplicate node tile {t:?} ({key}) within/across starts"
            );
        }
    }
    if name == "islands" {
        for area in &g.starts {
            let seen = flood(map, area.center, land);
            for &(key, t) in &area.nodes {
                assert!(
                    reached(map, &seen, t),
                    "{ctx}: islands node {key} at {t:?} not land-connected to centre"
                );
            }
        }
        let seen = flood(map, centers[0], amphibious);
        for &c in &centers {
            assert!(
                reached(map, &seen, c),
                "{ctx}: islands centres not amphibious-connected at {c:?}"
            );
        }
    } else {
        let seen = flood(map, centers[0], land);
        for &c in &centers {
            assert!(
                reached(map, &seen, c),
                "{ctx}: starts not land-connected at {c:?}"
            );
        }
    }
    assert_eq!(g.relics.len(), 5, "{ctx}: relic count");
    let mut relic_set = BTreeSet::new();
    for &t in &g.relics {
        assert_land(map, t, &format!("{ctx} relic"));
        assert!(relic_set.insert(t), "{ctx}: duplicate relic {t:?}");
        for &c in &centers {
            assert!(
                cheb(t, c) > 8,
                "{ctx}: relic {t:?} within 8 tiles of start {c:?}"
            );
        }
    }
    let mut nearest = Vec::new();
    for (i, &a) in centers.iter().enumerate() {
        let mut best = i64::MAX;
        for (j, &b) in centers.iter().enumerate() {
            if i != j {
                let dx = i64::from(a.x) - i64::from(b.x);
                let dy = i64::from(a.y) - i64::from(b.y);
                best = best.min(dx * dx + dy * dy);
            }
        }
        assert!(best > 0, "{ctx}: duplicate/coincident start centres");
        nearest.push(best);
    }
    assert!(
        within_15_percent(&nearest),
        "{ctx}: nearest-neighbour spacing outside 15%: {nearest:?}"
    );
    let mid = (i64::from(size / 2), i64::from(size / 2));
    let radii: Vec<i64> = centers
        .iter()
        .map(|c| {
            let dx = i64::from(c.x) - mid.0;
            let dy = i64::from(c.y) - mid.1;
            dx * dx + dy * dy
        })
        .collect();
    assert!(
        within_15_percent(&radii),
        "{ctx}: start radii from map centre outside 15%: {radii:?}"
    );
    for &(key, t) in &g.extra_nodes {
        assert_land(map, t, &format!("{ctx} extra {key}"));
        assert!(
            !all_nodes.contains(&t) && !relic_set.contains(&t),
            "{ctx}: extra node {key} shares tile {t:?}"
        );
    }
}

pub fn entity_key<'a>(world: &'a World, entity: &Entity) -> Option<&'a str> {
    world
        .data
        .node(entity.def)
        .map(|n| n.key.as_str())
        .or_else(|| world.data.unit(entity.def).map(|u| u.key.as_str()))
        .or_else(|| world.data.building(entity.def).map(|b| b.key.as_str()))
}
