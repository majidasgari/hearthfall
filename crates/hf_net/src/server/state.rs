//! Connection lifecycle and lobby membership for the relay.

use std::collections::{BTreeMap, BTreeSet};
use std::net::TcpStream;
use std::sync::mpsc::{self, Sender};
use std::thread::Builder;

use super::{Conn, Event, SPECTATOR_SLOT_BASE, Seat, ServerState, reader_loop, writer_loop};
use crate::protocol::{
    ChatScope, ClientMsg, LobbySlot, LobbyState, MAX_PLAYERS, PROTOCOL_VERSION, RejectReason,
    ServerMsg,
};

impl ServerState {
    pub(super) fn new() -> Self {
        let lobby = LobbyState::new(0);
        let defaults = lobby.slots.clone();
        Self {
            conns: BTreeMap::new(),
            seats: vec![Seat::default(); MAX_PLAYERS],
            spectators: BTreeSet::new(),
            lobby,
            defaults,
            ids: (1, 1, 1),
            seed: 0,
            data_hash: None,
            current_turn: 0,
            history: Vec::new(),
            pending: BTreeMap::new(),
            checksums: BTreeMap::new(),
            desyncs: BTreeSet::new(),
        }
    }

    /// Starts a reader thread and a writer thread for a freshly accepted socket.
    pub(super) fn accept(&mut self, stream: TcpStream, events: &Sender<Event>) {
        let Ok(reader_stream) = stream.try_clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel::<ServerMsg>();
        let id = self.ids.0;
        if Builder::new()
            .spawn(move || writer_loop(stream, rx))
            .is_err()
        {
            return;
        }
        let reader_events = events.clone();
        if Builder::new()
            .spawn(move || reader_loop(reader_stream, id, reader_events))
            .is_err()
        {
            // `tx` drops here, so the writer closes the socket and exits.
            return;
        }
        self.ids.0 += 1;
        self.conns.insert(id, Conn { tx, slot: None });
    }

    pub(super) fn send_to(&self, conn_id: u64, msg: ServerMsg) {
        if let Some(conn) = self.conns.get(&conn_id) {
            let _ = conn.tx.send(msg);
        }
    }

    /// Sends to every welcomed connection; a non-Hello first frame never gets here.
    pub(super) fn broadcast(&self, msg: ServerMsg) {
        for conn in self.conns.values().filter(|conn| conn.slot.is_some()) {
            let _ = conn.tx.send(msg.clone());
        }
    }

    /// The host is always the lowest occupied seat.
    pub(super) fn broadcast_lobby(&mut self) {
        let host = self.lobby.slots.iter().position(|slot| slot.occupied);
        self.lobby.host = host.unwrap_or(0) as u8;
        self.broadcast(ServerMsg::Lobby {
            state: self.lobby.clone(),
        });
    }

    fn reject(&mut self, conn_id: u64, reason: RejectReason) {
        self.send_to(conn_id, ServerMsg::Reject { reason });
        // Dropping the connection lets the writer flush the Reject, then close.
        self.conns.remove(&conn_id);
    }

    fn bad_slot(&self, conn_id: u64) {
        let reason = RejectReason::BadSlot;
        self.send_to(conn_id, ServerMsg::Reject { reason });
    }

    pub(super) fn on_message(&mut self, conn_id: u64, msg: ClientMsg) {
        let Some(conn) = self.conns.get(&conn_id) else {
            return;
        };
        let Some(slot) = conn.slot else {
            match msg {
                ClientMsg::Hello {
                    protocol,
                    data_hash,
                    name,
                    token,
                } => self.hello(conn_id, protocol, data_hash, name, token),
                // A seat request before Welcome is refused but keeps the connection.
                ClientMsg::SetSlot { .. } => self.bad_slot(conn_id),
                // The first frame must be Hello; anything else closes the connection.
                _ => {
                    self.conns.remove(&conn_id);
                }
            }
            return;
        };
        if slot >= SPECTATOR_SLOT_BASE {
            match msg {
                ClientMsg::Ping { id, time_ms } => {
                    self.send_to(conn_id, ServerMsg::Pong { id, time_ms });
                }
                ClientMsg::Chat {
                    scope: ChatScope::All,
                    text,
                } => {
                    self.broadcast(ServerMsg::Chat {
                        from: slot,
                        scope: ChatScope::All,
                        text,
                    });
                }
                ClientMsg::Leave => self.on_closed(conn_id),
                // Spectators cannot submit turns, checksums, seats or settings.
                _ => {}
            }
            return;
        }
        let own = slot as usize;
        match msg {
            ClientMsg::Hello { .. } | ClientMsg::PauseRequest { .. } => {}
            ClientMsg::SetSlot { slot: s } if s != slot => self.bad_slot(conn_id),
            ClientMsg::SetSlot { .. } => {}
            ClientMsg::SetSettings { settings }
                if self.lobby.host as usize == own && !self.lobby.in_progress =>
            {
                self.lobby.settings = settings;
                self.broadcast_lobby();
            }
            ClientMsg::Ready { ready } => {
                self.lobby.slots[own].ready = ready;
                self.broadcast_lobby();
            }
            ClientMsg::StartRequest if self.lobby.host as usize == own && self.can_start() => {
                self.start_match();
            }
            ClientMsg::TurnCommands { turn, cmds } => self.submit_turn(own, turn, cmds),
            ClientMsg::Checksum { turn, hash } => self.submit_checksum(own, turn, hash),
            ClientMsg::Chat { scope, text } => self.chat(own, scope, text),
            ClientMsg::Ping { id, time_ms } => {
                self.send_to(conn_id, ServerMsg::Pong { id, time_ms });
            }
            ClientMsg::Leave => self.on_closed(conn_id),
            // Host-only settings/start requests not accepted above are ignored.
            ClientMsg::SetSettings { .. } | ClientMsg::StartRequest => {}
        }
    }

