//! Per-player AI memory (SPEC section 7) and shared world-query helpers.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};
use hf_data::{BuildingDef, Cost};
use hf_sim::{Command, Order, World};
use serde::{Deserialize, Serialize};

use crate::build_order::{BuildPlan, BuildStep, StepAction};
use crate::difficulty::AiDifficulty;

/// Ticks a defense reaction window stays active after `attacked_at`.
pub(crate) const DEFEND_WINDOW_TICKS: u32 = 200;

/// Coarse strategic mode of one AI player.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiPhase {
    Opening,
    Growing,
    Attacking,
    Defending,
    Resigned,
}

/// Everything one AI player remembers between thinking passes.
#[derive(Clone, Debug)]
pub struct AiState {
    pub player: PlayerId,
    pub difficulty: AiDifficulty,
    pub plan: BuildPlan,
    pub last_think_tick: u32,
    pub attacked_at: Option<u32>,
    /// Entity id of the attacker recorded from `SimEvent::Attacked`.
    pub attacked_by: Option<EntityId>,
    /// Entity id of the own entity recorded from `SimEvent::Attacked`.
    pub attacked_target: Option<EntityId>,
    /// True when the recorded attack hit an own settler near the Hall.
    pub attacked_settler_near_hall: bool,
    pub scout_done: bool,
    /// Enemy definitions this AI has actually seen, fog-aware.
    pub enemy_seen: Vec<(DefId, u16)>,
    pub phase: AiPhase,
    /// Tick when the AI started considering resignation, if any.
    pub resign_since: Option<u32>,
    /// Last position of a seen hostile building (fog-aware memory).
    pub enemy_base: Option<Pos>,
}

impl AiState {
    /// Fresh state for `player` at the given difficulty.
    pub fn new(player: PlayerId, difficulty: AiDifficulty) -> Self {
        Self {
            player,
            difficulty,
            plan: BuildPlan::for_difficulty(difficulty),
            last_think_tick: 0,
            attacked_at: None,
            attacked_by: None,
            attacked_target: None,
            attacked_settler_near_hall: false,
            scout_done: false,
            enemy_seen: Vec::new(),
            phase: AiPhase::Opening,
            resign_since: None,
            enemy_base: None,
        }
    }
}

/// Live, ungarrisoned settler ids owned by `player`, sorted by `EntityId`.
pub(crate) fn own_settlers(world: &World, player: PlayerId) -> Vec<EntityId> {
    let mut ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| entity.owner == player)
        .filter(|entity| {
            entity
                .unit
                .as_ref()
                .is_some_and(|unit| unit.garrisoned.is_none())
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == "settler")
        })
        .map(|entity| entity.id)
        .collect();
    ids.sort();
    ids
}

/// Number of live, ungarrisoned settlers owned by `player`.
pub(crate) fn own_settler_count(world: &World, player: PlayerId) -> u16 {
    own_settlers(world, player).len() as u16
}

/// Every unit id already referenced by an issued command.
pub(crate) fn claimed_units(cmds: &[Command]) -> Vec<EntityId> {
    let mut out = Vec::new();
    for command in cmds {
        let units = match command {
            Command::Move { units, .. }
            | Command::AttackMove { units, .. }
            | Command::Attack { units, .. }
            | Command::Gather { units, .. }
            | Command::Build { units, .. }
            | Command::Repair { units, .. }
            | Command::Patrol { units, .. }
            | Command::Guard { units, .. }
            | Command::Follow { units, .. }
            | Command::Stop { units }
            | Command::SetStance { units, .. }
            | Command::SetFormation { units, .. }
            | Command::Garrison { units, .. }
            | Command::Deploy { units, .. } => units,
            _ => continue,
        };
        for &id in units {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// Top-left tile of a building entity at `pos` with `def`.
pub(crate) fn building_origin(def: &BuildingDef, pos: Pos) -> Tile {
    let x = (i64::from(pos.x) - i64::from(def.w) * 500).div_euclid(1000);
    let y = (i64::from(pos.y) - i64::from(def.h) * 500).div_euclid(1000);
    Tile {
        x: u16::try_from(x).unwrap_or(0),
        y: u16::try_from(y).unwrap_or(0),
    }
}

/// True when `player` owns a building of `def`.
pub(crate) fn has_building(
    world: &World,
    player: PlayerId,
    def: DefId,
    complete_only: bool,
) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity.def == def
            && entity
                .building
                .as_ref()
                .is_some_and(|state| !complete_only || state.is_complete())
    })
}

