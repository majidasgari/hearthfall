//! Player colour palettes (normal and Okabe-Ito colour-blind).

use macroquad::prelude::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerColour {
    Normal,
    ColourBlind,
}
#[rustfmt::skip]
const PLAYER_PALETTES: [[Color; 8]; 2] = [
    [Color::new(0.25, 0.45, 0.95, 1.0), Color::new(0.90, 0.25, 0.20, 1.0), Color::new(0.25, 0.75, 0.30, 1.0), Color::new(0.95, 0.85, 0.25, 1.0), Color::new(0.25, 0.80, 0.85, 1.0), Color::new(0.65, 0.35, 0.85, 1.0), Color::new(0.95, 0.55, 0.20, 1.0), Color::new(0.95, 0.55, 0.75, 1.0)],
    [Color::new(0.0, 0.45, 0.70, 1.0), Color::new(0.84, 0.37, 0.0, 1.0), Color::new(0.0, 0.62, 0.45, 1.0), Color::new(0.94, 0.89, 0.26, 1.0), Color::new(0.34, 0.71, 0.91, 1.0), Color::new(0.80, 0.47, 0.65, 1.0), Color::new(0.9, 0.6, 0.0, 1.0), Color::new(0.35, 0.35, 0.35, 1.0)],
];

/// Player colour for `player` (0..=7) in `palette`; players 8.. repeat modulo 8.
pub fn player_colour(palette: PlayerColour, player: u8) -> Color {
    let row = usize::from(palette == PlayerColour::ColourBlind);
    PLAYER_PALETTES[row][usize::from(player % 8)]
}

#[cfg(test)]
#[test]
fn player_palettes_are_pairwise_distinct_and_cycle() {
    for palette in [PlayerColour::Normal, PlayerColour::ColourBlind] {
        for a in 0u8..8 {
            for b in a + 1..8 {
                let (ca, cb) = (player_colour(palette, a), player_colour(palette, b));
                let delta = (ca.r - cb.r).abs() + (ca.g - cb.g).abs() + (ca.b - cb.b).abs();
                assert!(delta > 0.25, "{palette:?} {a}/{b} delta {delta}");
            }
        }
        for p in 0u8..24 {
            assert_eq!(player_colour(palette, p), player_colour(palette, p % 8));
        }
    }
}
