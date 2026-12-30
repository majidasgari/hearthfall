//! Built-in demo maps and the `--demo` selector.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

/// Built-in demo maps available from `--demo`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Demo {
    Terrain,
    Empty,
    Sprites,
    Match,
    Pathing,
    Economy,
    Build,
    Tech,
    Battle,
    Fog,
    Siege,
    Naval,
    Support,
    Factions,
    Maps,
    Postgame,
    Qol,
    Replay,
    Editor,
    Campaign,
    Options,
}

impl Demo {
    /// Parses `--demo`; unknown values select the terrain demo.
    pub fn parse(value: &str) -> Self {
        match value {
            "empty" => Self::Empty,
            "sprites" => Self::Sprites,
            "match" => Self::Match,
            "pathing" => Self::Pathing,
            "economy" => Self::Economy,
            "build" => Self::Build,
            "tech" => Self::Tech,
            "battle" => Self::Battle,
            "fog" => Self::Fog,
            "siege" => Self::Siege,
            "naval" => Self::Naval,
            "support" => Self::Support,
            "factions" => Self::Factions,
            "maps" => Self::Maps,
            "postgame" => Self::Postgame,
            "qol" => Self::Qol,
            "replay" => Self::Replay,
            "editor" => Self::Editor,
            "campaign" => Self::Campaign,
            "options" => Self::Options,
            _ => Self::Terrain,
        }
    }
}

/// Builds one of the deterministic demo maps.
pub fn demo_map(demo: Demo) -> Map {
    match demo {
        Demo::Empty | Demo::Sprites => Map::new(40, 40, Terrain::Grass),
        Demo::Terrain | Demo::Match => terrain_demo(),
        Demo::Pathing => choke_map(),
        Demo::Economy => economy_map(),
        Demo::Build => build_map(),
        Demo::Tech => build_map(),
        Demo::Battle => crate::battle_map::battle_map(),
        Demo::Fog => crate::fog_demo::fog_map(),
        Demo::Siege => crate::app_siege::siege_map(),
        Demo::Naval => crate::app_naval::naval_map(),
        Demo::Support => crate::app_support::support_map(),
        Demo::Factions => crate::app_faction::faction_map(),
        Demo::Maps | Demo::Postgame => Map::new(40, 40, Terrain::Grass),
        Demo::Qol => crate::app_qol::qol_map(),
        Demo::Replay | Demo::Editor | Demo::Campaign => Map::new(64, 64, Terrain::Grass),
        Demo::Options => Map::new(40, 40, Terrain::Grass),
    }
}

/// The 48x48 build demo map: open grass for placing a hall, barracks and cottage.
pub fn build_map() -> Map {
    Map::new(48, 48, Terrain::Grass)
}

