//! Highlands map recipe: elevation hills up to 7 with Snow caps, Dirt valleys
//! and scattered forests (SPEC 5.10).

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::GeneratedMap;
use crate::noise_int::{fbm, hash2};
use crate::placement::{self, land_passable, tile_at};

const ELEV_SALT: u64 = 0x4849_4748_4C41_4E44;
const VALLEY_SALT: u64 = 0x5641_4C4C_4559_3031;
const FOREST_SALT: u64 = 0x464F_5245_5354_3031;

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
    let base_scale = (side / 4).max(16);
    let valley_scale = (side / 3).max(20);
    let forest_scale = (side / 12).max(12);
    let elev_seed = seed ^ ELEV_SALT;
    let mut max_v = 0u32;
    let mut peak = Tile { x: 0, y: 0 };
    for y in 0..side {
        for x in 0..side {
            let Some(t) = tile_at(&map, x, y) else {
                continue;
            };
            let v = fbm(elev_seed, x, y, base_scale, 4);
            let elev = (v * 8 / 1001).min(7) as u8;
            map.set_elevation(t, elev);
            if v > max_v {
                max_v = v;
                peak = t;
            }
        }
    }
    let mut has_snow = false;
    for y in 0..side {
        for x in 0..side {
            let Some(t) = tile_at(&map, x, y) else {
                continue;
            };
            let elev = map.elevation(t).unwrap_or(0);
            let terrain = if elev >= 5 {
                has_snow = true;
                Terrain::Snow
            } else if elev <= 1 && fbm(seed ^ VALLEY_SALT, x, y, valley_scale, 2) < 300 {
                Terrain::Dirt
            } else {
                Terrain::Grass
            };
            map.set_terrain(t, terrain);
        }
    }
    if !has_snow {
        map.set_elevation(peak, 5);
        map.set_terrain(peak, Terrain::Snow);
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
            let elev = map.elevation(t).unwrap_or(0);
            if !(2..=4).contains(&elev)
                || !map.terrain(t).is_some_and(land_passable)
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
    use hf_sim::Terrain;

    #[test]
    fn highlands_has_snow_and_valid_starts_for_several_seeds() {
        for seed in [0u64, 1, 42, 99, 12345, 0xDEAD_BEEF] {
            for &size in &[120u16, 144, 168, 200, 220, 240] {
                for &players in &[2u8, 4, 8] {
                    let g = generate(size, players, seed, &[]);
                    assert!(fairness::validate("highlands", &g).is_ok());
                    let mut snow = 0usize;
                    for y in 0..size {
                        for x in 0..size {
                            let t = hf_core::Tile { x, y };
                            let e = g.map.elevation(t).expect("elevation");
                            assert!(e <= 7);
                            if g.map.terrain(t) == Some(Terrain::Snow) {
                                snow += 1;
                            }
                        }
                    }
                    assert!(snow > 0, "no snow for seed {seed} size {size}");
                    assert!(
                        g.extra_nodes.len() > 50 && g.extra_nodes.len() < 1000,
                        "{} trees for seed {seed} size {size}",
                        g.extra_nodes.len()
                    );
                    for &(key, t) in &g.extra_nodes {
                        assert_eq!(key, "tree");
                        assert!(hf_mapgen_land(g.map.terrain(t)));
                    }
                }
            }
        }
    }

    fn hf_mapgen_land(t: Option<Terrain>) -> bool {
        t.is_some_and(|v| {
            matches!(
                v,
                Terrain::Grass | Terrain::Dirt | Terrain::Sand | Terrain::Snow | Terrain::Road
            )
        })
    }
}
