//! Command handlers for building, repair, training, queue cancellation and rally points.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};

use crate::command::Target;
use crate::entity::{
    BuildingState, GatherState, Order, QueueItem, ResourceState, Route, UnitState,
};
use crate::world::World;

/// Maximum number of queued units per building.
pub(crate) const MAX_QUEUE: usize = 5;

/// Resource components in stockpile order.
const COMPONENTS: [Resource; 4] = [
    Resource::Food,
    Resource::Timber,
    Resource::Gold,
    Resource::Stone,
];

/// `Build`: starts a building site and orders the valid builders to it.
pub(crate) fn build_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    def: DefId,
    tile: Tile,
) -> bool {
    let Some(building_def) = world.data.building(def) else {
        return false;
    };
    let Some(player) = world.player(issuer) else {
        return false;
    };
    if building_def.era > player.era {
        return false;
    }
    if let Some(tech) = building_def.requires_tech
        && !world.has_tech(issuer, tech)
    {
        return false;
    }
    if !needs_met(world, issuer, &building_def.needs) {
        return false;
    }
    if !world.can_place(def, tile) || world.footprint_has_unit(building_def, tile) {
        return false;
    }
    let cost = world.building_cost(issuer, building_def);
    if !affordable(&player.resources, &cost) {
        return false;
    }
    let special = crate::apply_naval::builder_special(building_def);
    let builders = eligible_units(world, issuer, units, special);
    if builders.is_empty() {
        return false;
    }

    let site = match spawn_site(world, def, issuer, tile) {
        Some(site) => site,
        None => return false,
    };
    if let Some(player) = world.players.get_mut(issuer.index()) {
        deduct(&mut player.resources, &cost);
    }
    let site_pos = world.entities.get(site).map_or(Pos::default(), |e| e.pos);
    for id in builders {
        if let Some(unit) = unit_mut(world, id) {
            start_work(unit, Order::Build { site }, site_pos);
        }
    }
    true
}

/// `Repair`: sends every owned repair-capable unit to an own damaged building.
pub(crate) fn repair_command(
    world: &mut World,
    issuer: PlayerId,
    units: &[EntityId],
    target: EntityId,
) -> bool {
    let Some(building) = world.entities.get(target) else {
        return false;
    };
    if building.owner != issuer || building.building.is_none() {
        return false;
    }
    let target_pos = building.pos;
    let Some(def) = world.data.building(building.def) else {
        return false;
    };
    if building.hp >= world.building_hp_max(issuer, def) {
        return false;
    }
    let workers = eligible_units(world, issuer, units, "repair");
    if workers.is_empty() {
        return false;
    }
    for id in workers {
        if let Some(unit) = unit_mut(world, id) {
            start_work(unit, Order::Repair { site: target }, target_pos);
        }
    }
    true
}

/// `Train`: queues up to `count` units behind the building's existing queue.
pub(crate) fn train_command(
    world: &mut World,
    issuer: PlayerId,
    building: EntityId,
    def: DefId,
    count: u16,
) -> bool {
    let Some(entity) = world.entities.get(building) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some(state) = entity.building.as_ref() else {
        return false;
    };
    if !state.is_complete() {
        return false;
    }
    let Some(unit_def) = world.data.unit(def) else {
        return false;
    };
    if !world.faction_allows_def(issuer, def) {
        return false;
    }
    if unit_def.from != Some(entity.def) {
        return false;
    }
    if let Some(tech) = unit_def.requires_tech
        && !world.has_tech(issuer, tech)
    {
        return false;
    }
    let Some(player) = world.player(issuer) else {
        return false;
    };
    if unit_def.era > player.era {
        return false;
    }
    let cost = world.unit_cost(issuer, unit_def);
    let train_permille = world
        .unit_stat(issuer, unit_def, hf_data::Stat::TrainPermille)
        .max(0);
    let train_ticks =
        u32::try_from(i64::from(unit_def.train_ticks) * i64::from(train_permille) / 1000)
            .unwrap_or(u32::MAX)
            .max(1);

    let mut changed = false;
    for _ in 0..count {
        let Some(state) = world
            .entities
            .get(building)
            .and_then(|entity| entity.building.as_ref())
        else {
            break;
        };
        if state.queue.len() >= MAX_QUEUE {
            break;
        }
        let used = world
            .pop_used(issuer)
            .saturating_add(queued_units(world, issuer));
        if used >= world.pop_cap(issuer) {
            break;
        }
        let Some(player) = world.player(issuer) else {
            break;
        };
        if !affordable(&player.resources, &cost) {
            break;
        }
        if let Some(player) = world.players.get_mut(issuer.index()) {
            deduct(&mut player.resources, &cost);
        }
        if let Some(state) = world
            .entities
            .get_mut(building)
            .and_then(|entity| entity.building.as_mut())
        {
            state.queue.push(QueueItem {
                def,
                ticks_left: train_ticks,
                paid: cost,
            });
        }
        changed = true;
    }
    changed
}

