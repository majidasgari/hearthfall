//! Client-side session wrapper: a local turn-bundle session or a network lockstep session.
//!
//! The rest of the client only talks to [`ClientSession`], so the game view renders and the
//! input layer submits commands the same way whether the match is local or networked.

use hf_ai::Game;
use hf_core::PlayerId;
use hf_net::session::{LocalSession, NetSession, StepOutcome};
use hf_sim::{Command, SimEvent, World};

/// Outcome of one session tick as seen by the client.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SessionStep {
    /// The simulation stepped (or, for a local session, always succeeds).
    Ran,
    /// A network session has no bundle for the current turn yet; nothing ran.
    Waiting,
    /// The server announced a checksum mismatch for a turn.
    Desync(u32),
}

/// The active match session: either a local process or a network lockstep peer.
pub enum ClientSession {
    Local(LocalSession),
    Net(NetSession),
}

impl ClientSession {
    /// Queues the local player's commands for a later turn.
    pub fn submit(&mut self, cmds: Vec<Command>) {
        match self {
            Self::Local(session) => session.submit(cmds),
            Self::Net(session) => session.submit(cmds),
        }
    }

    /// Runs one tick (network peers only run when their bundle has arrived).
    pub fn step_tick(&mut self, events: &mut Vec<SimEvent>) -> SessionStep {
        match self {
            Self::Local(session) => {
                session.step_tick(events);
                SessionStep::Ran
            }
            Self::Net(session) => match session.step_tick(events) {
                StepOutcome::Ran => SessionStep::Ran,
                StepOutcome::WaitingForBundle => SessionStep::Waiting,
                StepOutcome::Desync(turn) => SessionStep::Desync(turn),
            },
        }
    }

    /// Read-only view of the simulation world.
    pub fn world(&self) -> &World {
        match self {
            Self::Local(session) => session.world(),
            Self::Net(session) => session.world(),
        }
    }

    /// Read-only view of the game shell that owns the world.
    pub fn game(&self) -> &Game {
        match self {
            Self::Local(session) => session.game(),
            Self::Net(session) => session.game(),
        }
    }

    /// Number of full turns executed (the turn currently being played).
    pub fn turn(&self) -> u32 {
        match self {
            Self::Local(session) => session.turn(),
            Self::Net(session) => session.turn(),
        }
    }

    /// Tick index inside the current turn.
    pub fn tick_in_turn(&self) -> u32 {
        match self {
            Self::Local(session) => session.tick_in_turn(),
            Self::Net(session) => session.tick_in_turn(),
        }
    }

    /// The local player's id.
    pub fn local_player(&self) -> PlayerId {
        match self {
            Self::Local(session) => session.local_player(),
            Self::Net(session) => PlayerId(session.local_slot()),
        }
    }

    /// Commands queued for `turn` (local sessions only; network sessions send theirs on wrap).
    pub fn pending_bundle_len(&self, turn: u32) -> usize {
        match self {
            Self::Local(session) => session.pending_bundle_len(turn),
            Self::Net(_) => 0,
        }
    }

    /// The network session, when this match is networked.
    pub fn as_net(&self) -> Option<&NetSession> {
        match self {
            Self::Local(_) => None,
            Self::Net(session) => Some(session),
        }
    }

    /// Mutable access to the network session, when this match is networked.
    pub fn as_net_mut(&mut self) -> Option<&mut NetSession> {
        match self {
            Self::Local(_) => None,
            Self::Net(session) => Some(session),
        }
    }

    /// Bundles consumed so far in turn order, for replay recording.
    pub fn history(&self) -> &[(u32, Vec<(u8, Command)>)] {
        match self {
            Self::Local(session) => session.history(),
            Self::Net(session) => session.history(),
        }
    }
}

impl From<LocalSession> for ClientSession {
    fn from(session: LocalSession) -> Self {
        Self::Local(session)
    }
}

impl From<NetSession> for ClientSession {
    fn from(session: NetSession) -> Self {
        Self::Net(session)
    }
}
