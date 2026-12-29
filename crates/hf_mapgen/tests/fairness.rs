mod fairness_support;
use fairness_support::*;
use hf_core::{PlayerId, Pos, Tile};
use hf_mapgen::{MAP_NAMES, SIZES, generate, spawn_world};
use std::collections::BTreeSet;

const PLAYER_COUNTS: [u8; 3] = [2, 4, 8];

#[test]
fn fairness_full_matrix() {
    let mut configs = 0usize;
    for &name in &MAP_NAMES {
        for &size in &SIZES {
            let seed = 12345 + u64::from(size);
            for &players in &PLAYER_COUNTS {
                let ctx = format!("{name} size={size} players={players} seed={seed}");
                let g = generate(name, size, players, seed, &[])
                    .unwrap_or_else(|| panic!("{ctx}: generate returned None"));
                check_generated(name, size, players, seed, &g);
                let again = generate(name, size, players, seed, &[])
                    .unwrap_or_else(|| panic!("{ctx}: second generate returned None"));
                let b1 = postcard::to_allocvec(&g.map).expect("encode map");
                let b2 = postcard::to_allocvec(&again.map).expect("encode map again");
                assert!(b1 == b2, "{ctx}: deterministic Map bytes differ");
                let other = generate(name, size, players, seed + 1, &[])
                    .unwrap_or_else(|| panic!("{ctx}: generate seed+1 returned None"));
                let b3 = postcard::to_allocvec(&other.map).expect("encode other seed map");
                assert!(
                    b1 != b3,
                    "{ctx}: different seeds must change Map bytes (seed+1)"
                );
                configs += 1;
            }
        }
    }
    eprintln!("fairness_full_matrix: {configs} configs checked");
}

#[test]
fn start_sets_valid_across_many_seeds() {
    const SEEDS: [u64; 7] = [0, 1, 42, 99, 12345, 0xDEAD_BEEF, u64::MAX];
    let size = 120u16;
    let mut configs = 0usize;
    for &name in &MAP_NAMES {
        for &seed in &SEEDS {
            for &players in &PLAYER_COUNTS {
                let ctx = format!("{name} size={size} players={players} seed={seed}");
                let g = generate(name, size, players, seed, &[])
                    .unwrap_or_else(|| panic!("{ctx}: generate returned None"));
                hf_mapgen::fairness::validate(name, &g).unwrap_or_else(|e| panic!("{ctx}: {e}"));
                assert_eq!(g.starts.len(), usize::from(players), "{ctx}: start count");
                for area in &g.starts {
                    assert_eq!(area.nodes.len(), 40, "{ctx}: start node count");
                    hf_mapgen::fairness::validate_start(area)
                        .unwrap_or_else(|e| panic!("{ctx}: {e}"));
                    for kind in ["gold", "stone"] {
                        let tiles: Vec<Tile> = area
                            .nodes
                            .iter()
                            .filter(|(key, _)| *key == kind)
                            .map(|&(_, t)| t)
                            .collect();
                        assert_eq!(tiles.len(), 4, "{ctx}: {kind} count");
                        let mut comps = components(&tiles);
                        comps.sort_unstable();
                        assert_eq!(comps, vec![2, 2], "{ctx}: {kind} {tiles:?} components");
                    }
                }
                configs += 1;
            }
        }
    }
    eprintln!("start_sets_valid_across_many_seeds: {configs} configs checked");
}

#[test]
fn different_seed_changes_map_bytes() {
    let size = SIZES[0];
    for &name in &MAP_NAMES {
        let seed = 12345 + u64::from(size);
        let a = generate(name, size, 4, seed, &[]).expect("generate seed a");
        let b = generate(name, size, 4, seed + 1, &[]).expect("generate seed b");
        let ba = postcard::to_allocvec(&a.map).expect("encode map a");
        let bb = postcard::to_allocvec(&b.map).expect("encode map b");
        assert!(
            ba != bb,
            "{name} size={size}: different seeds must change Map bytes"
        );
    }
}

#[test]
fn rejects_invalid_arguments() {
    assert!(generate("unknown_map", 120, 2, 1, &[]).is_none());
    assert!(generate("", 120, 2, 1, &[]).is_none());
    for bad in [0u16, 121, 255] {
        assert!(generate("open_plains", bad, 2, 1, &[]).is_none());
    }
    for bad in [0u8, 9, 255] {
        assert!(generate("open_plains", 120, bad, 1, &[]).is_none());
    }
}

