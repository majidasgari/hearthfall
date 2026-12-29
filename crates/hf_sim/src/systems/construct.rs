//! Construction and repair system (phase 08, task 7.2).
//!
//! Runs after gathering and before production. Construction turns the builder
//! speed of every unit standing at a site into build ticks; repair heals two hit
//! points per tick and charges the unit's owner in thousandths of the building's
//! cost per hit point.

use hf_core::{EntityId, PlayerId, Pos, Resource};
use hf_data::{BuildingDef, Cost, Stat, UnitDef};

use crate::apply_build::gather_state_for;
use crate::entity::{Order, Route};
use crate::event::SimEvent;
use crate::world::{World, building_footprint, building_origin};

/// Resource components in stockpile order.
const COMPONENTS: [Resource; 4] = [
    Resource::Food,
    Resource::Timber,
    Resource::Gold,
    Resource::Stone,
];
/// Chebyshev tile distance from the footprint within which a unit may work.
const WORK_REACH: i32 = 1;
/// Chebyshev tile range of a drop-off building's automatic gather target.
const DROPOFF_RANGE: i32 = 12;
/// Hit points one repairer restores per tick.
const REPAIR_PER_TICK: i32 = 2;
/// Accumulator speed of the first builder.
const BUILDER_SPEED: u64 = 100;
/// Extra accumulator speed for every additional builder.
const EXTRA_BUILDER_SPEED: u64 = 35;
/// Accumulator units in one whole build tick.
const ACC_SCALE: u64 = 100;

/// Runs construction and then repair for the current tick.
pub fn run(world: &mut World, events: &mut Vec<SimEvent>) {
    construct(world, events);
    repair(world);
}

/// The tile rectangle a unit may work from: the footprint grown by one tile.
struct WorkArea {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl WorkArea {
    /// The work area of a building of `def` centered at `pos`.
    fn around(def: &BuildingDef, pos: Pos) -> Option<Self> {
        let origin = building_origin(def, pos)?;
        let (top_left, bottom_right) = building_footprint(def, origin);
        Some(Self {
            min_x: i32::from(top_left.x) - WORK_REACH,
            min_y: i32::from(top_left.y) - WORK_REACH,
            max_x: i32::from(bottom_right.x) + WORK_REACH,
            max_y: i32::from(bottom_right.y) + WORK_REACH,
        })
    }

    /// True when the tile containing `pos` lies in the expanded footprint.
    fn contains(&self, pos: Pos) -> bool {
        let tile = pos.tile();
        let x = i32::from(tile.x);
        let y = i32::from(tile.y);
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }
}

/// Advances every incomplete building in entity slot order.
fn construct(world: &mut World, events: &mut Vec<SimEvent>) {
    let sites: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity
                .building
                .as_ref()
                .is_some_and(|state| state.build_ticks_left != 0)
        })
        .map(|entity| entity.id)
        .collect();
    for site in sites {
        construct_site(world, site, events);
    }
}

/// Applies one tick of construction to a single building site.
fn construct_site(world: &mut World, site: EntityId, events: &mut Vec<SimEvent>) {
    let Some(entity) = world.entities.get(site) else {
        return;
    };
    let Some(state) = entity.building.as_ref() else {
        return;
    };
    if state.build_ticks_left == 0 {
        return;
    }
    let Some(def) = world.data.building(entity.def) else {
        return;
    };
    let Some(area) = WorkArea::around(def, entity.pos) else {
        return;
    };
    let owner = entity.owner;
    let max_hp = world.building_hp_max(owner, def);
    let dropoff = def.dropoff.clone();
    let builders = working_builders(world, site, owner, &area);
    let count = builders.len();
    if count == 0 {
        return;
    }
    let mut speed = 0u64;
    for (index, &builder) in builders.iter().enumerate() {
        let permille = {
            let Some(unit_def) = world
                .entities
                .get(builder)
                .and_then(|entity| world.data.unit(entity.def))
            else {
                continue;
            };
            world.unit_stat(owner, unit_def, Stat::BuildPermille)
        };
        let base = if index == 0 {
            BUILDER_SPEED
        } else {
            EXTRA_BUILDER_SPEED
        };
        let scale = u64::try_from(permille.max(0)).unwrap_or(0);
        speed = speed.saturating_add(base.saturating_mul(scale) / 1000);
    }
    if speed == 0 {
        return;
    }
    let completed = {
        let Some(state) = world
            .entities
            .get_mut(site)
            .and_then(|entity| entity.building.as_mut())
        else {
            return;
        };
        let acc = u64::from(state.build_acc).saturating_add(speed);
        let progress = u32::try_from(acc / ACC_SCALE).unwrap_or(u32::MAX);
        state.build_acc = (acc % ACC_SCALE) as u16;
        state.build_ticks_left = state.build_ticks_left.saturating_sub(progress);
        state.build_ticks_left == 0
    };
    if !completed {
        return;
    }
    if let Some(entity) = world.entities.get_mut(site) {
        entity.hp = max_hp;
    }
    crate::apply_naval::attach_trap_resource(world, site);
    events.push(SimEvent::Built { id: site });
    let workers: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.order == Order::Build { site })
        })
        .map(|entity| entity.id)
        .collect();
    for worker in workers {
        finish_build_work(world, worker, &dropoff, &area);
    }
}

/// Owned units of `owner` with a build order for `site` inside the work area.
fn working_builders(
    world: &World,
    site: EntityId,
    owner: PlayerId,
    area: &WorkArea,
) -> Vec<EntityId> {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner
                && entity.unit.as_ref().is_some_and(|unit| {
                    unit.order == Order::Build { site } && area.contains(entity.pos)
                })
                && world.data.unit(entity.def).is_some()
        })
        .map(|entity| entity.id)
        .collect()
}