/// `CancelQueue`: removes one queued item and refunds its full cost.
pub(crate) fn cancel_queue_command(
    world: &mut World,
    issuer: PlayerId,
    building: EntityId,
    slot: u16,
) -> bool {
    let item = {
        let Some(entity) = world.entities.get(building) else {
            return false;
        };
        if entity.owner != issuer {
            return false;
        }
        let Some(state) = entity.building.as_ref() else {
            return false;
        };
        let Some(item) = state.queue.get(usize::from(slot)).copied() else {
            return false;
        };
        item
    };
    let cost = item.paid;
    if let Some(player) = world.players.get_mut(issuer.index()) {
        for resource in COMPONENTS {
            player.resources[resource.index()] += cost.get(resource);
        }
    }
    if let Some(state) = world
        .entities
        .get_mut(building)
        .and_then(|entity| entity.building.as_mut())
    {
        state.queue.remove(usize::from(slot));
    }
    true
}

/// `SetRally`: stores a rally target on an own building.
pub(crate) fn set_rally_command(
    world: &mut World,
    issuer: PlayerId,
    building: EntityId,
    target: Target,
) -> bool {
    let Some(entity) = world.entities.get_mut(building) else {
        return false;
    };
    if entity.owner != issuer {
        return false;
    }
    let Some(state) = entity.building.as_mut() else {
        return false;
    };
    state.rally = Some(target);
    true
}

/// All unique owned units in `units` with the given special ability.
fn eligible_units(
    world: &World,
    issuer: PlayerId,
    units: &[EntityId],
    special: &str,
) -> Vec<EntityId> {
    let mut eligible = Vec::new();
    for &id in units {
        if eligible.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        if entity.owner != issuer || entity.unit.is_none() {
            continue;
        }
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        if !def.special.iter().any(|name| name == special) {
            continue;
        }
        eligible.push(id);
    }
    eligible
}

/// True when every required building exists, is own and is complete.
fn needs_met(world: &World, owner: PlayerId, needs: &[DefId]) -> bool {
    needs.iter().all(|&need| {
        world.entities.iter().any(|entity| {
            entity.owner == owner
                && entity.def == need
                && entity
                    .building
                    .as_ref()
                    .is_some_and(BuildingState::is_complete)
        })
    })
}

/// True when the stockpile covers every component of `cost`.
fn affordable(resources: &[i64; 4], cost: &hf_data::Cost) -> bool {
    COMPONENTS
        .iter()
        .all(|&resource| resources[resource.index()] >= cost.get(resource))
}

/// Subtracts every component of `cost` from the stockpile.
fn deduct(resources: &mut [i64; 4], cost: &hf_data::Cost) {
    for resource in COMPONENTS {
        resources[resource.index()] -= cost.get(resource);
    }
}

/// Number of units queued in all of the player's buildings.
fn queued_units(world: &World, player: PlayerId) -> u16 {
    let mut total = 0u16;
    for entity in world.entities.iter() {
        if entity.owner != player {
            continue;
        }
        if let Some(building) = entity.building.as_ref() {
            let len = u16::try_from(building.queue.len()).unwrap_or(u16::MAX);
            total = total.saturating_add(len);
        }
    }
    total
}

/// Inserts an under-construction building of `def` with its top-left tile at `tile`.
fn spawn_site(world: &mut World, def: DefId, owner: PlayerId, tile: Tile) -> Option<EntityId> {
    let (w, h, hp, ticks, is_field, field_node) = {
        let building = world.data.building(def)?;
        (
            building.w,
            building.h,
            building.hp,
            building.build_ticks,
            building.key == "field",
            world.data.node_key("field"),
        )
    };
    let pos = Pos::new(
        i32::from(tile.x) * 1000 + i32::from(w) * 500,
        i32::from(tile.y) * 1000 + i32::from(h) * 500,
    );
    let id = world.entities.insert(def, owner, pos, (hp / 10).max(1));
    let entity = world.entities.get_mut(id)?;
    entity.building = Some(BuildingState {
        build_ticks_left: ticks,
        ..BuildingState::complete()
    });
    entity.resource = if is_field {
        field_node.map(|node| ResourceState {
            node,
            remaining: 200_000,
            max: 200_000,
            variant: 0,
            owner: Some(owner),
            animal: false,
            decay_acc: 0,
        })
    } else {
        None
    };
    Some(id)
}

/// Mutable unit state of a live unit entity.
fn unit_mut(world: &mut World, id: EntityId) -> Option<&mut UnitState> {
    world.entities.get_mut(id)?.unit.as_mut()
}

/// Resets a unit's routing state and gives it a work order toward `dest`.
fn start_work(unit: &mut UnitState, order: Order, dest: Pos) {
    unit.target = None;
    unit.order = order;
    unit.dest = dest;
    unit.moving = true;
    unit.route = Route::None;
    unit.path.clear();
    unit.gather = None;
    unit.wait_ticks = 0;
    unit.repaths = 0;
}

/// A gather state aimed at the resource entity `target`, if it carries resource state.
pub(crate) fn gather_state_for(world: &World, target: EntityId) -> Option<GatherState> {
    let entity = world.entities.get(target)?;
    let resource = entity.resource.as_ref()?;
    let node = world.data.node(resource.node)?;
    Some(GatherState {
        target,
        carrying: 0,
        res: node.yields,
        phase: crate::entity::GatherPhase::ToNode,
    })
}
