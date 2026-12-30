//! Frontend state machine: main menu, skirmish setup and the multiplayer lobby.
//!
//! The frontend owns the lobby connection and the optional in-process relay while the
//! user is in the menu/lobby; when the host starts the match it builds the shared
//! starting world, wraps the connection in a [`hf_net::session::NetSession`] and hands
//! an [`App`] back to the main loop.

use std::time::Duration;

use hf_net::client::NetClient;
use hf_net::lan::{DiscoveryHandle, advertise};
use hf_net::protocol::{ChatScope, ClientMsg, DEFAULT_PORT, LobbyState, RejectReason, ServerMsg};
use hf_net::server::{ServerHandle, start_server};
use hf_net::session::NetSession;
use macroquad::prelude::{Color, KeyCode, draw_text, is_key_pressed};

use crate::app::App;
use crate::net_play::{NET_INPUT_DELAY, data_hash_or_zero};
use crate::screens::{load, lobby, menu, options, setup};
use crate::settings::Settings;

#[path = "frontend_match.rs"]
mod frontend_match;

/// Number of chat lines kept in memory (the lobby draws the last 8).
const MAX_CHAT_LINES: usize = 200;

/// A top-level screen the menu asks the main loop to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Editor,
    Campaign,
}

/// Which frontend screen is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Setup,
    Lobby,
    Options,
    Load,
}

/// An open lobby connection and the slot the server assigned to it.
struct LobbyConn {
    client: NetClient,
    slot: u8,
}

/// Menu/setup/lobby state plus the live lobby connection and hosted relay.
pub struct Frontend {
    pub screen: Screen,
    pub menu: menu::MenuState,
    pub setup: setup::SetupState,
    pub options: options::OptionsState,
    /// Current settings shared with the app and audio system.
    pub settings: Settings,
    conn: Option<LobbyConn>,
    server: Option<ServerHandle>,
    discovery: Option<DiscoveryHandle>,
    lobby: Option<LobbyState>,
    chat: Vec<String>,
    chat_input: String,
    chat_focused: bool,
    start_seed: Option<u64>,
    seed_override: Option<u64>,
    load: Option<load::LoadState>,
    launch: Option<Launch>,
}

impl Default for Frontend {
    fn default() -> Self {
        Self::new()
    }
}

impl Frontend {
    /// Creates the frontend on the main menu.
    pub fn new() -> Self {
        let (settings, error) = Settings::load();
        let mut options = options::OptionsState::new();
        options.settings = settings.clone();
        options.error = error;
        Self {
            screen: Screen::Menu,
            menu: menu::MenuState::default(),
            setup: setup::SetupState::default(),
            options,
            settings,
            conn: None,
            server: None,
            discovery: None,
            lobby: None,
            chat: Vec::new(),
            chat_input: String::new(),
            chat_focused: false,
            start_seed: None,
            seed_override: None,
            load: None,
            launch: None,
        }
    }

    /// Opens the Options screen directly (`--demo options`).
    pub fn open_options(&mut self) {
        self.screen = Screen::Options;
    }

    /// Overrides the skirmish start seed (`--seed N`).
    pub fn set_seed_override(&mut self, seed: Option<u64>) {
        self.seed_override = seed;
    }

    /// Takes a pending top-level screen request from the menu.
    pub fn take_launch(&mut self) -> Option<Launch> {
        self.launch.take()
    }

    /// Draws and handles the current frontend screen; returns an app when a game starts.
    pub fn frame(&mut self, vp: (f32, f32)) -> Option<App> {
        match self.screen {
            Screen::Menu => self.menu_frame(vp),
            Screen::Setup => self.setup_frame(vp),
            Screen::Lobby => self.lobby_frame(vp),
            Screen::Options => self.options_frame(vp),
            Screen::Load => self.load_frame(vp),
        }
    }

