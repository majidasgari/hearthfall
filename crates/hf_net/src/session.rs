//! Local and networked sessions in front of the game's fixed tick: `submit`
//! queues commands for a later turn and the turn's bundle reaches `Game::step`.

use std::collections::BTreeMap;

use hf_ai::Game;
use hf_core::PlayerId;
use hf_core::consts::TURN_TICKS;
use hf_sim::{Command, SimEvent, World};

use crate::client::NetClient;
use crate::protocol::{
    CHECKSUM_EVERY_TURNS, ClientMsg, MAX_INPUT_DELAY, MIN_INPUT_DELAY, ServerMsg,
};
use crate::server::SPECTATOR_SLOT_BASE;

/// A local (single-player or in-process server) session over one [`Game`]. The
/// session owns the turn clock: a turn lasts [`TURN_TICKS`] ticks, commands
/// submitted during turn `T` are scheduled for turn `T + input_delay`, and a
/// turn's bundle is consumed on its first tick.
pub struct LocalSession {
    game: Game,
    local_player: PlayerId,
    turn: u32,
    tick_in_turn: u32,
    input_delay: u32,
    queue: Vec<Vec<(PlayerId, Command)>>,
    history: Vec<(u32, Vec<(u8, Command)>)>,
}

impl LocalSession {
    /// Creates a session with the default input delay of two turns.
    pub fn new(game: Game, player: PlayerId) -> Self {
        Self::with_input_delay(game, player, 2)
    }

    /// Creates a session whose commands execute `delay` turns after submission.
    pub fn with_input_delay(game: Game, player: PlayerId, delay: u32) -> Self {
        Self {
            game,
            local_player: player,
            turn: 0,
            tick_in_turn: 0,
            input_delay: delay,
            queue: Vec::new(),
            history: Vec::new(),
        }
    }

    /// Schedules the local player's `cmds` for turn `turn + input_delay`; calls
    /// for the same turn append in submission order. Mid-turn submissions still
    /// target `self.turn + input_delay` even though that bundle was consumed.
    pub fn submit(&mut self, cmds: Vec<Command>) {
        let target = self.turn.saturating_add(self.input_delay);
        let index = target as usize;
        if self.queue.len() <= index {
            self.queue.resize(index + 1, Vec::new());
        }
        let bundle = &mut self.queue[index];
        for cmd in cmds {
            bundle.push((self.local_player, cmd));
        }
    }

    /// Runs one simulation tick. On the first tick of a turn its queued bundle is
    /// taken out of the queue and passed to [`Game::step`]; other ticks pass an
    /// empty command list. Events are appended to `events`.
    pub fn step_tick(&mut self, events: &mut Vec<SimEvent>) {
        if self.tick_in_turn == 0 {
            let bundle = match self.queue.get_mut(self.turn as usize) {
                Some(queued) => std::mem::take(queued),
                None => Vec::new(),
            };
            let recorded = bundle.iter().map(|(p, c)| (p.0, c.clone())).collect();
            self.history.push((self.turn, recorded));
            self.game.step(&bundle, events);
        } else {
            self.game.step(&[], events);
        }
        self.tick_in_turn += 1;
        if self.tick_in_turn >= TURN_TICKS {
            self.tick_in_turn = 0;
            self.turn = self.turn.saturating_add(1);
        }
    }

    /// Runs exactly [`TURN_TICKS`] ticks, completing the current turn.
    pub fn advance_turn(&mut self, events: &mut Vec<SimEvent>) {
        for _ in 0..TURN_TICKS {
            self.step_tick(events);
        }
    }

    /// The turn currently being executed (equals the number of full turns run).
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// Tick index within the current turn, in `0..TURN_TICKS`.
    pub fn tick_in_turn(&self) -> u32 {
        self.tick_in_turn
    }

    /// The player whose commands [`LocalSession::submit`] schedules.
    pub fn local_player(&self) -> PlayerId {
        self.local_player
    }

    /// Read-only view of the simulation world.
    pub fn world(&self) -> &World {
        &self.game.world
    }

    /// Read-only view of the game shell that owns the world.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Number of commands queued for `turn`; zero if none were queued or the
    /// bundle has already been consumed.
    pub fn pending_bundle_len(&self, turn: u32) -> usize {
        self.queue.get(turn as usize).map_or(0, Vec::len)
    }

    /// Bundles consumed so far, in turn order, for replay recording.
    pub fn history(&self) -> &[(u32, Vec<(u8, Command)>)] {
        &self.history
    }
}

