//! Vision-grid helpers on [`World`] (task 10.1).
//!
//! `World::step` refreshes the per-player grids in `systems::vision`; these
//! helpers read the grid and provide the test-side reveal.

use hf_core::{PlayerId, Tile};

use crate::world::World;

impl World {
    /// True when `t` is currently visible (grid value `2`) to `p`.
    pub fn is_visible(&self, p: PlayerId, t: Tile) -> bool {
        self.vision_state(p, t) == 2
    }

    /// True when `t` has been seen at least once (grid value `1` or `2`) by `p`.
    pub fn is_explored(&self, p: PlayerId, t: Tile) -> bool {
        self.vision_state(p, t) >= 1
    }

    /// Marks every tile within `radius` (Chebyshev) of `center` as visible (`2`)
    /// for `p`, allocating an empty vision grid when the player has none yet.
    ///
    /// Test helper: it never downgrades an existing value, so a tile keeps `2`
    /// until a real vision pass runs.
    pub fn reveal_owner_tiles(&mut self, p: PlayerId, center: Tile, radius: i32) {
        let width = usize::from(self.map.width());
        let height = usize::from(self.map.height());
        let len = width * height;
        let Some(player) = self.players.get_mut(p.index()) else {
            return;
        };
        if player.vision.len() != len {
            player.vision = vec![0; len];
        }
        if len == 0 {
            return;
        }
        let r = i64::from(radius.max(0));
        let cx = i64::from(center.x);
        let cy = i64::from(center.y);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(width as i64 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(height as i64 - 1);
        for y in y0..=y1 {
            let row = y as usize * width;
            for x in x0..=x1 {
                let cell = &mut player.vision[row + x as usize];
                if *cell < 2 {
                    *cell = 2;
                }
            }
        }
    }

    /// Raw vision value (`0`, `1` or `2`) of `t` for `p`; `0` when the player or
    /// the grid does not cover `t`.
    fn vision_state(&self, p: PlayerId, t: Tile) -> u8 {
        let width = usize::from(self.map.width());
        let height = usize::from(self.map.height());
        let Some(player) = self.player(p) else {
            return 0;
        };
        if player.vision.len() != width * height {
            return 0;
        }
        let x = usize::from(t.x);
        let y = usize::from(t.y);
        if x >= width || y >= height {
            return 0;
        }
        player.vision[y * width + x]
    }
}