    fn menu_frame(&mut self, vp: (f32, f32)) -> Option<App> {
        match menu::draw_and_input(&mut self.menu, vp) {
            menu::MenuAction::PlaySkirmish => self.screen = Screen::Setup,
            menu::MenuAction::Host => self.host(DEFAULT_PORT),
            menu::MenuAction::Join(address) => self.join(&address),
            menu::MenuAction::RefreshLan => {
                let hosts = hf_net::lan::browse(Duration::from_millis(400));
                self.menu.lan = hosts
                    .into_iter()
                    .map(|host| {
                        (
                            format!("{} @ {}", host.name, host.addr),
                            format!("{}:{}", host.addr, host.port),
                        )
                    })
                    .collect();
                self.menu.error = if self.menu.lan.is_empty() {
                    Some("no LAN hosts found".to_owned())
                } else {
                    None
                };
            }
            menu::MenuAction::Options => self.screen = Screen::Options,
            menu::MenuAction::Load => {
                self.load = Some(load::LoadState::new(std::path::Path::new("saves")));
                self.screen = Screen::Load;
            }
            menu::MenuAction::Replays => {
                let mut app = App::from_replays(None);
                self.apply_settings(&mut app);
                return Some(app);
            }
            menu::MenuAction::Campaign => self.launch = Some(Launch::Campaign),
            menu::MenuAction::Editor => self.launch = Some(Launch::Editor),
            menu::MenuAction::Quit => std::process::exit(0),
            menu::MenuAction::None => {}
        }
        None
    }

    fn options_frame(&mut self, vp: (f32, f32)) -> Option<App> {
        let action = options::draw_and_input(&mut self.options, vp);
        self.settings = self.options.settings.clone();
        if action == options::OptionsAction::Back {
            self.screen = Screen::Menu;
        }
        None
    }

    fn load_frame(&mut self, vp: (f32, f32)) -> Option<App> {
        let Some(state) = self.load.as_mut() else {
            self.screen = Screen::Menu;
            return None;
        };
        match load::draw_and_input(state, vp) {
            load::LoadAction::None => None,
            load::LoadAction::Back => {
                self.load = None;
                self.screen = Screen::Menu;
                None
            }
            load::LoadAction::Load(path) => match hf_net::save::read_save(&path) {
                Ok(save) => {
                    self.load = None;
                    self.screen = Screen::Menu;
                    let mut app = App::from_save(save, 0);
                    self.apply_settings(&mut app);
                    Some(app)
                }
                Err(error) => {
                    state.error = Some(format!("Cannot load save: {error}"));
                    None
                }
            },
        }
    }

    fn setup_frame(&mut self, vp: (f32, f32)) -> Option<App> {
        match setup::draw_and_input(&mut self.setup, vp) {
            setup::SetupAction::Start => {
                let seed = self
                    .seed_override
                    .unwrap_or_else(|| (macroquad::time::get_time() * 1_000_000_000.0) as u64);
                let mut app = App::from_skirmish(&self.setup, seed)?;
                self.apply_settings(&mut app);
                Some(app)
            }
            setup::SetupAction::Back => {
                self.screen = Screen::Menu;
                None
            }
            setup::SetupAction::None => None,
        }
    }

    fn player_name(&self) -> String {
        let name = self.menu.name.trim();
        if name.is_empty() {
            "Player".to_owned()
        } else {
            name.to_owned()
        }
    }

    fn host(&mut self, port: u16) {
        match start_server(port).or_else(|_| start_server(0)) {
            Ok(server) => {
                let addr = format!("127.0.0.1:{}", server.local_port);
                match NetClient::connect(&addr, &self.player_name(), data_hash_or_zero()) {
                    Ok((client, slot)) => {
                        self.discovery = advertise(server.local_port, &self.player_name()).ok();
                        self.server = Some(server);
                        self.begin_lobby(client, slot);
                    }
                    Err(error) => self.menu.error = Some(format!("connect {addr}: {error}")),
                }
            }
            Err(error) => self.menu.error = Some(format!("host: {error}")),
        }
    }

    fn join(&mut self, address: &str) {
        let address = address.trim();
        if address.is_empty() {
            self.menu.error = Some("enter a server address first".to_owned());
            return;
        }
        match NetClient::connect(address, &self.player_name(), data_hash_or_zero()) {
            Ok((client, slot)) => self.begin_lobby(client, slot),
            Err(error) => self.menu.error = Some(format!("join {address}: {error}")),
        }
    }

    fn begin_lobby(&mut self, client: NetClient, slot: u8) {
        self.conn = Some(LobbyConn { client, slot });
        self.lobby = None;
        self.chat.clear();
        self.chat_input.clear();
        self.chat_focused = false;
        self.start_seed = None;
        self.menu.error = None;
        self.screen = Screen::Lobby;
    }

