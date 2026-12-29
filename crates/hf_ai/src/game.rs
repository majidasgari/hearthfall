//! The game shell: the simulation world plus the slot where AI thinking runs.

use hf_core::PlayerId;
use hf_core::consts::PLAYER_MAX;
use hf_sim::{Command, SimEvent, World};

/// Ticks between two thinking passes of one AI player.
const AI_THINK_TICKS: u32 = 10;

/// One match: the simulation world and, later, per-player AI state.
pub struct Game {
    pub world: World,
}

impl Game {
    /// Creates a game with a fresh world for `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            world: World::new(seed),
        }
    }

    /// Wraps an existing world (used by local sessions and tests).
    pub fn from_world(world: World) -> Self {
        Self { world }
    }

    /// Runs the AI thinking hooks, then advances the world by one tick.
    ///
    /// Every 10 ticks one player slot gets a thinking pass, staggered by slot:
    /// slot `p` thinks on ticks with `tick % 10 == p`. Slots 8 and 9 do not
    /// exist, so those ticks run no AI at all. No AI exists yet; [`Game::think`]
    /// is the hook later milestones fill in.
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>) {
        self.think();
        self.world.step(cmds, events);
    }

    /// Checksum of the simulation state (the AI state is not part of it yet).
    pub fn checksum(&self) -> u64 {
        self.world.checksum()
    }

    /// Runs the thinking pass for the one player scheduled on this tick.
    fn think(&mut self) {
        let offset = self.world.tick % AI_THINK_TICKS;
        if offset >= PLAYER_MAX as u32 {
            return;
        }
        let player = PlayerId(offset as u8);
        // No AI yet: later milestones look up `player`'s AI state here and feed
        // its commands into the same `World::step` below.
        self.think_player(player);
    }

    /// One player's AI pass; deliberately empty until the AI milestone.
    fn think_player(&mut self, _player: PlayerId) {}

    /// World tick, exposed so callers can inspect the match clock.
    pub fn tick(&self) -> u32 {
        self.world.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_builds_a_world_with_the_same_seed_checksum() {
        assert_eq!(Game::new(7).checksum(), Game::new(7).checksum());
        assert_ne!(Game::new(1).checksum(), Game::new(2).checksum());
        assert_eq!(Game::new(7).world.data.unit_count(), 54);
        assert_eq!(Game::new(7).tick(), 0);
    }

    #[test]
    fn from_world_keeps_state_and_step_advances_it() {
        let world = World::new(3);
        let checksum = world.checksum();
        let mut game = Game::from_world(world);
        assert_eq!(game.checksum(), checksum);

        let mut events = Vec::new();
        game.step(&[], &mut events);
        assert_eq!(game.tick(), 1);
        assert_ne!(game.checksum(), checksum);
        assert!(events.is_empty());
    }
}