    /// Checks run in the pinned order: Version, DataHash, Token, Starting,
    /// NameTaken, Full. A token that matches an occupied seat reconnects.
    fn hello(&mut self, cid: u64, proto: u32, hash: u64, name: String, token: Option<u32>) {
        if proto != PROTOCOL_VERSION {
            return self.reject(cid, RejectReason::Version);
        }
        if self.data_hash.is_some_and(|stored| stored != hash) {
            return self.reject(cid, RejectReason::DataHash);
        }
        if let Some(token) = token {
            return match self.find_token(token) {
                Some(slot) => self.reconnect(cid, slot, hash, token),
                None => self.reject(cid, RejectReason::Token),
            };
        }
        if self.lobby.in_progress {
            return self.join_spectator(cid, hash);
        }
        if self.name_taken(&name) {
            return self.reject(cid, RejectReason::NameTaken);
        }
        match self.lobby.slots.iter().position(|slot| !slot.occupied) {
            Some(slot) => self.join(cid, slot, name, hash),
            None => self.reject(cid, RejectReason::Full),
        }
    }

    fn join(&mut self, conn_id: u64, index: usize, name: String, hash: u64) {
        let token = self.ids.1;
        self.ids.1 = self.ids.1.wrapping_add(1).max(1);
        self.data_hash.get_or_insert(hash);
        let default = self.defaults[index].clone();
        self.lobby.slots[index] = LobbySlot {
            name,
            occupied: true,
            ..default
        };
        self.seats[index] = Seat {
            token,
            conn: Some(conn_id),
            dropped_at: None,
        };
        self.conns
            .entry(conn_id)
            .and_modify(|conn| conn.slot = Some(index as u8));
        self.send_to(
            conn_id,
            ServerMsg::Welcome {
                slot: index as u8,
                token,
            },
        );
        self.broadcast_lobby();
    }

    fn reconnect(&mut self, conn_id: u64, index: usize, hash: u64, token: u32) {
        if let Some(old) = self.seats[index].conn.replace(conn_id)
            && old != conn_id
        {
            // The newer connection takes over the seat; the old socket closes.
            self.conns.remove(&old);
        }
        self.data_hash.get_or_insert(hash);
        if let Some(conn) = self.conns.get_mut(&conn_id) {
            conn.slot = Some(index as u8);
        }
        self.send_to(
            conn_id,
            ServerMsg::Welcome {
                slot: index as u8,
                token,
            },
        );
        if self.lobby.in_progress {
            let catchup = ServerMsg::Catchup {
                settings: self.lobby.settings.clone(),
                seed: self.seed,
                bundles: self.history.clone(),
            };
            self.send_to(conn_id, catchup);
        }
        self.broadcast_lobby();
    }

    /// Admits a late connection as a spectator: a `200 + n` slot, `Welcome`
    /// and immediately the full `Catchup` history.
    fn join_spectator(&mut self, conn_id: u64, hash: u64) {
        let Some(slot) = (SPECTATOR_SLOT_BASE..=254).find(|s| !self.spectators.contains(s)) else {
            return self.reject(conn_id, RejectReason::Full);
        };
        let token = self.ids.1;
        self.ids.1 = self.ids.1.wrapping_add(1).max(1);
        self.data_hash.get_or_insert(hash);
        self.spectators.insert(slot);
        if let Some(conn) = self.conns.get_mut(&conn_id) {
            conn.slot = Some(slot);
        }
        self.send_to(conn_id, ServerMsg::Welcome { slot, token });
        let catchup = ServerMsg::Catchup {
            settings: self.lobby.settings.clone(),
            seed: self.seed,
            bundles: self.history.clone(),
        };
        self.send_to(conn_id, catchup);
    }

    /// Closing a socket and sending `Leave` share this path.
    pub(super) fn on_closed(&mut self, conn_id: u64) {
        let Some(slot) = self.conns.remove(&conn_id).and_then(|conn| conn.slot) else {
            return;
        };
        if slot >= SPECTATOR_SLOT_BASE {
            self.spectators.remove(&slot);
            return;
        }
        let index = slot as usize;
        if self.seats[index].conn != Some(conn_id) {
            return;
        }
        if self.lobby.in_progress {
            // Keep the seat occupied and required; only `drop_slot` releases it.
            self.seats[index].conn = None;
            self.broadcast(ServerMsg::Waiting { slot });
        } else {
            self.free_slot(index);
            self.broadcast_lobby();
        }
    }

    /// Empties a lobby seat with the team, colour and flags from `LobbyState::new`.
    pub(super) fn free_slot(&mut self, index: usize) {
        self.lobby.slots[index] = self.defaults[index].clone();
        self.seats[index] = Seat::default();
    }

    fn find_token(&self, token: u32) -> Option<usize> {
        (0..MAX_PLAYERS).find(|&i| self.lobby.slots[i].occupied && self.seats[i].token == token)
    }

    fn name_taken(&self, name: &str) -> bool {
        let wanted = name.to_lowercase();
        self.lobby
            .slots
            .iter()
            .any(|slot| slot.occupied && slot.name.to_lowercase() == wanted)
    }
}