#[test]
fn spawn_world_fairness_sample() {
    let (size, seed, players) = (120u16, 99u64, 2u8);
    for &name in &MAP_NAMES {
        let ctx = format!("{name} spawn_world size={size} players={players} seed={seed}");
        let g =
            generate(name, size, players, seed, &[]).unwrap_or_else(|| panic!("{ctx}: generate"));
        let owners: Vec<PlayerId> = (0..players).map(PlayerId).collect();
        let world = spawn_world(&g, seed, &owners);
        assert_eq!(world.map, g.map, "{ctx}: world map");
        let node_at: Vec<(Tile, &str)> = world
            .entities
            .iter()
            .filter_map(|e| Some((e.pos.tile(), entity_key(&world, e)?)))
            .collect();
        for area in &g.starts {
            for &(key, tile) in &area.nodes {
                assert!(
                    node_at.iter().any(|&(t, k)| t == tile && k == key),
                    "{ctx}: missing start resource {key} at {tile:?}"
                );
            }
        }
        for (key, per_start) in [
            ("goat", 6usize),
            ("tusker", 2),
            ("berry_bush", 6),
            ("gold", 4),
            ("stone", 4),
            ("tree", 18),
        ] {
            let count = node_at.iter().filter(|&&(_, k)| k == key).count();
            assert!(
                count >= per_start * usize::from(players),
                "{ctx}: resource {key} count {count} below start set"
            );
        }
        let relic_tiles: BTreeSet<Tile> = world
            .entities
            .iter()
            .filter(|e| world.data.node(e.def).is_some_and(|n| n.key == "relic"))
            .map(|e| e.pos.tile())
            .collect();
        let expected_relics: BTreeSet<Tile> = g.relics.iter().copied().collect();
        assert_eq!(relic_tiles.len(), 5, "{ctx}: relic entity count");
        assert_eq!(relic_tiles, expected_relics, "{ctx}: relic tiles");
        let hall_def = world
            .data
            .building_key("hall")
            .and_then(|id| world.data.building(id))
            .expect("hall data");
        let (hw, hh) = (i32::from(hall_def.w), i32::from(hall_def.h));
        for (index, area) in g.starts.iter().enumerate() {
            let owner = owners[index];
            let (mut hall_pos, mut settlers, mut outriders): (Option<Pos>, Vec<Pos>, Vec<Pos>) =
                (None, Vec::new(), Vec::new());
            for e in world.entities.iter().filter(|e| e.owner == owner) {
                match entity_key(&world, e) {
                    Some("hall") => {
                        assert!(hall_pos.is_none(), "{ctx}: duplicate hall for {owner:?}");
                        hall_pos = Some(e.pos);
                    }
                    Some("settler") => settlers.push(e.pos),
                    Some("outrider") => outriders.push(e.pos),
                    other => panic!("{ctx}: unexpected owned entity {other:?} for {owner:?}"),
                }
            }
            let hall_pos = hall_pos.unwrap_or_else(|| panic!("{ctx}: missing hall for {owner:?}"));
            assert_eq!(settlers.len(), 3, "{ctx}: settler count for {owner:?}");
            assert_eq!(outriders.len(), 1, "{ctx}: outrider count for {owner:?}");
            let top_left = Tile {
                x: u16::try_from((hall_pos.x - hw * 500).div_euclid(1000)).expect("hall x"),
                y: u16::try_from((hall_pos.y - hh * 500).div_euclid(1000)).expect("hall y"),
            };
            for dy in 0..hh {
                for dx in 0..hw {
                    let t = Tile {
                        x: top_left.x + dx as u16,
                        y: top_left.y + dy as u16,
                    };
                    assert_land(&world.map, t, &format!("{ctx} hall"));
                }
            }
            for pos in settlers.iter().chain(outriders.iter()) {
                let t = pos.tile();
                assert_land(&world.map, t, &format!("{ctx} unit"));
                assert!(
                    cheb(t, area.center) <= 6,
                    "{ctx}: unit tile {t:?} too far from centre {:?}",
                    area.center
                );
            }
        }
    }
}
