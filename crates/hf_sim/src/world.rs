//! The complete simulation world: tick, RNG, entities and players.

use serde::{Deserialize, Serialize};

use hf_core::consts::PLAYER_MAX;
use hf_core::{Pcg32, PlayerId};

use crate::apply;
use crate::checksum;
use crate::command::Command;
use crate::event::SimEvent;
use crate::map::{Map, Terrain};
use crate::player::Player;
use crate::store::EntityStore;

/// Fixed PCG32 stream used by every world.
const WORLD_STREAM: u64 = 0x4846_4641_4c4c;

/// Everything that defines the simulation state and gets checksummed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub tick: u32,
    pub rng: Pcg32,
    pub entities: EntityStore,
    pub players: Vec<Player>,
    pub map: Map,
}

impl World {
    /// Creates an empty world with a seeded RNG and eight players.
    pub fn new(seed: u64) -> Self {
        Self {
            tick: 0,
            rng: Pcg32::new(seed, WORLD_STREAM),
            entities: EntityStore::new(),
            players: (0..PLAYER_MAX)
                .map(|index| Player::new(PlayerId(index as u8)))
                .collect(),
            map: Map::new(64, 64, Terrain::Grass),
        }
    }

    /// Applies one tick's commands in order and advances the tick counter.
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>) {
        for (issuer, cmd) in cmds {
            apply::apply_command(self, *issuer, cmd, events);
        }
        self.tick = self.tick.wrapping_add(1);
    }

    /// FNV-1a 64 over the postcard encoding of the whole world.
    pub fn checksum(&self) -> u64 {
        checksum::checksum(self)
    }

    /// Returns the player with this id, if it is one of the eight player slots.
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id.index())
    }
}
