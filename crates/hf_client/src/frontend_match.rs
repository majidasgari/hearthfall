//! Match start and settings application for the frontend (split for the line limit).

use super::*;
use crate::net_play::net_game;

impl Frontend {
    /// Builds the shared match world and the network session when the server starts.
    pub(super) fn begin_match(&mut self, seed: u64) -> Option<App> {
        let conn = self.conn.take()?;
        let names = self
            .lobby
            .as_ref()
            .map(|state| {
                state
                    .slots
                    .iter()
                    .map(|slot| slot.name.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let len = self.chat.len();
        let recent = self.chat[len.saturating_sub(8)..].to_vec();
        let game = net_game(seed);
        let session = NetSession::new(game, conn.slot, NET_INPUT_DELAY, conn.client);
        self.lobby = None;
        self.chat.clear();
        self.chat_input.clear();
        self.chat_focused = false;
        let mut app = App::from_net(session, seed, names, recent);
        self.apply_settings(&mut app);
        Some(app)
    }

    /// Copies the frontend's current settings into a freshly created app.
    pub(super) fn apply_settings(&self, app: &mut App) {
        app.settings = self.settings.clone();
        app.hotkeys = self.settings.hotkeys.clone();
    }
}
