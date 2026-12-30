//! Network glue for the client app: message pumping, chat and the desync dump hook.

use hf_core::Tile;
use hf_net::protocol::{ChatScope, ClientMsg, ServerMsg};
use hf_net::session::NetSession;

use crate::app::{App, Demo};
use crate::camera::Camera;
use crate::client_session::{ClientSession, SessionStep};
use crate::timing::FixedClock;

impl App {
    /// Builds the game view around an already-started network session.
    pub fn from_net(session: NetSession, seed: u64, names: Vec<String>, chat: Vec<String>) -> Self {
        let mut app = App::new(Demo::Terrain);
        let map = session.world().map.clone();
        let replay_meta = crate::app_persist::ReplayMeta::canonical(session.world(), seed);
        let mut camera = Camera::new(0.0, 0.0);
        camera.focus_tile(Tile {
            x: map.width() / 2,
            y: map.height() / 2,
        });
        app.map = map;
        app.camera = camera;
        app.session = Some(ClientSession::Net(session));
        app.net_names = names;
        app.net_chat = chat;
        app.selection = crate::selection::Selection::default();
        app.selected = None;
        app.hover = None;
        app.selected_building = None;
        app.placement = crate::placement::Placement::default();
        app.positions = crate::render::entities::Positions::default();
        app.pings = Default::default();
        app.last_seen = Default::default();
        app.clock = FixedClock::new();
        app.desync = None;
        app.replay_meta = replay_meta;
        app
    }

    /// Drains server messages when the session is networked and records chat lines.
    pub(crate) fn pump_net(&mut self) {
        let Some(net) = self.session.as_mut().and_then(ClientSession::as_net_mut) else {
            return;
        };
        let messages = net.client_mut().poll();
        if messages.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        for message in &messages {
            if let ServerMsg::Chat { from, text, .. } = message {
                let name = self
                    .net_names
                    .get(usize::from(*from))
                    .filter(|name| !name.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("slot {from}"));
                lines.push(format!("{name}: {text}"));
            }
        }
        net.handle_messages(messages);
        self.net_chat.extend(lines);
        if self.net_chat.len() > 200 {
            let excess = self.net_chat.len() - 200;
            self.net_chat.drain(..excess);
        }
    }

    /// Handles a non-running session tick (waiting, desync or end of match).
    pub(crate) fn note_session_step(&mut self, step: SessionStep) {
        if let SessionStep::Desync(turn) = step
            && self.desync.is_none()
        {
            self.desync = Some(turn);
            if let Some(session) = self.session.as_ref() {
                crate::net_play::write_desync_dump(session.world(), turn, session.local_player().0);
            }
        }
    }

    /// Sends a public chat line when the session is networked.
    pub fn send_chat(&mut self, text: &str) {
        let Some(net) = self.session.as_mut().and_then(ClientSession::as_net_mut) else {
            return;
        };
        let message = ClientMsg::Chat {
            scope: ChatScope::All,
            text: text.to_owned(),
        };
        // A closed connection is reported through the message channel; ignoring the
        // send error here keeps the UI loop free of network error handling.
        let _ = net.client_mut().send(&message);
    }

    /// Last measured round-trip time to the server in milliseconds (0 when local).
    pub fn ping_ms(&self) -> u32 {
        self.session
            .as_ref()
            .and_then(ClientSession::as_net)
            .map_or(0, |net| net.client().ping_ms())
    }
}
