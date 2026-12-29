//! Simulation events emitted by `World::step` for audio and UI consumers.
//!
//! Events are outputs only and are never stored in `World`.

use hf_core::{DefId, EntityId, PlayerId};
use serde::{Deserialize, Serialize};

/// Something that happened during a tick.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    Attacked { target: EntityId, by: EntityId },
    Died { id: EntityId },
    Built { id: EntityId },
    Trained { player: PlayerId, def: DefId },
    ResearchDone { player: PlayerId, def: DefId },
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
        ];
        for event in &events {
            let bytes = postcard::to_allocvec(event).expect("serialize event");
            let restored: SimEvent = postcard::from_bytes(&bytes).expect("deserialize event");
            assert_eq!(restored, *event);
        }
    }
}
