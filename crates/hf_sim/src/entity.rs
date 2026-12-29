//! The core entity record stored in the simulation world.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};
use serde::{Deserialize, Serialize};

use crate::command::{Stance, Target};

/// What a unit is currently doing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Idle,
    Move {
        to: Pos,
    },
    /// Walk toward `to`, engaging hostiles that come within sight.
    AttackMove {
        to: Pos,
    },
    /// Attack the entity `target` until it dies or the order is replaced.
    Attack {
        target: EntityId,
    },
    Gather {
        target: EntityId,
    },
    Build {
        site: EntityId,
    },
    Repair {
        site: EntityId,
    },
}

/// One queued unit in a building's training queue.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    /// The unit definition to train.
    pub def: DefId,
    /// Ticks left on this item; only the front item counts down.
    pub ticks_left: u32,
}

/// Live state of a resource node, animal, carcass or field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceState {
    /// The node definition this entity carries (for a field, the `field` node).
    pub node: DefId,
    /// Resource left in thousandths.
    pub remaining: i64,
    /// Resource when full, in thousandths.
    pub max: i64,
    /// Visual variant selector (0..=3).
    pub variant: u8,
    /// Claimed by a player (goats) or the builder's player (fields).
    pub owner: Option<PlayerId>,
    /// True while a live animal (goat/elk/tusker); false for a carcass or plain node.
    pub animal: bool,
    /// Thousandths remainder accumulator for carcass decay.
    pub decay_acc: i64,
}

/// Construction progress, training queue and rally point of a building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingState {
    /// Construction ticks still needed; 0 means finished.
    pub build_ticks_left: u32,
    /// Builder-speed remainder accumulator (hundredths of a build tick).
    pub build_acc: u16,
    /// Queued units; the front item is the one currently training.
    pub queue: Vec<QueueItem>,
    /// Active technology research: `(tech def, ticks left)`.
    pub research: Option<(DefId, u32)>,
    /// Rally point (`SetRally`) applied to newly trained units.
    pub rally: Option<Target>,
    /// Units currently garrisoned in this building (task 12.3).
    pub garrison: Vec<EntityId>,
    /// Ticks until the next tower shot may fire (task 12.2).
    pub attack_cd: u32,
    /// Healing accumulator: every 10 ticks heals each garrisoned unit by 1 HP.
    pub heal_acc: u8,
}

impl BuildingState {
    /// A finished building with no queue and no rally point.
    pub fn complete() -> Self {
        Self {
            build_ticks_left: 0,
            build_acc: 0,
            queue: Vec::new(),
            research: None,
            rally: None,
            garrison: Vec::new(),
            attack_cd: 0,
            heal_acc: 0,
        }
    }

    /// True when no construction ticks remain.
    pub fn is_complete(&self) -> bool {
        self.build_ticks_left == 0
    }
}

/// Which leg of the gather/drop-off cycle a gatherer is on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GatherPhase {
    ToNode,
    Working,
    ToDropoff,
    BackToNode,
}

/// A unit's in-progress gather cycle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatherState {
    pub target: EntityId,
    /// Resource carried toward the drop-off, in thousandths.
    pub carrying: i64,
    pub res: Resource,
    pub phase: GatherPhase,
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
    /// Ticks until the next attack may fire; 0 means ready.
    pub attack_cd: u32,
    /// The entity this unit is fighting (explicit attack or auto-acquired).
    pub target: Option<EntityId>,
    /// Where an idle unit stands; Defensive units return here after a fight.
    pub home: Pos,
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
    /// The active gather cycle, when the unit is gathering.
    pub gather: Option<GatherState>,
    /// The building this unit is garrisoned in, if any (task 12.3).
    pub garrisoned: Option<EntityId>,
    /// The order the unit had before it entered a garrison.
    pub saved_order: Option<Order>,
    /// True while a deployable siege unit is deployed (task 12.4).
    pub deployed: bool,
    /// Ticks left before a deploying unit may move or fire.
    pub deploy_ticks: u32,
}