/// The 48x48 economy demo map: grass with a few dirt patches around the hall and fields.
pub fn economy_map() -> Map {
    let mut map = Map::new(48, 48, Terrain::Grass);
    for y in 9..16u16 {
        for x in 8..17u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    for y in 9..14u16 {
        for x in 19..27u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    for y in 10..17u16 {
        for x in 5..9u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    map
}

/// The 60x40 choke-point map shared by the pathing demo and its stress test:
/// grass with a cliff wall at column 30, open only in rows 18..=22.
pub fn choke_map() -> Map {
    let mut map = Map::new(60, 40, Terrain::Grass);
    for y in 0..40u16 {
        if !(18..=22).contains(&y) {
            map.set_terrain(Tile { x: 30, y }, Terrain::Cliff);
        }
    }
    map
}

/// The 64x64 terrain showcase: grass base, dirt, sand, snow, lake, road and hills.
fn terrain_demo() -> Map {
    let mut map = Map::new(64, 64, Terrain::Grass);

    // Dirt patch: rows 4..12, cols 4..14.
    for y in 4..12u16 {
        for x in 4..14u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }

    // Sand strip: cols 30..40, rows 4..20.
    for y in 4..20u16 {
        for x in 30..40u16 {
            map.set_terrain(Tile { x, y }, Terrain::Sand);
        }
    }

    // Snow block: rows 0..10, cols 48..64, elevation 6 at the north edge down to 3.
    for y in 0..10u16 {
        let elevation = (6 - y / 3) as u8;
        for x in 48..64u16 {
            let t = Tile { x, y };
            map.set_terrain(t, Terrain::Snow);
            map.set_elevation(t, elevation);
        }
    }

    paint_lake(&mut map);

    // Road, two tiles wide, diagonally from (6, 6) to (40, 40).
    for i in 0..=34u16 {
        map.set_terrain(Tile { x: 6 + i, y: 6 + i }, Terrain::Road);
        map.set_terrain(Tile { x: 7 + i, y: 6 + i }, Terrain::Road);
    }

    // Two hills: elevation 4 at the centre down to 1 on the outer ring.
    for (hx, hy) in [(46i32, 40i32), (24, 24)] {
        for y in (hy - 3)..=(hy + 3) {
            for x in (hx - 3)..=(hx + 3) {
                let ring = (x - hx).abs().max((y - hy).abs());
                if ring > 3 {
                    continue;
                }
                let (Ok(tx), Ok(ty)) = (u16::try_from(x), u16::try_from(y)) else {
                    continue;
                };
                map.set_elevation(Tile { x: tx, y: ty }, (4 - ring) as u8);
            }
        }
    }

    map
}

/// Deep-water ellipse at (16, 46) with radii 7x5, a shallows ring and a sand shore.
fn paint_lake(map: &mut Map) {
    const CENTER_X: i32 = 16;
    const CENTER_Y: i32 = 46;
    const RADIUS_X: i32 = 7;
    const RADIUS_Y: i32 = 5;

    for y in (CENTER_Y - RADIUS_Y - 1)..=(CENTER_Y + RADIUS_Y + 1) {
        for x in (CENTER_X - RADIUS_X - 1)..=(CENTER_X + RADIUS_X + 1) {
            let (Ok(tx), Ok(ty)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            let t = Tile { x: tx, y: ty };
            if !map.in_bounds(t) {
                continue;
            }
            let dx = x - CENTER_X;
            let dy = y - CENTER_Y;
            if in_ellipse(dx, dy, RADIUS_X, RADIUS_Y) {
                map.set_terrain(t, Terrain::DeepWater);
            } else if in_ellipse(dx, dy, RADIUS_X + 1, RADIUS_Y + 1) {
                map.set_terrain(t, Terrain::Shallows);
            }
        }
    }

    // Any dry tile that touches shallows becomes sand.
    let mut shore = Vec::new();
    for y in 0..map.height() {
        for x in 0..map.width() {
            let t = Tile { x, y };
            if map.terrain(t).is_some_and(Terrain::is_water) {
                continue;
            }
            if touches_shallows(map, t) {
                shore.push(t);
            }
        }
    }
    for t in shore {
        map.set_terrain(t, Terrain::Sand);
    }
}

/// Integer ellipse test: `(dx/rx)^2 + (dy/ry)^2 <= 1` without floats.
fn in_ellipse(dx: i32, dy: i32, rx: i32, ry: i32) -> bool {
    dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry
}

/// True when one of the eight neighbours of `t` is shallows.
fn touches_shallows(map: &Map, t: Tile) -> bool {
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = t.x as i32 + dx;
            let ny = t.y as i32 + dy;
            let (Ok(nx), Ok(ny)) = (u16::try_from(nx), u16::try_from(ny)) else {
                continue;
            };
            if map.terrain(Tile { x: nx, y: ny }) == Some(Terrain::Shallows) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{Demo, demo_map};
    use hf_core::Tile;
    use hf_sim::Terrain;

    #[test]
    fn empty_demo_is_flat_grass() {
        let map = demo_map(Demo::Empty);
        assert_eq!((map.width(), map.height()), (40, 40));
        for y in 0..map.height() {
            for x in 0..map.width() {
                let t = Tile { x, y };
                assert_eq!(map.terrain(t), Some(Terrain::Grass));
                assert_eq!(map.elevation(t), Some(0));
            }
        }
    }

    #[test]
    fn demo_parse_recognizes_match_and_sprites() {
        assert_eq!(Demo::parse("terrain"), Demo::Terrain);
        assert_eq!(Demo::parse("empty"), Demo::Empty);
        assert_eq!(Demo::parse("sprites"), Demo::Sprites);
        assert_eq!(Demo::parse("match"), Demo::Match);
        assert_eq!(Demo::parse("pathing"), Demo::Pathing);
        assert_eq!(Demo::parse("economy"), Demo::Economy);
        assert_eq!(Demo::parse("build"), Demo::Build);
        assert_eq!(Demo::parse("fog"), Demo::Fog);
        assert_eq!(Demo::parse("factions"), Demo::Factions);
        assert_eq!(Demo::parse("something else"), Demo::Terrain);
    }

    #[test]
    fn economy_map_is_grass_with_dirt_patches() {
        let map = demo_map(Demo::Economy);
        assert_eq!((map.width(), map.height()), (48, 48));
        assert_eq!(map.terrain(Tile { x: 24, y: 24 }), Some(Terrain::Grass));
        assert_eq!(map.terrain(Tile { x: 10, y: 10 }), Some(Terrain::Dirt));
        assert_eq!(map.terrain(Tile { x: 20, y: 10 }), Some(Terrain::Dirt));
        assert_eq!(map.elevation(Tile { x: 10, y: 10 }), Some(0));
    }

    #[test]
    fn build_map_is_flat_grass_and_forty_eight_square() {
        let map = demo_map(Demo::Build);
        assert_eq!((map.width(), map.height()), (48, 48));
        assert_eq!(map.terrain(Tile { x: 12, y: 12 }), Some(Terrain::Grass));
        assert_eq!(map.terrain(Tile { x: 16, y: 14 }), Some(Terrain::Grass));
        assert_eq!(map.elevation(Tile { x: 24, y: 24 }), Some(0));
    }

    #[test]
    fn pathing_map_is_the_choke_point() {
        let map = demo_map(Demo::Pathing);
        assert_eq!((map.width(), map.height()), (60, 40));
        for y in 0..40u16 {
            let expected = if (18..=22).contains(&y) {
                Terrain::Grass
            } else {
                Terrain::Cliff
            };
            assert_eq!(map.terrain(Tile { x: 30, y }), Some(expected), "row {y}");
        }
        assert_eq!(map.terrain(Tile { x: 29, y: 20 }), Some(Terrain::Grass));
        assert_eq!(map.terrain(Tile { x: 31, y: 20 }), Some(Terrain::Grass));
    }

    #[test]
    fn match_demo_uses_the_sixty_four_square_terrain_map() {
        let map = demo_map(Demo::Match);
        assert_eq!((map.width(), map.height()), (64, 64));
        assert_eq!(map.terrain(Tile { x: 16, y: 46 }), Some(Terrain::DeepWater));
        assert_eq!(map.terrain(Tile { x: 22, y: 20 }), Some(Terrain::Grass));
    }

    #[test]
    fn terrain_demo_has_all_features() {
        let map = demo_map(Demo::Terrain);
        assert_eq!((map.width(), map.height()), (64, 64));
        let tile = |x, y| Tile { x, y };

        // Dirt patch and sand strip.
        assert_eq!(map.terrain(tile(4, 4)), Some(Terrain::Dirt));
        assert_eq!(map.terrain(tile(13, 11)), Some(Terrain::Dirt));
        assert_eq!(map.terrain(tile(30, 4)), Some(Terrain::Sand));

        // Snow block, elevation rising towards the north.
        assert_eq!(map.terrain(tile(48, 0)), Some(Terrain::Snow));
        assert_eq!(map.elevation(tile(48, 0)), Some(6));
        assert_eq!(map.elevation(tile(48, 9)), Some(3));

        // Lake: deep water, shallows ring and sand shore.
        assert_eq!(map.terrain(tile(16, 46)), Some(Terrain::DeepWater));
        assert_eq!(map.terrain(tile(16, 40)), Some(Terrain::Shallows));
        assert_eq!(map.terrain(tile(16, 39)), Some(Terrain::Sand));

        // Two-tile-wide road on the diagonal.
        assert_eq!(map.terrain(tile(6, 6)), Some(Terrain::Road));
        assert_eq!(map.terrain(tile(7, 6)), Some(Terrain::Road));
        assert_eq!(map.terrain(tile(40, 40)), Some(Terrain::Road));

        // Hills: elevation 4 at the centre, 1 on the outer ring.
        assert_eq!(map.elevation(tile(46, 40)), Some(4));
        assert_eq!(map.elevation(tile(24, 24)), Some(4));
        assert_eq!(map.elevation(tile(49, 40)), Some(1));
    }
}
