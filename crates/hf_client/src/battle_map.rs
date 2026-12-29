//! The deterministic 48x48 map of the `--demo battle` scenario.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

/// The 48x48 battle demo map: open grass with a two-tile dirt road across the
/// middle where the two armies meet.
pub fn battle_map() -> Map {
    let mut map = Map::new(48, 48, Terrain::Grass);
    for y in 23..=24u16 {
        for x in 0..48u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::battle_map;
    use hf_core::Tile;
    use hf_sim::Terrain;

    #[test]
    fn battle_map_is_grass_with_a_dirt_strip_across_the_middle() {
        let map = battle_map();
        assert_eq!((map.width(), map.height()), (48, 48));
        assert_eq!(map.terrain(Tile { x: 0, y: 0 }), Some(Terrain::Grass));
        assert_eq!(map.terrain(Tile { x: 47, y: 47 }), Some(Terrain::Grass));
        for x in 0..48u16 {
            assert_eq!(map.terrain(Tile { x, y: 23 }), Some(Terrain::Dirt));
            assert_eq!(map.terrain(Tile { x, y: 24 }), Some(Terrain::Dirt));
            assert_eq!(map.terrain(Tile { x, y: 22 }), Some(Terrain::Grass));
            assert_eq!(map.terrain(Tile { x, y: 25 }), Some(Terrain::Grass));
            assert_eq!(map.elevation(Tile { x, y: 24 }), Some(0));
        }
    }
}