impl UnitState {
    /// A freshly spawned unit: aggressive stance, facing east, no order, not moving.
    ///
    /// The caller positions `dest` at the entity's spawn position (`World::spawn_unit`
    /// does this for spawned units).
    pub fn idle() -> Self {
        Self {
            stance: Stance::Aggressive,
            attack_cd: 0,
            target: None,
            home: Pos::default(),
            facing: 0,
            order: Order::Idle,
            dest: Pos::default(),
            moving: false,
            route: Route::None,
            path: Vec::new(),
            wait_ticks: 0,
            repaths: 0,
            gather: None,
            garrisoned: None,
            saved_order: None,
            deployed: false,
            deploy_ticks: 0,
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
    pub building: Option<BuildingState>,
    pub resource: Option<ResourceState>,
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
            building: None,
            resource: None,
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
                attack_cd: 9,
                target: Some(EntityId {
                    index: 4,
                    generation: 1,
                }),
                home: Pos::new(50, 60),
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
                gather: Some(GatherState {
                    target: EntityId {
                        index: 9,
                        generation: 1,
                    },
                    carrying: 2500,
                    res: Resource::Timber,
                    phase: GatherPhase::ToDropoff,
                }),
                garrisoned: Some(EntityId {
                    index: 5,
                    generation: 2,
                }),
                saved_order: Some(Order::Gather {
                    target: EntityId {
                        index: 9,
                        generation: 1,
                    },
                }),
                deployed: true,
                deploy_ticks: 17,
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

        let hall = Entity {
            def: DefId(77),
            hp: 2400,
            building: Some(BuildingState::complete()),
            resource: Some(ResourceState {
                node: DefId(78),
                remaining: 200_000,
                max: 200_000,
                variant: 2,
                owner: Some(PlayerId(4)),
                animal: true,
                decay_acc: 17,
            }),
            ..sample(10, None)
        };
        let bytes = postcard::to_allocvec(&hall).expect("serialize building with resource");
        let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize building");
        assert_eq!(restored, hall);
        let resource = restored.resource.as_ref().expect("resource survives");
        assert_eq!(resource.remaining, 200_000);
        assert_eq!(resource.variant, 2);
        assert!(resource.animal);
        assert_eq!(resource.owner, Some(PlayerId(4)));
        assert_eq!(resource.decay_acc, 17);
    }

    #[test]
    fn idle_unit_state_is_aggressive_facing_east_with_no_order() {
        let unit = UnitState::idle();
        assert_eq!(
            unit,
            UnitState {
                stance: Stance::Aggressive,
                attack_cd: 0,
                target: None,
                home: Pos::default(),
                facing: 0,
                order: Order::Idle,
                dest: Pos::default(),
                moving: false,
                route: Route::None,
                path: Vec::new(),
                wait_ticks: 0,
                repaths: 0,
                gather: None,
                garrisoned: None,
                saved_order: None,
                deployed: false,
                deploy_ticks: 0,
            }
        );
        assert_eq!(unit.route, Route::None);
        assert!(unit.path.is_empty());
        assert_eq!(unit.gather, None);
    }

    #[test]
    fn building_state_complete_and_progress_checks() {
        let complete = BuildingState::complete();
        assert!(complete.is_complete());
        assert_eq!(complete.build_ticks_left, 0);
        let in_progress = BuildingState {
            build_ticks_left: 35,
            ..BuildingState::complete()
        };
        assert!(!in_progress.is_complete());
    }

    #[test]
    fn gather_order_and_phase_round_trip() {
        let target = EntityId {
            index: 12,
            generation: 2,
        };
        let order = Order::Gather { target };
        assert_eq!(order, Order::Gather { target });
        let bytes = postcard::to_allocvec(&order).expect("serialize gather order");
        let restored: Order = postcard::from_bytes(&bytes).expect("deserialize gather order");
        assert_eq!(restored, order);

        for order in [
            Order::Build { site: target },
            Order::Repair { site: target },
        ] {
            let bytes = postcard::to_allocvec(&order).expect("serialize work order");
            let restored: Order = postcard::from_bytes(&bytes).expect("deserialize work order");
            assert_eq!(restored, order);
        }

        for phase in [
            GatherPhase::ToNode,
            GatherPhase::Working,
            GatherPhase::ToDropoff,
            GatherPhase::BackToNode,
        ] {
            let bytes = postcard::to_allocvec(&phase).expect("serialize phase");
            let restored: GatherPhase = postcard::from_bytes(&bytes).expect("deserialize phase");
            assert_eq!(restored, phase);
        }
    }
}
