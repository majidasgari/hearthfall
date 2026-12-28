//! The core entity record stored in the simulation world.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use serde::{Deserialize, Serialize};

use crate::command::Stance;

/// What a unit is currently doing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Idle,
    Move { to: Pos },
}

/// How a moving unit currently finds its way toward `dest`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    /// No path: walk straight toward `dest`.
    None,
    /// An A* request for the goal tile is queued or being searched.
    Pending(Tile),
    /// Follow `path` waypoint by waypoint.
    Path,
    /// Follow the shared flow field of the goal tile.
    Flow(Tile),
}

/// Per-unit simulation state: combat stance, facing, order and routing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitState {
    pub stance: Stance,
    pub facing: u8,
    pub order: Order,
    /// Where the unit is currently walking to; movement is driven by `dest`, not by `order`.
    pub dest: Pos,
    /// True while the unit wants to reach `dest`.
    pub moving: bool,
    /// How the unit is finding its way while `moving` (idle units are `Route::None`).
    pub route: Route,
    /// Remaining waypoints (tile centres) of the current A* path.
    pub path: Vec<Pos>,
    /// Consecutive ticks without enough progress for the stuck detector.
    pub wait_ticks: u16,
    /// Repath attempts for the current trip.
    pub repaths: u8,
}

impl UnitState {
    /// A freshly spawned unit: aggressive stance, facing east, no order, not moving.
    ///
    /// The caller positions `dest` at the entity's spawn position (`World::spawn_unit`
    /// does this for spawned units).
    pub fn idle() -> Self {
        Self {
            stance: Stance::Aggressive,
            facing: 0,
            order: Order::Idle,
            dest: Pos::default(),
            moving: false,
            route: Route::None,
            path: Vec::new(),
            wait_ticks: 0,
            repaths: 0,
        }
    }
}

/// A live object in the world: a unit, building or resource node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    pub def: DefId,
    pub owner: PlayerId,
    pub pos: Pos,
    pub hp: i32,
    pub unit: Option<UnitState>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id_index: u32, unit: Option<UnitState>) -> Entity {
        Entity {
            id: EntityId {
                index: id_index,
                generation: 3,
            },
            def: DefId(42),
            owner: PlayerId(2),
            pos: Pos::new(1500, -250),
            hp: 350,
            unit,
        }
    }

    #[test]
    fn entity_postcard_roundtrip() {
        let entity = sample(7, Some(UnitState::idle()));
        let bytes = postcard::to_allocvec(&entity).expect("serialize entity");
        let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize entity");
        assert_eq!(restored, entity);

        let moving = Entity {
            unit: Some(UnitState {
                stance: Stance::HoldGround,
                facing: 5,
                order: Order::Move {
                    to: Pos::new(-90, 120),
                },
                dest: Pos::new(-90, 120),
                moving: true,
                route: Route::Flow(Tile { x: 3, y: 4 }),
                path: vec![Pos::new(1500, 2500)],
                wait_ticks: 17,
                repaths: 2,
            }),
            ..sample(8, None)
        };
        let bytes = postcard::to_allocvec(&moving).expect("serialize moving entity");
        let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize moving entity");
        assert_eq!(restored, moving);
        assert_eq!(
            restored.unit.as_ref().map(|unit| unit.order),
            Some(Order::Move {
                to: Pos::new(-90, 120)
            })
        );

        let plain = sample(9, None);
        let bytes = postcard::to_allocvec(&plain).expect("serialize plain entity");
        let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize plain entity");
        assert_eq!(restored, plain);
    }

    #[test]
    fn idle_unit_state_is_aggressive_facing_east_with_no_order() {
        let unit = UnitState::idle();
        assert_eq!(
            unit,
            UnitState {
                stance: Stance::Aggressive,
                facing: 0,
                order: Order::Idle,
                dest: Pos::default(),
                moving: false,
                route: Route::None,
                path: Vec::new(),
                wait_ticks: 0,
                repaths: 0,
            }
        );
        assert_eq!(unit.route, Route::None);
        assert!(unit.path.is_empty());
    }
}
