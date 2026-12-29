//! Scripted order helpers for the match, pathing and economy demos.

use hf_core::{EntityId, Pos};
use hf_sim::Command;

use crate::app::App;

impl App {
    /// Queues a Move for the six demo settlers; does nothing without them.
    pub(crate) fn submit_settlers(&mut self, to: Pos) {
        let units = self.settler_ids.clone();
        self.submit_move(units, to);
    }

    /// Queues one Move for `units`; does nothing for an empty list or no session.
    pub(crate) fn submit_move(&mut self, units: Vec<EntityId>, to: Pos) {
        if units.is_empty() {
            return;
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.submit(vec![Command::Move {
            units,
            to,
            queue: false,
        }]);
    }

    /// Queues the economy demo's scripted Gather commands for the next local bundle.
    pub(crate) fn submit_economy_orders(&mut self) {
        let commands: Vec<Command> = self
            .economy_orders
            .iter()
            .map(|(units, target)| Command::Gather {
                units: units.clone(),
                target: *target,
                queue: false,
            })
            .collect();
        if commands.is_empty() {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            session.submit(commands);
        }
    }
}