/// What one [`NetSession::step_tick`] call did.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StepOutcome {
    /// The tick ran and advanced the world.
    Ran,
    /// The current turn's bundle has not arrived; the world was not touched.
    WaitingForBundle,
    /// The relay reported a checksum mismatch at this turn; the world was not
    /// touched.
    Desync(u32),
}

/// Lockstep state of a [`NetSession`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NetStatus {
    /// The relay is waiting for seat `slot` to submit the current turn.
    Waiting(u8),
    /// The relay reported a checksum mismatch at this turn.
    Desync(u32),
    /// The session is running normally.
    Running,
    /// The local seat was dropped from the match.
    Ended,
}

/// A lockstep session fed by a relay connection. Like [`LocalSession`] it owns
/// the turn clock, but a turn's bundle is executed only after the relay has
/// broadcast it; submissions are sent `delay` turns ahead of the turn being
/// executed.
pub struct NetSession {
    game: Game,
    local_slot: u8,
    delay: u32,
    client: NetClient,
    turn: u32,
    tick_in_turn: u32,
    /// Local commands per target turn, sent when the current turn finishes.
    queued: BTreeMap<u32, Vec<Command>>,
    /// Bundles received from the relay, keyed by turn.
    bundles: BTreeMap<u32, Vec<(u8, Command)>>,
    desync: Option<u32>,
    waiting_slot: Option<u8>,
    ended: bool,
    history: Vec<(u32, Vec<(u8, Command)>)>,
}

impl NetSession {
    /// Creates a networked session. `delay` is clamped to the
    /// `MIN_INPUT_DELAY..=MAX_INPUT_DELAY` range. The empty submissions for
    /// turns `0..delay` are sent immediately; send errors are ignored because
    /// the server repeats the wait for every later turn anyway.
    pub fn new(game: Game, local_slot: u8, delay: u32, mut client: NetClient) -> Self {
        let delay = delay.clamp(MIN_INPUT_DELAY, MAX_INPUT_DELAY);
        if local_slot < SPECTATOR_SLOT_BASE {
            for turn in 0..delay {
                let _ = client.send(&ClientMsg::TurnCommands {
                    turn,
                    cmds: Vec::new(),
                });
            }
        }
        Self {
            game,
            local_slot,
            delay,
            client,
            turn: 0,
            tick_in_turn: 0,
            queued: BTreeMap::new(),
            bundles: BTreeMap::new(),
            desync: None,
            waiting_slot: None,
            ended: false,
            history: Vec::new(),
        }
    }

    /// Queues the local player's commands for turn `turn + delay`. Commands
    /// submitted more than once for the same target turn append in order.
    pub fn submit(&mut self, cmds: Vec<Command>) {
        let target = self.turn.saturating_add(self.delay);
        self.queued.entry(target).or_default().extend(cmds);
    }

    /// Runs one simulation tick. The first tick of a turn requires that turn's
    /// bundle; the remaining ticks step without commands. When the turn
    /// finishes, the local commands for `turn + delay` (possibly empty) and a
    /// checksum every [`CHECKSUM_EVERY_TURNS`] turns are sent.
    pub fn step_tick(&mut self, events: &mut Vec<SimEvent>) -> StepOutcome {
        if let Some(turn) = self.desync {
            return StepOutcome::Desync(turn);
        }
        if self.tick_in_turn == 0 {
            let Some(bundle) = self.bundles.remove(&self.turn) else {
                return StepOutcome::WaitingForBundle;
            };
            self.history.push((self.turn, bundle.clone()));
            let cmds: Vec<(PlayerId, Command)> = bundle
                .into_iter()
                .map(|(slot, cmd)| (PlayerId(slot), cmd))
                .collect();
            self.game.step(&cmds, events);
        } else {
            self.game.step(&[], events);
        }
        self.tick_in_turn += 1;
        if self.tick_in_turn >= TURN_TICKS {
            self.tick_in_turn = 0;
            let finished = self.turn;
            self.turn = self.turn.saturating_add(1);
            if self.local_slot < SPECTATOR_SLOT_BASE {
                let target = finished.saturating_add(self.delay);
                let cmds = self.queued.remove(&target).unwrap_or_default();
                let _ = self
                    .client
                    .send(&ClientMsg::TurnCommands { turn: target, cmds });
                if finished.is_multiple_of(CHECKSUM_EVERY_TURNS) {
                    let hash = self.game.checksum();
                    let _ = self.client.send(&ClientMsg::Checksum {
                        turn: finished,
                        hash,
                    });
                }
            }
        }
        StepOutcome::Ran
    }