/// Ends one unit's construction work: auto-gather a drop-off node or go idle.
fn finish_build_work(world: &mut World, id: EntityId, dropoff: &[Resource], area: &WorkArea) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    let target = if !dropoff.is_empty() && area.contains(pos) {
        let worker_def = world
            .entities
            .get(id)
            .and_then(|entity| world.data.unit(entity.def));
        worker_def.and_then(|worker_def| nearest_dropoff_node(world, pos, dropoff, worker_def))
    } else {
        None
    };
    if let Some(target) = target {
        start_gather(world, id, target);
        return;
    }
    reset_idle(world, id);
}

/// Nearest resource entity within [`DROPOFF_RANGE`] whose yields a drop-off
/// accepts and that `worker_def` is allowed to gather.
fn nearest_dropoff_node(
    world: &World,
    pos: Pos,
    dropoff: &[Resource],
    worker_def: &UnitDef,
) -> Option<EntityId> {
    let mut best: Option<(i32, EntityId)> = None;
    for entity in world.entities.iter() {
        let Some(resource) = entity.resource.as_ref() else {
            continue;
        };
        if resource.remaining <= 0 {
            continue;
        }
        let Some(node) = world.data.node(resource.node) else {
            continue;
        };
        if !dropoff.contains(&node.yields) {
            continue;
        }
        if !crate::gather_rules::can_gather(worker_def, node) {
            continue;
        }
        let distance = pos.chebyshev_tiles(entity.pos);
        if distance > DROPOFF_RANGE {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_distance, best_id)) => {
                distance < best_distance || (distance == best_distance && entity.id < best_id)
            }
        };
        if better {
            best = Some((distance, entity.id));
        }
    }
    best.map(|(_, id)| id)
}

/// Starts a fresh gather cycle on `target` for unit `id`.
fn start_gather(world: &mut World, id: EntityId, target: EntityId) {
    let Some(gather) = gather_state_for(world, target) else {
        reset_idle(world, id);
        return;
    };
    let Some(dest) = world.entities.get(target).map(|entity| entity.pos) else {
        reset_idle(world, id);
        return;
    };
    let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    else {
        return;
    };
    unit.order = Order::Gather { target };
    unit.gather = Some(gather);
    unit.dest = dest;
    unit.moving = true;
    unit.route = Route::None;
    unit.path.clear();
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// Resets a unit to idle at its current position, keeping stance and facing.
fn reset_idle(world: &mut World, id: EntityId) {
    let Some(pos) = world.entities.get(id).map(|entity| entity.pos) else {
        return;
    };
    let Some(unit) = world
        .entities
        .get_mut(id)
        .and_then(|entity| entity.unit.as_mut())
    else {
        return;
    };
    unit.order = Order::Idle;
    unit.dest = pos;
    unit.moving = false;
    unit.route = Route::None;
    unit.path.clear();
    unit.gather = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// Heals every damaged building targeted by a repair-ordered unit, in slot order.
fn repair(world: &mut World) {
    let workers: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity
                .unit
                .as_ref()
                .is_some_and(|unit| matches!(unit.order, Order::Repair { .. }))
        })
        .map(|entity| entity.id)
        .collect();
    for worker in workers {
        repair_one(world, worker);
    }
}

/// Applies one tick of repair for a single unit.
fn repair_one(world: &mut World, worker: EntityId) {
    let Some(site) = repair_order(world, worker) else {
        return;
    };
    let Some((max_hp, hp, area, cost)) = repair_target(world, site) else {
        reset_idle(world, worker);
        return;
    };
    if hp >= max_hp {
        reset_idle(world, worker);
        return;
    }
    let Some(unit_pos) = world.entities.get(worker).map(|entity| entity.pos) else {
        return;
    };
    if !area.contains(unit_pos) {
        return;
    }
    let Some(payer) = world.entities.get(worker).map(|entity| entity.owner) else {
        return;
    };
    let heal = (max_hp - hp).min(REPAIR_PER_TICK);
    let max_hp = i64::from(max_hp.max(1));
    let costs = COMPONENTS.map(|resource| {
        let per_hp = cost.get(resource) / max_hp;
        per_hp.saturating_mul(i64::from(heal))
    });
    let affordable = match world.players.get(payer.index()) {
        Some(player) => COMPONENTS
            .iter()
            .enumerate()
            .all(|(index, resource)| player.resources[resource.index()] >= costs[index]),
        None => false,
    };
    if !affordable {
        reset_idle(world, worker);
        return;
    }
    if let Some(player) = world.players.get_mut(payer.index()) {
        for (index, resource) in COMPONENTS.iter().enumerate() {
            player.resources[resource.index()] -= costs[index];
        }
    }
    if let Some(entity) = world.entities.get_mut(site) {
        entity.hp = hp + heal;
    }
}

/// The site of a unit's repair order, if it has one.
fn repair_order(world: &World, worker: EntityId) -> Option<EntityId> {
    let unit = world.entities.get(worker)?.unit.as_ref()?;
    match unit.order {
        Order::Repair { site } => Some(site),
        _ => None,
    }
}

/// Max hp, current hp, work area and cost of a live building target.
fn repair_target(world: &World, site: EntityId) -> Option<(i32, i32, WorkArea, Cost)> {
    let entity = world.entities.get(site)?;
    entity.building.as_ref()?;
    let def = world.data.building(entity.def)?;
    let area = WorkArea::around(def, entity.pos)?;
    Some((
        world.building_hp_max(entity.owner, def),
        entity.hp,
        area,
        def.cost,
    ))
}
