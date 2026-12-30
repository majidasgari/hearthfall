//! Economy balancer: gatherer assignment, houses, fields, drop-offs and repair.

use hf_core::{EntityId, PlayerId, Pos, Resource, Tile};
use hf_sim::{Command, Order, World};

use crate::build_order::{BuildPlan, StepAction};
use crate::state::{self, AiPhase, AiState};

/// One economy thinking pass for `state.player`. Never mutates `world`.
pub fn think(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    let player = state.player;
    if state.phase == AiPhase::Resigned || world.player(player).is_none() {
        return;
    }
    let mut claimed = state::claimed_units(cmds);
    try_repair(world, player, cmds, &mut claimed);
    try_cottage(world, state, cmds, &mut claimed);
    try_field(world, state, cmds, &mut claimed);
    try_dropoffs(world, state, cmds, &mut claimed);
    try_market(world, state, cmds);
    crate::economy_gather::assign_gatherers(world, state, cmds, &claimed);
}

/// True when `cost` can be paid while keeping the current plan step affordable.
fn can_spend(world: &World, state: &AiState, cost: &hf_data::Cost) -> bool {
    let Some(player) = world.player(state.player) else {
        return false;
    };
    let reserve = state
        .plan
        .current()
        .and_then(|step| state::step_cost(world, state.player, step));
    for res in Resource::ALL {
        let spend = cost.get(res);
        if spend <= 0 {
            continue;
        }
        let need = spend + reserve.map_or(0, |c| c.get(res));
        if player.resources[res.index()] < need {
            return false;
        }
    }
    true
}

