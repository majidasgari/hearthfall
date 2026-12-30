//! AI difficulty levels and the timing/economy knobs they control.

use serde::{Deserialize, Serialize};

/// The five computer-opponent skill levels (SPEC section 7).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AiDifficulty {
    Novice,
    Easy,
    Standard,
    Hard,
    Brutal,
}

impl AiDifficulty {
    /// Every difficulty in ascending order of skill.
    pub const ALL: [AiDifficulty; 5] = [
        AiDifficulty::Novice,
        AiDifficulty::Easy,
        AiDifficulty::Standard,
        AiDifficulty::Hard,
        AiDifficulty::Brutal,
    ];

    /// Ticks between two thinking passes of this AI (all multiples of 10).
    pub fn think_interval_ticks(self) -> u32 {
        match self {
            AiDifficulty::Novice => 80,
            AiDifficulty::Easy => 50,
            AiDifficulty::Standard => 30,
            AiDifficulty::Hard => 20,
            AiDifficulty::Brutal => 10,
        }
    }

    /// Delay in ticks before reacting to attacks and scouting information.
    pub fn reaction_ticks(self) -> u32 {
        match self {
            AiDifficulty::Novice => 200,
            AiDifficulty::Easy => 120,
            AiDifficulty::Standard => 60,
            AiDifficulty::Hard => 30,
            AiDifficulty::Brutal => 10,
        }
    }

    /// True when this AI is limited to what its player can currently see.
    /// Only Brutal ignores the fog of war.
    pub fn use_fog(self) -> bool {
        !matches!(self, AiDifficulty::Brutal)
    }

    /// Gathering yield multiplier in permille. Only Brutal gets a bonus.
    pub fn harvest_bonus_permille(self) -> u32 {
        match self {
            AiDifficulty::Brutal => 1200,
            AiDifficulty::Novice
            | AiDifficulty::Easy
            | AiDifficulty::Standard
            | AiDifficulty::Hard => 1000,
        }
    }

    /// Skill level `0..=4`, used for build-order strictness and micro.
    pub fn skill(self) -> u8 {
        match self {
            AiDifficulty::Novice => 0,
            AiDifficulty::Easy => 1,
            AiDifficulty::Standard => 2,
            AiDifficulty::Hard => 3,
            AiDifficulty::Brutal => 4,
        }
    }

    /// Stable lowercase key used by `ai_match` and the build-order tables.
    pub fn key(self) -> &'static str {
        match self {
            AiDifficulty::Novice => "novice",
            AiDifficulty::Easy => "easy",
            AiDifficulty::Standard => "standard",
            AiDifficulty::Hard => "hard",
            AiDifficulty::Brutal => "brutal",
        }
    }

    /// Parses [`AiDifficulty::key`] back into a difficulty.
    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "novice" => Some(AiDifficulty::Novice),
            "easy" => Some(AiDifficulty::Easy),
            "standard" => Some(AiDifficulty::Standard),
            "hard" => Some(AiDifficulty::Hard),
            "brutal" => Some(AiDifficulty::Brutal),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_roundtrip() {
        for difficulty in AiDifficulty::ALL {
            assert_eq!(AiDifficulty::from_key(difficulty.key()), Some(difficulty));
        }
        assert_eq!(AiDifficulty::from_key(""), None);
        assert_eq!(AiDifficulty::from_key("Standard"), None);
    }
}