/// True when `player` has an unfinished construction site of `def`.
pub(crate) fn has_incomplete(world: &World, player: PlayerId, def: DefId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity.def == def
            && entity
                .building
                .as_ref()
                .is_some_and(|state| !state.is_complete())
    })
}

/// True when every component of `cost` is affordable for `player`.
pub(crate) fn affordable(world: &World, player: PlayerId, cost: &Cost) -> bool {
    let Some(p) = world.player(player) else {
        return false;
    };
    Resource::ALL
        .iter()
        .all(|&res| p.resources[res.index()] >= cost.get(res))
}

/// True when `player` could issue a valid `Build` for `def` right now.
pub(crate) fn can_start_building(world: &World, player: PlayerId, def: DefId) -> bool {
    let Some(building) = world.data.building(def) else {
        return false;
    };
    let Some(p) = world.player(player) else {
        return false;
    };
    building.era <= p.era
        && building
            .requires_tech
            .is_none_or(|tech| world.has_tech(player, tech))
        && building
            .needs
            .iter()
            .all(|&need| has_building(world, player, need, true))
        && world.faction_allows_def(player, def)
        && affordable(world, player, &world.building_cost(player, building))
}

/// Top-left tile of `player`'s first complete Hall.
pub(crate) fn home_center(world: &World, player: PlayerId) -> Option<Tile> {
    let hall_key = world.data.building_key("hall")?;
    let mut best: Option<(EntityId, Tile)> = None;
    for entity in world.entities.iter() {
        if entity.owner != player || entity.def != hall_key {
            continue;
        }
        let complete = entity
            .building
            .as_ref()
            .is_some_and(|state| state.is_complete());
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        if !complete {
            continue;
        }
        let origin = building_origin(def, entity.pos);
        if best.is_none_or(|(id, _)| entity.id < id) {
            best = Some((entity.id, origin));
        }
    }
    best.map(|(_, tile)| tile)
}

/// True when `cmds` already contains a `Build` for `def`.
pub(crate) fn has_build_cmd(cmds: &[Command], def: DefId) -> bool {
    cmds.iter()
        .any(|cmd| matches!(cmd, Command::Build { def: d, .. } if *d == def))
}

pub(crate) fn valid_target(world: &World, target: EntityId) -> bool {
    world
        .entities
        .get(target)
        .and_then(|entity| entity.resource.as_ref())
        .is_some_and(|resource| resource.remaining > 0)
}

pub(crate) fn is_idle(world: &World, id: EntityId) -> bool {
    let Some(entity) = world.entities.get(id) else {
        return false;
    };
    let Some(unit) = entity.unit.as_ref() else {
        return false;
    };
    match unit.order {
        Order::Idle => true,
        Order::Gather { target } => unit.gather.is_none() || !valid_target(world, target),
        _ => false,
    }
}

pub(crate) fn target_yields(world: &World, target: EntityId) -> Option<Resource> {
    let entity = world.entities.get(target)?;
    let resource = entity.resource.as_ref()?;
    let node = world.data.node(resource.node)?;
    Some(node.yields)
}

