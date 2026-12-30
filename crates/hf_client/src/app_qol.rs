//! `--demo qol` setup: a hall with a training queue, a selected ranged unit
//! showing its range circle, and the production overlay open.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, Map, Terrain, World};

use crate::app::App;

/// The QoL demo world plus the ids the script and selection need.
pub struct QolSetup {
    pub session: LocalSession,
    pub hall: Option<EntityId>,
    pub ranged: Option<EntityId>,
}

/// 48x48 open grass map for the QoL demo.
pub fn qol_map() -> Map {
    Map::new(48, 48, Terrain::Grass)
}

/// Spawns player 0's hall and a bowman near it, with a large stockpile so the
/// hall can train settlers for the queue overlay.
pub fn qol_setup() -> QolSetup {
    let owner = PlayerId(0);
    let mut world = World::new(31);
    world.map = qol_map();
    world.players[owner.index()].resources = [3_000_000; 4];
    let hall = world
        .data
        .building_key("hall")
        .and_then(|def| world.spawn_building(def, owner, Tile { x: 10, y: 10 }));
    let ranged = world
        .data
        .unit_key("bowman")
        .and_then(|def| world.spawn_unit(def, owner, Pos::new(17_500, 13_500)));
    let session = LocalSession::new(Game::from_world(world), owner);
    QolSetup {
        session,
        hall,
        ranged,
    }
}

impl App {
    /// First tick of turn 0: queues three settlers in the demo hall so the
    /// production panel has items with remaining ticks.
    pub(crate) fn script_qol(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != crate::app::Demo::Qol
            || self.scripted_first
            || turn != 0
            || tick_in_turn != 0
        {
            return;
        }
        self.scripted_first = true;
        let Some(hall) = self.qol_hall else {
            return;
        };
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let Some(def) = session.world().data.unit_key("settler") else {
            return;
        };
        session.submit(vec![Command::Train {
            building: hall,
            def,
            count: 3,
        }]);
    }
}
