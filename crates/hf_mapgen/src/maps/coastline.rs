//! Coastline map recipe: sea along the top edge (DeepWater, Shallows), a Sand
//! beach, and land with scattered forests on the rest (SPEC 5.10).

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement::{self, tile_at};

const COAST_SALT: u64 = 0x434F_4153_544C_494E;
const DIRT_SALT: u64 = 0x434F_4153_5444_4952;
const FOREST_SALT: u64 = 0x434F_4153_5446_4F52;

fn near_any(t: Tile, centers: &[Tile], radius: i32) -> bool {
    centers.iter().any(|c| {
        i32::from(t.x)
            .abs_diff(i32::from(c.x))
            .max(i32::from(t.y).abs_diff(i32::from(c.y))) as i32
            <= radius
    })
}

pub fn generate(size: u16, players: u8, seed: u64, teams: &[u8]) -> GeneratedMap {
    let mut map = Map::new(size, size, Terrain::Grass);
    let centers = placement::start_positions(size, players, teams);
    let side = i32::from(size);
    let depth = (side * 8 / 100).max(8);
    let coast_scale = (side / 6).max(12);
    let dirt_scale = (side / 4).max(20);
    let forest_scale = (side / 12).max(12);
    let coast_seed = seed ^ COAST_SALT;
    let dirt_seed = seed ^ DIRT_SALT;
    for x in 0..side {
        let off = (fbm(coast_seed, x, 0, coast_scale, 2) / 250) as i32 - 2;
        let deep_end = depth - 4 + off;
        let shallow_end = depth + off;
        let beach_end = depth + 3 + off;
        for y in 0..side {
            let Some(t) = tile_at(&map, x, y) else {
                continue;
            };
            let terrain = if y <= deep_end {
                Terrain::DeepWater
            } else if y <= shallow_end {
                Terrain::Shallows
            } else if y <= beach_end {
                Terrain::Sand
            } else if y + 4 < side && fbm(dirt_seed, x, y, dirt_scale, 2) > 820 {
                Terrain::Dirt
            } else {
                Terrain::Grass
            };
            map.set_terrain(t, terrain);
        }
    }
    for &c in &centers {
        placement::ensure_land(&mut map, c, 14, Terrain::Grass);
    }
    let starts = placement::populate_valid_starts(&map, seed, &centers);
    let relics = placement::place_relics(&map, seed, &starts, None);
    let mut occupied: Vec<Tile> = centers.clone();
    occupied.extend(relics.iter().copied());
    for area in &starts {
        occupied.extend(area.nodes.iter().map(|&(_, t)| t));
    }
    let mut extra_nodes = Vec::new();
    let gate = u32::from(size).div_ceil(50);
    let forest_seed = seed ^ FOREST_SALT;
    for y in 0..side {
        for x in 0..side {
            let Some(t) = tile_at(&map, x, y) else {
                continue;
            };
            if map.terrain(t) != Some(Terrain::Grass)
                || near_any(t, &centers, 17)
                || occupied.contains(&t)
            {
                continue;
            }
            if fbm(forest_seed, x, y, forest_scale, 2) > 720
                && hash2(forest_seed ^ 0x5452_4545, x, y).is_multiple_of(gate)
            {
                extra_nodes.push(("tree", t));
            }
        }
    }
    GeneratedMap {
        map,
        starts,
        relics,
        extra_nodes,
    }
}

#[cfg(test)]
mod tests {
    use super::generate;
    use crate::fairness;
    use hf_core::Tile;
    use hf_sim::Terrain;

    #[test]
    fn coastline_sea_edge_and_valid_starts_for_several_seeds() {
        for seed in [0u64, 1, 42, 99, 12345, 0xDEAD_BEEF] {
            for &size in &[120u16, 144, 168, 200, 220, 240] {
                for &players in &[2u8, 4, 8] {
                    let g = generate(size, players, seed, &[]);
                    assert!(fairness::validate("coastline", &g).is_ok());
                    for x in 0..size {
                        assert_eq!(g.map.terrain(Tile { x, y: 0 }), Some(Terrain::DeepWater));
                        assert_eq!(g.map.terrain(Tile { x, y: size - 1 }), Some(Terrain::Grass));
                    }
                    assert!(
                        g.extra_nodes.len() > 50 && g.extra_nodes.len() < 1000,
                        "{} trees for seed {seed} size {size} players {players}",
                        g.extra_nodes.len()
                    );
                    for &(key, t) in &g.extra_nodes {
                        assert_eq!(key, "tree");
                        assert_eq!(g.map.terrain(t), Some(Terrain::Grass));
                    }
                }
            }
        }
    }
}
