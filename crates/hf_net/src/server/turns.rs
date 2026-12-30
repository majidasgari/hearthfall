//! Match start, lockstep turn releases, checksums, chat and seat drops.

use std::time::{SystemTime, UNIX_EPOCH};

use hf_sim::Command;

use super::{SPECTATOR_SLOT_BASE, ServerState};
use crate::protocol::{ChatScope, MAX_PLAYERS, ServerMsg};

/// Commands for turns further than this beyond the current turn are ignored.
const MAX_FUTURE_TURNS: u32 = 64;

impl ServerState {
    /// Every occupied human seat is ready and at least one seat is occupied.
    pub(super) fn can_start(&self) -> bool {
        !self.lobby.in_progress
            && self.lobby.slots.iter().any(|slot| slot.occupied)
            && self
                .lobby
                .slots
                .iter()
                .all(|slot| !slot.occupied || slot.ai || slot.ready)
    }

    pub(super) fn start_match(&mut self) {
        self.ids.2 = self.ids.2.wrapping_add(1);
        self.seed = fresh_seed(self.ids.2);
        self.lobby.in_progress = true;
        self.current_turn = 0;
        self.history.clear();
        self.pending.clear();
        self.checksums.clear();
        self.desyncs.clear();
        // Seats dropped while still in the lobby must not haunt the new match.
        for seat in &mut self.seats {
            seat.dropped_at = None;
        }
        let settings = self.lobby.settings.clone();
        self.broadcast(ServerMsg::Start {
            settings,
            seed: self.seed,
        });
        self.broadcast_lobby();
    }

    /// A seat is active while it is an occupied human seat that has not been
    /// dropped yet. A seat dropped at turn `d` is still active for turns `< d`,
    /// including its already buffered submissions, even though its lobby seat
    /// was freed immediately for display.
    fn active_for(&self, index: usize, turn: u32) -> bool {
        if let Some(dropped) = self.seats[index].dropped_at {
            return turn < dropped;
        }
        let slot = &self.lobby.slots[index];
        slot.occupied && !slot.ai
    }

    pub(super) fn submit_turn(&mut self, index: usize, turn: u32, cmds: Vec<Command>) {
        if !self.lobby.in_progress || turn < self.current_turn {
            return;
        }
        if turn > self.current_turn.saturating_add(MAX_FUTURE_TURNS)
            || !self.active_for(index, turn)
        {
            return;
        }
        // First submission per (seat, turn) wins; duplicates are ignored.
        self.pending
            .entry(turn)
            .or_default()
            .entry(index as u8)
            .or_insert(cmds);
        self.release();
    }

    /// Releases every turn whose active seats all submitted, in order.
    fn release(&mut self) {
        while self.lobby.in_progress {
            let turn = self.current_turn;
            let active: Vec<usize> = (0..MAX_PLAYERS)
                .filter(|&index| self.active_for(index, turn))
                .collect();
            if active.is_empty() {
                // Nobody is left to require this turn; do not spin forever.
                break;
            }
            let Some(buf) = self.pending.get(&turn) else {
                break;
            };
            if !active.iter().all(|&index| buf.contains_key(&(index as u8))) {
                break;
            }
            let mut cmds = Vec::new();
            for &index in &active {
                for cmd in buf.get(&(index as u8)).into_iter().flatten() {
                    cmds.push((index as u8, cmd.clone()));
                }
            }
            self.pending.remove(&turn);
            self.history.push((turn, cmds.clone()));
            self.broadcast(ServerMsg::TurnBundle { turn, cmds });
            self.current_turn = self.current_turn.saturating_add(1);
            if self.current_turn == u32::MAX {
                break;
            }
        }
    }

    pub(super) fn submit_checksum(&mut self, index: usize, turn: u32, hash: u64) {
        if !self.active_for(index, turn) {
            return;
        }
        match self.checksums.get(&turn) {
            None => {}
            Some(&first) if first != hash => {
                if self.desyncs.insert(turn) {
                    self.broadcast(ServerMsg::Desync { turn });
                }
                return;
            }
            Some(_) => return,
        }
        self.checksums.insert(turn, hash);
    }

    pub(super) fn chat(&mut self, from: usize, scope: ChatScope, text: String) {
        match scope {
            ChatScope::All => self.broadcast(ServerMsg::Chat {
                from: from as u8,
                scope,
                text,
            }),
            ChatScope::Team => {
                let team = self.lobby.slots[from].team;
                let msg = ServerMsg::Chat {
                    from: from as u8,
                    scope,
                    text,
                };
                for conn in self.conns.values() {
                    let Some(slot) = conn.slot else {
                        continue;
                    };
                    let Some(seat) = self.lobby.slots.get(slot as usize) else {
                        continue;
                    };
                    if seat.occupied && seat.team == team {
                        let _ = conn.tx.send(msg.clone());
                    }
                }
            }
            ChatScope::Spectators => {
                let msg = ServerMsg::Chat {
                    from: from as u8,
                    scope,
                    text,
                };
                for conn in self.conns.values() {
                    if conn.slot.is_some_and(|slot| slot >= SPECTATOR_SLOT_BASE) {
                        let _ = conn.tx.send(msg.clone());
                    }
                }
            }
        }
    }

    /// Frees `slot`, stops requiring it and tells clients from which turn on.
    pub(super) fn drop_slot(&mut self, slot: u8, turn: u32) {
        let index = slot as usize;
        let occupied_by_human = self
            .lobby
            .slots
            .get(index)
            .is_some_and(|seat| seat.occupied && !seat.ai);
        if !occupied_by_human {
            return;
        }
        if let Some(conn_id) = self.seats[index].conn.take() {
            self.conns.remove(&conn_id);
        }
        self.free_slot(index);
        self.seats[index].dropped_at = Some(turn);
        // Turns before the drop turn keep this seat's buffered commands.
        for (queued, buf) in self.pending.iter_mut() {
            if *queued >= turn {
                buf.remove(&slot);
            }
        }
        self.broadcast_lobby();
        self.broadcast(ServerMsg::Dropped { slot, turn });
        if self.lobby.in_progress {
            self.release();
        }
    }
}

/// A fresh seed from wall-clock nanoseconds mixed with a per-match counter.
fn fresh_seed(counter: u64) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let mixed = nanos ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (mixed.rotate_left(17) ^ 0xD1B5_4A32_D192_ED03) | 1
}
