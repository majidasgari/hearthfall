//! Per-player state stored in the simulation world.

use hf_core::DefId;
use hf_core::PlayerId;
use serde::{Deserialize, Serialize};

/// Starting stockpile in thousandths: food, timber, gold, stone.
const STARTING_RESOURCES: [i64; 4] = [200_000, 200_000, 100_000, 200_000];

/// One player's state. Resource amounts are in thousandths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    /// Team number; players on the same team are allied (task 12.1). Defaults to
    /// the player's slot index so every player starts on their own team.
    pub team: u8,
    /// Chosen faction definition, if any (task 15.1).
    pub faction: Option<DefId>,
    pub active: bool,
    pub resources: [i64; 4],
    /// Current era; every player starts in Era I (Founding).
    pub era: u8,
    /// Researched technologies, sorted ascending by [`DefId`].
    pub techs: Vec<DefId>,
    /// Maximum population allowed for this player.
    pub pop_limit: u16,
    /// Fog of war over the map, row-major `y * map_width + x`: `0` unexplored,
    /// `1` explored, `2` visible. Empty until the first vision pass.
    pub vision: Vec<u8>,
    /// Relics deposited in this player's Abbeys (task 14.2).
    pub relics: u8,
    /// True after the faction's free first Abbey technology was used (task 15.1).
    pub free_abbey_tech_used: bool,
    /// Gathering drop multiplier in permille (1000 = normal, Brutal AI = 1200).
    #[serde(default = "default_harvest_bonus_permille")]
    pub harvest_bonus_permille: u32,
}

fn default_harvest_bonus_permille() -> u32 {
    1000
}

impl Player {
    /// Creates a player with the default stockpile.
    ///
    /// Players with ids `0..=7` are active; other ids (including nature) start
    /// inactive.
    pub fn new(id: PlayerId) -> Self {
        Self {
            id,
            team: id.0,
            faction: None,
            active: id.is_player(),
            resources: STARTING_RESOURCES,
            era: 1,
            techs: Vec::new(),
            pop_limit: 200,
            vision: Vec::new(),
            relics: 0,
            free_abbey_tech_used: false,
            harvest_bonus_permille: 1000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_player_values_and_active_flag() {
        let player = Player::new(PlayerId(0));
        assert_eq!(player.id, PlayerId(0));
        assert!(player.active);
        assert_eq!(player.resources, [200_000, 200_000, 100_000, 200_000]);
        assert!(player.vision.is_empty());

        for raw in 0u8..=7 {
            assert!(Player::new(PlayerId(raw)).active, "id {raw} is a player");
        }
        assert!(Player::new(PlayerId(7)).active);
    }

    #[test]
    fn new_player_inactive_for_non_players() {
        for raw in [8u8, 9, 100, 254, 255] {
            let player = Player::new(PlayerId(raw));
            assert_eq!(player.id, PlayerId(raw));
            assert!(!player.active, "id {raw} is not a player");
            assert_eq!(player.resources, [200_000, 200_000, 100_000, 200_000]);
        }
        assert!(!Player::new(PlayerId::NATURE).active);
    }

    #[test]
    fn player_postcard_roundtrip() {
        let player = Player::new(PlayerId(3));
        let bytes = postcard::to_allocvec(&player).expect("serialize player");
        let restored: Player = postcard::from_bytes(&bytes).expect("deserialize player");
        assert_eq!(restored, player);
    }

    #[test]
    fn vision_grid_roundtrips_with_the_player() {
        let mut player = Player::new(PlayerId(2));
        assert!(player.vision.is_empty());
        player.vision = vec![0, 1, 2, 2, 1, 0, 2, 0];
        let bytes = postcard::to_allocvec(&player).expect("serialize player");
        let restored: Player = postcard::from_bytes(&bytes).expect("deserialize player");
        assert_eq!(restored, player);
        assert_eq!(restored.vision, vec![0, 1, 2, 2, 1, 0, 2, 0]);
    }
}
