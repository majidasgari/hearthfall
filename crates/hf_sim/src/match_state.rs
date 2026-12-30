//! Victory, game-mode and match-settings state (phase 19).

use hf_core::{PlayerId, Tile};
use serde::{Deserialize, Serialize};

use crate::event::SimEvent;
use crate::world::World;

/// Every supported victory condition (SPEC 5.9).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VictoryCondition {
    #[default]
    Conquest,
    Monument,
    Relics,
    Timed,
    ScoreTarget,
    Crown,
    Hilltop,
}

/// Every supported game mode (SPEC 5.9).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode {
    #[default]
    Skirmish,
    Abundance,
    HeadStart,
    Nomad,
    Crown,
}

/// Lobby options that configure one match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSettings {
    pub speed_permille: u32,
    pub population: u16,
    pub map: String,
    pub map_size: u16,
    pub start_era: u8,
    pub end_era: u8,
    pub mode: GameMode,
    pub victory: VictoryCondition,
    pub reveal_map: bool,
    pub lock_teams: bool,
    pub treaty_minutes: u8,
    pub cheats: bool,
    pub time_limit_minutes: u16,
    pub score_target: u32,
    pub teams: Vec<u8>,
}

impl Default for MatchSettings {
    fn default() -> Self {
        Self {
            speed_permille: 1000,
            population: 200,
            map: "default".to_owned(),
            map_size: 64,
            start_era: 1,
            end_era: 4,
            mode: GameMode::Skirmish,
            victory: VictoryCondition::Conquest,
            reveal_map: false,
            lock_teams: false,
            treaty_minutes: 0,
            cheats: false,
            time_limit_minutes: 0,
            score_target: 0,
            teams: Vec::new(),
        }
    }
}

/// Whether the match is still running or has ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameState {
    #[default]
    Running,
    Ended {
        winner: Option<PlayerId>,
        condition: VictoryCondition,
    },
}

/// Per-match victory bookkeeping (phase 19).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VictoryState {
    pub condition: VictoryCondition,
    pub time_limit_ticks: u32,
    pub score_target: u32,
    pub monument_hold_ticks: u32,
    pub relics_hold_ticks: u32,
    pub hill_hold_ticks: u32,
    pub hill_center: Tile,
    pub hill_radius: u16,
    pub hold: [u32; 8],
    pub hill_holder: Option<PlayerId>,
}

impl VictoryState {
    /// Standard hold timers and a centred hill for a new world.
    pub(crate) fn standard() -> Self {
        Self {
            condition: VictoryCondition::Conquest,
            time_limit_ticks: 0,
            score_target: 0,
            monument_hold_ticks: MONUMENT_HOLD_TICKS,
            relics_hold_ticks: RELICS_HOLD_TICKS,
            hill_hold_ticks: HILL_HOLD_TICKS,
            hill_center: Tile { x: 32, y: 32 },
            hill_radius: HILL_RADIUS,
            hold: [0; 8],
            hill_holder: None,
        }
    }
}

/// Default monument/relic hold is 10 minutes at 20 ticks per second.
pub const MONUMENT_HOLD_TICKS: u32 = 12_000;
/// Default relic hold is 10 minutes.
pub const RELICS_HOLD_TICKS: u32 = 12_000;
/// Default hilltop hold is 3 minutes.
pub const HILL_HOLD_TICKS: u32 = 3_600;
/// Ticks per lobby minute (20 ticks/s * 60 s).
pub const TICKS_PER_MINUTE: u32 = 1_200;
/// Default hill radius in tiles around the map centre.
pub const HILL_RADIUS: u16 = 4;

/// Per-player statistics collected during a match (SPEC 5.8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub units_trained: u32,
    pub kills: u32,
    pub losses: u32,
    pub damage_dealt: u32,
    pub resources_gathered: [i64; 4],
    pub buildings_built: u32,
    pub buildings_lost: u32,
    pub techs: u32,
    pub pop_peak: u16,
    pub relics: u8,
}

impl PlayerStats {
    /// Military score: kills * 20 + damage / 50.
    pub fn military(&self) -> u32 {
        self.kills
            .saturating_mul(20)
            .saturating_add(self.damage_dealt / 50)
    }

    /// Economy score: gathered / 2000 + buildings * 30.
    pub fn economy(&self) -> u32 {
        let gathered: i64 = self.resources_gathered.iter().copied().sum();
        let gathered_score = u32::try_from((gathered / 2000).max(0)).unwrap_or(u32::MAX);
        gathered_score.saturating_add(self.buildings_built.saturating_mul(30))
    }

    /// Technology score: techs * 40.
    pub fn technology(&self) -> u32 {
        self.techs.saturating_mul(40)
    }

    /// Society score: pop_peak * 2 + relics * 50.
    pub fn society(&self) -> u32 {
        u32::from(self.pop_peak)
            .saturating_mul(2)
            .saturating_add(u32::from(self.relics).saturating_mul(50))
    }

    /// Total score: military + economy + technology + society.
    pub fn score(&self) -> u32 {
        self.military()
            .saturating_add(self.economy())
            .saturating_add(self.technology())
            .saturating_add(self.society())
    }
}

impl World {
    /// True while the match is running.
    pub fn is_running(&self) -> bool {
        matches!(self.state, GameState::Running)
    }

    /// Ends the match with `winner` and `condition`, emitting `Victory` once.
    pub(crate) fn end_match(
        &mut self,
        winner: Option<PlayerId>,
        condition: VictoryCondition,
        events: &mut Vec<SimEvent>,
    ) {
        if !self.is_running() {
            return;
        }
        self.state = GameState::Ended { winner, condition };
        events.push(SimEvent::Victory { winner, condition });
    }
}