    /// Runs up to [`TURN_TICKS`] ticks; returns `false` as soon as a tick is
    /// blocked by a missing bundle or a reported desync.
    pub fn advance_turn(&mut self, events: &mut Vec<SimEvent>) -> bool {
        for _ in 0..TURN_TICKS {
            if self.step_tick(events) != StepOutcome::Ran {
                return false;
            }
        }
        true
    }

    /// The turn currently being executed.
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// Tick index within the current turn, in `0..TURN_TICKS`.
    pub fn tick_in_turn(&self) -> u32 {
        self.tick_in_turn
    }

    /// Read-only view of the simulation world.
    pub fn world(&self) -> &World {
        &self.game.world
    }

    /// Read-only view of the game shell that owns the world.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// The seat this session's commands are submitted for.
    pub fn local_slot(&self) -> u8 {
        self.local_slot
    }

    /// The clamped input delay, in turns.
    pub fn delay(&self) -> u32 {
        self.delay
    }

    /// Read-only access to the underlying connection.
    pub fn client(&self) -> &NetClient {
        &self.client
    }

    /// Mutable access to the connection, for polling and lobby/chat sending.
    pub fn client_mut(&mut self) -> &mut NetClient {
        &mut self.client
    }

    /// Applies relay messages: bundles are buffered by turn, a desync and a
    /// waiting seat are remembered, and a drop of the local seat ends the
    /// session. Lobby, start, chat, reject and pong messages are ignored.
    pub fn handle_messages(&mut self, msgs: Vec<ServerMsg>) {
        for msg in msgs {
            match msg {
                ServerMsg::TurnBundle { turn, cmds } => {
                    self.waiting_slot = None;
                    if turn >= self.turn {
                        self.bundles.entry(turn).or_insert(cmds);
                    }
                }
                ServerMsg::Desync { turn } => {
                    self.desync.get_or_insert(turn);
                }
                ServerMsg::Waiting { slot } => {
                    self.waiting_slot = Some(slot);
                }
                ServerMsg::Dropped { slot, .. } => {
                    if slot == self.local_slot {
                        self.ended = true;
                    }
                }
                ServerMsg::Catchup { bundles, .. } => self.catchup(bundles),
                ServerMsg::Welcome { .. }
                | ServerMsg::Lobby { .. }
                | ServerMsg::Start { .. }
                | ServerMsg::Chat { .. }
                | ServerMsg::Reject { .. }
                | ServerMsg::Pong { .. } => {}
            }
        }
    }

    /// Bundles consumed so far, in turn order, for replay recording.
    pub fn history(&self) -> &[(u32, Vec<(u8, Command)>)] {
        &self.history
    }

    /// Buffers catch-up bundles and fast-forwards every contiguous turn from
    /// the current turn without emitting submissions or checksums for them.
    fn catchup(&mut self, bundles: Vec<(u32, Vec<(u8, Command)>)>) {
        for (turn, cmds) in bundles {
            if turn >= self.turn {
                self.bundles.entry(turn).or_insert(cmds);
            }
        }
        if self.tick_in_turn != 0 {
            return;
        }
        let mut events = Vec::new();
        while let Some(bundle) = self.bundles.remove(&self.turn) {
            let cmds: Vec<(PlayerId, Command)> = bundle
                .iter()
                .map(|(slot, cmd)| (PlayerId(*slot), cmd.clone()))
                .collect();
            self.game.step(&cmds, &mut events);
            for _ in 1..TURN_TICKS {
                self.game.step(&[], &mut events);
            }
            self.history.push((self.turn, bundle));
            self.turn = self.turn.saturating_add(1);
        }
        if self.turn > 0 && self.local_slot < SPECTATOR_SLOT_BASE {
            for turn in self.turn..self.turn.saturating_add(self.delay) {
                let _ = self.client.send(&ClientMsg::TurnCommands {
                    turn,
                    cmds: Vec::new(),
                });
            }
        }
    }

    /// Current lockstep state; a recorded desync outranks everything else.
    pub fn status(&self) -> NetStatus {
        if let Some(turn) = self.desync {
            NetStatus::Desync(turn)
        } else if self.ended {
            NetStatus::Ended
        } else if let Some(slot) = self.waiting_slot {
            NetStatus::Waiting(slot)
        } else {
            NetStatus::Running
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
