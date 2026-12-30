//! Fast local check for shore-only Harbor placement.

use hf_core::{PlayerId, Tile};
use hf_sim::path::PassGrid;
use hf_sim::{Terrain, World};

/// Knowledge context for the shore placement check.
pub(crate) struct ShoreView<'a> {
    pub world: &'a World,
    pub player: PlayerId,
    pub use_fog: bool,
}

/// Exact local form of the shore-only placement rule, using prebuilt grids.
pub(crate) fn shore_placeable(
    view: &ShoreView<'_>,
    water: &PassGrid,
    land: &PassGrid,
    tx: u16,
    ty: u16,
    w: i32,
    h: i32,
) -> bool {
    let (world, player, use_fog) = (view.world, view.player, view.use_fog);
    let (x0, y0) = (i32::from(tx), i32::from(ty));
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                return false;
            };
            let tile = Tile { x, y };
            if !world.map.terrain(tile).is_some_and(Terrain::is_water)
                || !water.get(tile)
                || crate::fog_view::building_at_known(world, player, use_fog, tile).is_some()
            {
                return false;
            }
        }
    }
    let mut touches_land = false;
    for y in y0 - 1..=y0 + h {
        for x in x0 - 1..=x0 + w {
            let inside = x0 <= x && x < x0 + w && y0 <= y && y < y0 + h;
            if inside {
                continue;
            }
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            if land.get(Tile { x, y }) {
                touches_land = true;
            }
        }
    }
    touches_land
}