fn try_repair(
    world: &World,
    player: PlayerId,
    cmds: &mut Vec<Command>,
    claimed: &mut Vec<EntityId>,
) {
    let mut damaged: Vec<(EntityId, Pos)> = Vec::new();
    for entity in world.entities.iter() {
        if entity.owner != player {
            continue;
        }
        let Some(building) = entity.building.as_ref() else {
            continue;
        };
        if !building.is_complete() {
            continue;
        }
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        let max = world.building_hp_max(player, def);
        if max <= 0 || i64::from(entity.hp) * 100 >= i64::from(max) * 70 {
            continue;
        }
        let already = world.entities.iter().any(|other| {
            other.owner == player
                && other
                    .unit
                    .as_ref()
                    .is_some_and(|u| matches!(u.order, Order::Repair { site } if site == entity.id))
        }) || cmds
            .iter()
            .any(|cmd| matches!(cmd, Command::Repair { target, .. } if *target == entity.id));
        if !already {
            damaged.push((entity.id, entity.pos));
        }
    }
    damaged.sort();
    for (building, pos) in damaged {
        let mut best: Option<(u8, i64, EntityId)> = None;
        for id in state::own_settlers(world, player) {
            if claimed.contains(&id) {
                continue;
            }
            let Some(entity) = world.entities.get(id) else {
                continue;
            };
            let Some(unit_state) = entity.unit.as_ref() else {
                continue;
            };
            if matches!(unit_state.order, Order::Build { .. } | Order::Repair { .. }) {
                continue;
            }
            let priority = if state::is_idle(world, id) {
                0
            } else if state::is_gathering(world, id).is_some()
                || matches!(unit_state.order, Order::Gather { .. })
            {
                1
            } else {
                2
            };
            let key = (priority, entity.pos.dist_sq(pos), id);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        if let Some((_, _, unit)) = best {
            cmds.push(Command::Repair {
                units: vec![unit],
                target: building,
                queue: false,
            });
            claimed.push(unit);
        }
    }
}

fn pick_builders(
    world: &World,
    player: PlayerId,
    claimed: &mut Vec<EntityId>,
    tile: Tile,
    max: usize,
) -> Vec<EntityId> {
    let target = Pos::tile_center(tile);
    let mut candidates: Vec<(u8, i64, EntityId)> = Vec::new();
    for id in state::own_settlers(world, player) {
        if claimed.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        let priority = if state::is_idle(world, id) {
            0
        } else {
            match state::is_gathering(world, id) {
                Some((_, Resource::Timber)) => 1,
                Some(_) => 2,
                None => continue,
            }
        };
        candidates.push((priority, entity.pos.dist_sq(target), id));
    }
    candidates.sort();
    candidates.truncate(max);
    let ids: Vec<EntityId> = candidates.into_iter().map(|c| c.2).collect();
    for &id in &ids {
        claimed.push(id);
    }
    ids
}

fn try_cottage(
    world: &World,
    state: &AiState,
    cmds: &mut Vec<Command>,
    claimed: &mut Vec<EntityId>,
) {
    let player = state.player;
    let Some(cottage) = world.data.building_key("cottage") else {
        return;
    };
    let Some(p) = world.player(player) else {
        return;
    };
    let cap = world.pop_cap(player);
    let used = world
        .pop_used(player)
        .saturating_add(state::queued_all(world, player));
    if cap.saturating_sub(used) >= 3 || cap >= p.pop_limit {
        return;
    }
    if state::has_incomplete(world, player, cottage)
        || state::has_build_cmd(cmds, cottage)
        || !state::can_start_building(world, player, cottage)
    {
        return;
    }
    let Some(cdef) = world.data.building(cottage) else {
        return;
    };
    // Housing must not wait for the current plan step's reserve, otherwise the
    // population cap stalls before the plan's settler thresholds are reached.
    if !state::affordable(world, player, &world.building_cost(player, cdef)) {
        return;
    }
    let Some(center) = state::home_center(world, player) else {
        return;
    };
    let Some(tile) =
        BuildPlan::find_build_tile_for(world, player, state.difficulty.use_fog(), cottage, center)
    else {
        return;
    };
    let units = pick_builders(world, player, claimed, tile, 2);
    if units.is_empty() {
        return;
    }
    cmds.push(Command::Build {
        units,
        def: cottage,
        tile,
        queue: false,
    });
}

fn try_field(world: &World, state: &AiState, cmds: &mut Vec<Command>, claimed: &mut Vec<EntityId>) {
    let player = state.player;
    let limit = i32::from(state.difficulty.skill()) + 4;
    let (Some(field), Some(granary)) = (
        world.data.building_key("field"),
        world.data.building_key("granary"),
    ) else {
        return;
    };
    if !state
        .plan
        .steps
        .iter()
        .any(|step| step.action == StepAction::Build && step.key == "field")
    {
        return;
    }
    if limit <= 0 || !state::has_building(world, player, granary, true) {
        return;
    }
    let mut fields = cmds
        .iter()
        .filter(|cmd| matches!(cmd, Command::Build { def, .. } if *def == field))
        .count() as i32;
    fields += world
        .entities
        .iter()
        .filter(|e| {
            if e.owner != player || e.def != field || e.building.is_none() {
                return false;
            }
            let incomplete = e.building.as_ref().is_some_and(|b| !b.is_complete());
            let has_food = e.resource.as_ref().is_some_and(|r| r.remaining > 2_000);
            incomplete || has_food
        })
        .count() as i32;
    if fields >= limit || !state::can_start_building(world, player, field) {
        return;
    }
    let Some(fdef) = world.data.building(field) else {
        return;
    };
    if !can_spend(world, state, &world.building_cost(player, fdef)) {
        return;
    }
    let Some(center) = state::home_center(world, player) else {
        return;
    };
    let Some(tile) =
        BuildPlan::find_build_tile_for(world, player, state.difficulty.use_fog(), field, center)
    else {
        return;
    };
    let units = pick_builders(world, player, claimed, tile, 2);
    if units.is_empty() {
        return;
    }
    cmds.push(Command::Build {
        units,
        def: field,
        tile,
        queue: false,
    });
}

fn try_market(world: &World, state: &AiState, cmds: &mut Vec<Command>) {
    let player = state.player;
    let Some(p) = world.player(player) else {
        return;
    };
    let Some(step) = state.plan.current() else {
        return;
    };
    let Some(cost) = state::step_cost(world, player, step) else {
        return;
    };
    let need = cost.get(Resource::Food);
    if need <= 0 || p.resources[Resource::Food.index()] >= need {
        return;
    }
    let Some(market) = world.data.building_key("market") else {
        return;
    };
    if !state::has_building(world, player, market, true) {
        return;
    }
    let food = Resource::Food;
    let mut gold = p.resources[Resource::Gold.index()];
    let mut have = p.resources[food.index()];
    let mut price = i64::from(world.market.price[food.index()]);
    for _ in 0..20 {
        let buy_cost = price * 13 / 10;
        if have >= need || gold < buy_cost {
            break;
        }
        cmds.push(Command::MarketBuy { res: food });
        gold -= buy_cost;
        have += 100_000;
        price = (price + 3_000).min(9_999_000);
    }
}

fn try_dropoffs(
    world: &World,
    state: &AiState,
    cmds: &mut Vec<Command>,
    claimed: &mut Vec<EntityId>,
) {
    let player = state.player;
    let counts = state::gather_counts(world, player, claimed);
    let need = [
        ("granary", counts[Resource::Food.index()]),
        ("sawpit", counts[Resource::Timber.index()]),
        (
            "quarry_post",
            counts[Resource::Gold.index()] + counts[Resource::Stone.index()],
        ),
    ];
    for (key, gatherers) in need {
        if gatherers < 2 {
            continue;
        }
        let Some(def) = world.data.building_key(key) else {
            continue;
        };
        if state::has_building(world, player, def, false)
            || state::has_build_cmd(cmds, def)
            || !state::can_start_building(world, player, def)
        {
            continue;
        }
        let Some(bdef) = world.data.building(def) else {
            continue;
        };
        if !can_spend(world, state, &world.building_cost(player, bdef)) {
            continue;
        }
        let center = state::home_center(world, player).or_else(|| {
            world
                .entities
                .iter()
                .find(|e| e.owner == player && e.building.is_some())
                .and_then(|e| {
                    let bdef = world.data.building(e.def)?;
                    Some(state::building_origin(bdef, e.pos))
                })
                .or_else(|| {
                    world
                        .entities
                        .iter()
                        .find(|e| e.owner == player && e.unit.is_some())
                        .map(|e| e.pos.tile())
                })
        });
        let Some(center) = center else {
            continue;
        };
        let Some(tile) =
            BuildPlan::find_build_tile_for(world, player, state.difficulty.use_fog(), def, center)
        else {
            continue;
        };
        let units = pick_builders(world, player, claimed, tile, 2);
        if units.is_empty() {
            continue;
        }
        cmds.push(Command::Build {
            units,
            def,
            tile,
            queue: false,
        });
    }
}
