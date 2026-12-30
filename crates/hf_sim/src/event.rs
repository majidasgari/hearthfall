//! Simulation events emitted by `World::step` for audio and UI consumers.
//!
//! Events are outputs only and are never stored in `World`.

use hf_core::{DefId, EntityId, PlayerId, Pos};

use crate::match_state::VictoryCondition;
use serde::{Deserialize, Serialize};

/// Something that happened during a tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    Attacked {
        target: EntityId,
        by: EntityId,
    },
    /// Damage dealt to `target` (melee, splash or a projectile hit); `by` is
    /// the attacker's owning `PlayerId`.
    Dealt {
        target: EntityId,
        amount: i32,
        by: PlayerId,
    },
    /// A projectile was launched; `kind` is [`crate::ProjectileKind`] as a u8.
    ProjectileFired {
        from: Pos,
        to: Pos,
        kind: u8,
    },
    /// A projectile reached `to`; `kind` is [`crate::ProjectileKind`] as a u8.
    ProjectileHit {
        to: Pos,
        kind: u8,
    },
    Died {
        id: EntityId,
    },
    Built {
        id: EntityId,
    },
    Trained {
        player: PlayerId,
        def: DefId,
    },
    ResearchDone {
        player: PlayerId,
        def: DefId,
    },
    /// A unit or building changed owner through conversion (task 14.1).
    Converted {
        target: EntityId,
        by: EntityId,
    },
    /// Resource tribute sent between players (task 14.3).
    Tribute {
        from: PlayerId,
        to: PlayerId,
        res: hf_core::Resource,
        amount: i64,
    },
    /// Resources deposited at a drop-off (phase 19 statistics).
    Deposited {
        player: PlayerId,
        res: hf_core::Resource,
        amount: i64,
    },
    /// The match ended (phase 19).
    Victory {
        winner: Option<PlayerId>,
        condition: VictoryCondition,
    },
    /// A player was eliminated (phase 19).
    Eliminated {
        player: PlayerId,
    },
    /// A scenario trigger displayed a message (phase 22).
    Message {
        text: String,
    },
    /// Scenario trigger `index` fired this tick (phase 22).
    TriggerFired {
        index: u16,
    },
    /// A scenario trigger asked the client camera to centre on `tile` (phase 22).
    MoveCamera {
        tile: hf_core::Tile,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_events_postcard_roundtrip() {
        let target = EntityId {
            index: 2,
            generation: 1,
        };
        let by = EntityId {
            index: 5,
            generation: 3,
        };
        let events = [
            SimEvent::Attacked { target, by },
            SimEvent::Dealt {
                target,
                amount: 7,
                by: PlayerId(0),
            },
            SimEvent::ProjectileFired {
                from: Pos::new(10, 20),
                to: Pos::new(100, 200),
                kind: 1,
            },
            SimEvent::ProjectileHit {
                to: Pos::new(100, 200),
                kind: 1,
            },
            SimEvent::Died { id: target },
            SimEvent::Built { id: by },
            SimEvent::Trained {
                player: PlayerId(1),
                def: DefId(7),
            },
            SimEvent::ResearchDone {
                player: PlayerId(4),
                def: DefId(42),
            },
            SimEvent::Converted { target, by },
            SimEvent::Tribute {
                from: PlayerId(1),
                to: PlayerId(2),
                res: hf_core::Resource::Gold,
                amount: 500,
            },
            SimEvent::Deposited {
                player: PlayerId(1),
                res: hf_core::Resource::Food,
                amount: 1000,
            },
            SimEvent::Victory {
                winner: Some(PlayerId(0)),
                condition: VictoryCondition::Conquest,
            },
            SimEvent::Eliminated {
                player: PlayerId(2),
            },
            SimEvent::Message {
                text: "hello".to_owned(),
            },
            SimEvent::TriggerFired { index: 3 },
            SimEvent::MoveCamera {
                tile: hf_core::Tile { x: 4, y: 5 },
            },
        ];
        for event in &events {
            let bytes = postcard::to_allocvec(event).expect("serialize event");
            let restored: SimEvent = postcard::from_bytes(&bytes).expect("deserialize event");
            assert_eq!(restored, event.clone());
        }
    }
}