pub(crate) fn is_gathering(world: &World, id: EntityId) -> Option<(EntityId, Resource)> {
    let entity = world.entities.get(id)?;
    let unit = entity.unit.as_ref()?;
    let Order::Gather { target } = unit.order else {
        return None;
    };
    if unit.gather.is_none() || !valid_target(world, target) {
        return None;
    }
    Some((target, target_yields(world, target)?))
}

pub(crate) fn gather_counts(world: &World, player: PlayerId, claimed: &[EntityId]) -> [i32; 4] {
    let mut counts = [0i32; 4];
    for id in own_settlers(world, player) {
        if claimed.contains(&id) {
            continue;
        }
        if let Some((_, res)) = is_gathering(world, id) {
            counts[res.index()] += 1;
        }
    }
    counts
}

pub(crate) fn queued_all(world: &World, player: PlayerId) -> u16 {
    let mut total = 0u16;
    for entity in world.entities.iter() {
        if entity.owner == player
            && let Some(building) = entity.building.as_ref()
        {
            total = total.saturating_add(building.queue.len() as u16);
        }
    }
    total
}

/// Cost of the plan step for `player`, if its key resolves.
pub(crate) fn step_cost(world: &World, player: PlayerId, step: &BuildStep) -> Option<Cost> {
    match step.action {
        StepAction::Build => {
            let def = world.data.building_key(&step.key)?;
            let building = world.data.building(def)?;
            Some(world.building_cost(player, building))
        }
        StepAction::Research => {
            let def = world.data.tech_key(&step.key)?;
            let tech = world.data.tech(def)?;
            Some(world.tech_cost(player, tech))
        }
    }
}

/// Gatherer resource weights, boosted for resources the current step lacks.
pub(crate) fn gather_weights(world: &World, state: &AiState) -> [i32; 4] {
    let mut weights = [450, 350, 150, 50];
    let player = state.player;
    if let Some(step) = state.plan.current()
        && let Some(cost) = step_cost(world, player, step)
    {
        let have = world.player(player);
        for (index, res) in Resource::ALL.iter().enumerate() {
            let need = cost.get(*res);
            if need > 0 {
                if have.is_some_and(|p| p.resources[res.index()] < need) {
                    weights[index] += 400;
                } else {
                    weights[index] = weights[index].min(20);
                }
            }
        }
    }
    weights
}

/// Largest-remainder split of `total` gatherers across the four resources.
pub(crate) fn desired_counts(total: i32, weights: [i32; 4]) -> [i32; 4] {
    let sum = weights.iter().sum::<i32>().max(1);
    let mut out = [0i32; 4];
    let mut rem = [0i32; 4];
    for index in 0..4 {
        let num = total * weights[index];
        out[index] = num / sum;
        rem[index] = num % sum;
    }
    let mut left = total - out.iter().sum::<i32>();
    while left > 0 {
        let mut best: Option<usize> = None;
        for index in 0..4 {
            if rem[index] < 0 {
                continue;
            }
            if best.is_none_or(|b| rem[index] > rem[b]) {
                best = Some(index);
            }
        }
        let Some(pick) = best else {
            break;
        };
        out[pick] += 1;
        rem[pick] = -1;
        left -= 1;
    }
    out
}

/// True when a live visible tusker is within `radius` tiles of `tile`.
///
/// With `use_fog` set, hidden tuskers are ignored so the AI never cheats.
pub(crate) fn near_tusker(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    tile: Tile,
    radius: i32,
) -> bool {
    let Some(tusker) = world.data.node_key("tusker") else {
        return false;
    };
    world.entities.iter().any(|entity| {
        let Some(resource) = entity.resource.as_ref() else {
            return false;
        };
        if use_fog && !world.is_visible(player, entity.pos.tile()) {
            return false;
        }
        resource.node == tusker
            && resource.animal
            && resource.remaining > 0
            && i32::from(entity.pos.tile().x).abs_diff(i32::from(tile.x)) <= radius as u32
            && i32::from(entity.pos.tile().y).abs_diff(i32::from(tile.y)) <= radius as u32
    })
}
