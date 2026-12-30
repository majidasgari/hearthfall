//! The core entity record stored in the simulation world.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};
use hf_data::Cost;
use serde::{Deserialize, Serialize};

use crate::command::{Formation, Stance, Target};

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
    /// Walk back and forth between `a` and `b` until another order.
    Patrol {
        a: Pos,
        b: Pos,
        going_to_b: bool,
    },
    /// Stay near and defend `target`.
    Guard {
        target: EntityId,
    },
    /// Stay within 1.5 tiles of `target`.
    Follow {
        target: EntityId,
    },
}

/// One queued unit in a building's training queue.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    /// The unit definition to train.
    pub def: DefId,
    /// Ticks left on this item; only the front item counts down.
    pub ticks_left: u32,
    /// Cost actually paid for this item, refunded on cancellation (task 15.1).
    #[serde(default)]
    pub paid: Cost,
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
    /// Cost actually paid for the active research, refunded on cancellation.
    #[serde(default)]
    pub research_paid: Cost,
    /// True when the active research used the free-first-Abbey-tech bonus.
    #[serde(default)]
    pub research_free: bool,
    /// Rally point (`SetRally`) applied to newly trained units.
    pub rally: Option<Target>,
    /// Units currently garrisoned in this building (task 12.3).
    pub garrison: Vec<EntityId>,
    /// Ticks until the next tower shot may fire (task 12.2).
    pub attack_cd: u32,
    /// Healing accumulator: every 10 ticks heals each garrisoned unit by 1 HP.
    pub heal_acc: u8,
    /// Relics deposited in this Abbey (task 14.2).
    pub relics: u8,
}

impl BuildingState {
    /// A finished building with no queue and no rally point.
    pub fn complete() -> Self {
        Self {
            build_ticks_left: 0,
            build_acc: 0,
            queue: Vec::new(),
            research: None,
            research_paid: Cost::default(),
            research_free: false,
            rally: None,
            garrison: Vec::new(),
            attack_cd: 0,
            heal_acc: 0,
            relics: 0,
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
    /// Units carried by a transport ship (phase 14).
    pub garrison: Vec<EntityId>,
    /// The order the unit had before it entered a garrison.
    pub saved_order: Option<Order>,
    /// True while a deployable siege unit is deployed (task 12.4).
    pub deployed: bool,
    /// Ticks left before a deploying unit may move or fire.
    pub deploy_ticks: u32,
    /// Ticks until a chaplain may start another conversion (task 14.1).
    pub faith_cd: u32,
    /// Remaining ticks of the current conversion attempt (0 = none).
    pub convert_progress: u32,
    /// True while a chaplain carries a relic (task 14.2).
    pub carrying_relic: bool,
    /// Healing accumulator: every 10 ticks heals the current target by 1 HP.
    pub heal_acc: u8,
    /// Entity currently being healed by this chaplain.
    pub heal_target: Option<EntityId>,
    /// Trade route home building (task 14.4).
    pub trade_home: Option<EntityId>,
    /// Current far trade destination.
    pub trade_far: Option<EntityId>,
    /// Trade leg: 0 = outbound to far market, 1 = returning home.
    pub trade_leg: u8,
    /// Ticks left on the Steppe Lasso slow (task 15.1).
    #[serde(default)]
    pub slow_ticks: u32,
    /// Movement-speed multiplier while slowed, in permille.
    #[serde(default = "default_slow_permille")]
    pub slow_permille: u16,
    /// Selected group formation for group moves.
    pub formation: Formation,
    /// Group-move speed cap in position units per second (0 = none).
    pub speed_cap: i32,
    /// FIFO of queued orders (waypoints) that start when the current order ends.
    pub order_queue: Vec<Order>,
    /// Speed cap for each queued order, parallel to `order_queue` (0 = no cap).
    #[serde(default)]
    pub queued_speed_caps: Vec<i32>,
}

fn default_slow_permille() -> u16 {
    1000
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
            garrison: Vec::new(),
            saved_order: None,
            deployed: false,
            deploy_ticks: 0,
            faith_cd: 0,
            convert_progress: 0,
            carrying_relic: false,
            heal_acc: 0,
            heal_target: None,
            trade_home: None,
            trade_far: None,
            trade_leg: 0,
            slow_ticks: 0,
            slow_permille: 1000,
            formation: Formation::Line,
            speed_cap: 0,
            order_queue: Vec::new(),
            queued_speed_caps: Vec::new(),
        }
    }

    /// Pushes an order and its speed cap (0 = no cap) onto the order queue.
    pub fn push_queued_order(&mut self, order: Order, speed_cap: i32) {
        self.order_queue.push(order);
        self.queued_speed_caps.push(speed_cap);
    }

    /// Clears all queued orders and their speed caps together.
    pub fn clear_queued_orders(&mut self) {
        self.order_queue.clear();
        self.queued_speed_caps.clear();
    }

    /// Pops the front queued order together with its speed cap (0 when absent).
    pub fn pop_queued_order(&mut self) -> Option<(Order, i32)> {
        if self.order_queue.is_empty() {
            return None;
        }
        let order = self.order_queue.remove(0);
        let speed_cap = if self.queued_speed_caps.is_empty() {
            0
        } else {
            self.queued_speed_caps.remove(0)
        };
        Some((order, speed_cap))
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
#[path = "entity_tests.rs"]
mod tests;