    fn leave_lobby(&mut self) {
        self.conn = None;
        self.server = None;
        self.discovery = None;
        self.lobby = None;
        self.chat.clear();
        self.chat_input.clear();
        self.chat_focused = false;
        self.start_seed = None;
        self.screen = Screen::Menu;
    }

    fn send(&mut self, message: &ClientMsg) {
        if let Some(conn) = self.conn.as_mut() {
            let _ = conn.client.send(message);
        }
    }

    fn slot_name(lobby: Option<&LobbyState>, slot: u8) -> String {
        lobby
            .and_then(|state| state.slots.get(usize::from(slot)))
            .filter(|entry| !entry.name.is_empty())
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| format!("slot {slot}"))
    }

    fn lobby_frame(&mut self, vp: (f32, f32)) -> Option<App> {
        enum Arrival {
            Lobby(LobbyState),
            Start(u64),
            Chat(u8, String),
            Reject(String),
        }
        let Some(conn) = self.conn.as_mut() else {
            self.screen = Screen::Menu;
            return None;
        };
        let mut arrivals = Vec::new();
        for message in conn.client.poll() {
            match message {
                ServerMsg::Lobby { state } => arrivals.push(Arrival::Lobby(state)),
                ServerMsg::Start { seed, .. } => arrivals.push(Arrival::Start(seed)),
                ServerMsg::Chat { from, text, .. } => arrivals.push(Arrival::Chat(from, text)),
                // The server assigns slots and rejects a client's attempt to change
                // one; that is expected when a slot row is clicked, so do not chat it.
                ServerMsg::Reject {
                    reason: RejectReason::BadSlot,
                } => {}
                ServerMsg::Reject { reason } => {
                    arrivals.push(Arrival::Reject(format!("{reason:?}")));
                }
                _ => {}
            }
        }
        for arrival in arrivals {
            match arrival {
                Arrival::Start(seed) => self.start_seed = Some(seed),
                Arrival::Lobby(state) => self.lobby = Some(state),
                Arrival::Chat(from, text) => {
                    let name = Self::slot_name(self.lobby.as_ref(), from);
                    self.chat.push(format!("{name}: {text}"));
                }
                Arrival::Reject(reason) => {
                    self.chat.push(format!("server: {reason}"));
                }
            }
        }
        if self.chat.len() > MAX_CHAT_LINES {
            let excess = self.chat.len() - MAX_CHAT_LINES;
            self.chat.drain(..excess);
        }
        if let Some(seed) = self.start_seed.take() {
            return self.begin_match(seed);
        }
        let slot = self.conn.as_ref().map(|conn| conn.slot)?;
        if self.chat_focused {
            if is_key_pressed(KeyCode::Escape) {
                self.chat_focused = false;
                self.chat_input.clear();
            }
        } else if self.options.settings.hotkeys.pressed("chat") {
            self.chat_focused = true;
        }
        let Some(state) = self.lobby.clone() else {
            draw_text(
                "Connecting to the lobby...",
                vp.0 / 2.0 - 110.0,
                vp.1 / 2.0,
                24.0,
                Color::new(0.9, 0.9, 0.85, 1.0),
            );
            return None;
        };
        let action = lobby::draw_and_input(
            lobby::LobbyView {
                state: &state,
                me: slot,
                chat: &self.chat,
                input: &mut self.chat_input,
                focused: self.chat_focused,
                hotkeys: &self.options.settings.hotkeys,
            },
            vp,
        );
        match action {
            lobby::LobbyAction::None => {}
            lobby::LobbyAction::Ready(ready) => self.send(&ClientMsg::Ready { ready }),
            lobby::LobbyAction::SetSlot(slot) => self.send(&ClientMsg::SetSlot { slot }),
            lobby::LobbyAction::Start => self.send(&ClientMsg::StartRequest),
            lobby::LobbyAction::Leave => self.leave_lobby(),
            lobby::LobbyAction::Chat(text) => {
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    self.send(&ClientMsg::Chat {
                        scope: ChatScope::All,
                        text,
                    });
                }
            }
        }
        None
    }
}
