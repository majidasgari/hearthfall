//! Attack waves, defensive structures and tusker clearing for the military AI.

use hf_core::{EntityId, Pos, Tile};
use hf_sim::path::MoveLayer;
use hf_sim::{Command, Order, World, building_footprint};

use crate::scout_queries::{
    army_centre, building_key, is_known, map_centre, own_building_near, own_hall, own_hall_pos,
    own_has_building, own_military,
};
use crate::state::{AiPhase, AiState, claimed_units, own_settlers};

pub(crate) const DEFENSE_RESERVE: i64 = 250_000;

/// Clears dangerous tuskers near the home hall with available military.
pub(crate) fn hunt_tuskers(world: &World, state: &AiState, cmds: &mut Vec<Command>) {
    if state.difficulty.skill() < 1 || state.phase == AiPhase::Defending {
        return;
    }
    let Some(hall) = own_hall_pos(world, state.player) else {
        return;
    };
    let Some(tusker) = world.data.node_key("tusker") else {
        return;
    };
    let mut target: Option<(i32, EntityId)> = None;
    for e in world.entities.iter() {
        let Some(resource) = e.resource.as_ref() else {
            continue;
        };
        if resource.node != tusker || !resource.animal || resource.remaining <= 0 {
            continue;
        }
        if !is_known(world, state, e) {
            continue;
        }
        let dist = e.pos.chebyshev_tiles(hall);
        let radius = if state.difficulty.skill() <= 2 {
            40
        } else {
            14
        };
        if dist <= radius && target.is_none_or(|(best, _)| (dist, e.id) < (best, e.id)) {
            target = Some((dist, e.id));
        }
    }
    let Some((_, target)) = target else {
        return;
    };
    let claimed = claimed_units(cmds);
    let army: Vec<EntityId> = own_military(world, state.player)
        .into_iter()
        .filter(|id| !claimed.contains(id))
        .collect();
    if army.is_empty() {
        return;
    }
    let busy = army.iter().all(|id| {
        world
            .entities
            .get(*id)
            .and_then(|e| e.unit.as_ref())
            .is_some_and(|u| u.order == Order::Attack { target })
    });
    if !busy {
        cmds.push(Command::Attack {
            units: army,
            target,
            queue: false,
        });
    }
}

pub(crate) fn handle_attack(
    world: &World,
    state: &mut AiState,
    cmds: &mut Vec<Command>,
    army: &[EntityId],
) {
    if state.phase == AiPhase::Defending {
        return;
    }
    let claimed = claimed_units(cmds);
    let available: Vec<EntityId> = army
        .iter()
        .copied()
        .filter(|id| !claimed.contains(id))
        .collect();
    if available.is_empty() {
        return;
    }
    let army = available.as_slice();
    let threshold = [16usize, 12, 8, 10, 12][usize::from(state.difficulty.skill())];
    let count = army.len();
    if state.phase == AiPhase::Attacking && count.saturating_mul(2) < threshold {
        let fallback = own_hall_pos(world, state.player).unwrap_or_else(|| map_centre(world));
        cmds.push(Command::Move {
            units: army.to_vec(),
            to: fallback,
            queue: false,
        });
        state.phase = AiPhase::Growing;
        return;
    }
    if count < threshold {
        state.phase = AiPhase::Growing;
        return;
    }
    let reference = own_hall_pos(world, state.player).unwrap_or_else(|| army_centre(world, army));
    let (dest, target_id) = attack_destination(world, state, reference);
    let mut to_order = Vec::new();
    for &id in army {
        let Some(e) = world.entities.get(id) else {
            continue;
        };
        let Some(unit) = e.unit.as_ref() else {
            continue;
        };
        let productive = match unit.order {
            Order::AttackMove { to } => to.chebyshev_tiles(dest) <= 2,
            Order::Attack { target } => attack_in_reach(world, e.pos, target),
            _ => false,
        };
        if !productive {
            to_order.push(id);
        }
    }
    if !to_order.is_empty() {
        let _ = target_id;
        cmds.push(Command::AttackMove {
            units: to_order,
            to: dest,
            queue: false,
        });
        state.phase = AiPhase::Attacking;
    } else if state.phase != AiPhase::Attacking {
        state.phase = AiPhase::Growing;
    }
}

fn attack_in_reach(world: &World, pos: Pos, target: EntityId) -> bool {
    let Some(entity) = world.entities.get(target) else {
        return false;
    };
    if entity.building.is_none() {
        return true;
    }
    let Some(def) = world.data.building(entity.def) else {
        return false;
    };
    let reach = i64::from(def.w.max(def.h)) * 500 + 800;
    pos.dist(entity.pos) <= reach + 150
}

fn attack_destination(world: &World, state: &AiState, reference: Pos) -> (Pos, Option<EntityId>) {
    let mut candidates: Vec<((u8, i64, EntityId), EntityId)> = Vec::new();
    for e in world.entities.iter() {
        if e.building.is_none() || !is_known(world, state, e) {
            continue;
        }
        if !world.hostile(state.player, e.owner) {
            continue;
        }
        let hall = building_key(world, e) == Some("hall");
        let key = (u8::from(!hall), e.pos.dist_sq(reference), e.id);
        candidates.push((key, e.id));
    }
    candidates.sort_by_key(|(key, _)| *key);
    let land = crate::fog_view::pass_grid(
        world,
        state.player,
        state.difficulty.use_fog(),
        MoveLayer::Land,
    );
    for (_, id) in &candidates {
        let Some(entity) = world.entities.get(*id) else {
            continue;
        };
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        let origin = crate::state::building_origin(def, entity.pos);
        let (top_left, bottom_right) = building_footprint(def, origin);
        let mut pick: Option<(i64, Tile)> = None;
        for y in i32::from(top_left.y) - 1..=i32::from(bottom_right.y) + 1 {
            for x in i32::from(top_left.x) - 1..=i32::from(bottom_right.x) + 1 {
                let inside = x >= i32::from(top_left.x)
                    && x <= i32::from(bottom_right.x)
                    && y >= i32::from(top_left.y)
                    && y <= i32::from(bottom_right.y);
                if inside {
                    continue;
                }
                let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                    continue;
                };
                let tile = Tile { x, y };
                if !land.get(tile)
                    || crate::fog_view::building_at_known(
                        world,
                        state.player,
                        state.difficulty.use_fog(),
                        tile,
                    )
                    .is_some()
                {
                    continue;
                }
                let dist = Pos::tile_center(tile).dist_sq(reference);
                if pick.is_none_or(|(d, t)| (dist, tile) < (d, t)) {
                    pick = Some((dist, tile));
                }
            }
        }
        if let Some((_, tile)) = pick {
            return (Pos::tile_center(tile), Some(*id));
        }
    }
    let fallback = state.enemy_base.unwrap_or_else(|| map_centre(world));
    (fallback, None)
}

pub(crate) fn try_builds(world: &World, state: &AiState, cmds: &mut Vec<Command>) {
    let Some(player) = world.player(state.player) else {
        return;
    };
    if player.era >= 4 && !own_has_building(world, state.player, "great_monument") {
        let own = own_military(world, state.player).len()
            + world
                .entities
                .iter()
                .filter(|e| e.owner == state.player && e.building.is_some())
                .count();
        let enemy: usize = state.enemy_seen.iter().map(|(_, n)| usize::from(*n)).sum();
        if (enemy == 0 || own > enemy) && issue_build(world, state, "great_monument", 0, cmds) {
            return;
        }
    }
    if state.difficulty.skill() < 2 {
        return;
    }
    let Some(hall) = own_hall(world, state.player) else {
        return;
    };
    let hall_pos = hall.pos;
    let tower = player.era >= 2
        && !own_building_near(world, state.player, &["watchtower", "keep"], hall_pos, 10);
    let keep = player.era >= 3 && !own_has_building(world, state.player, "keep");
    let _ = (tower && issue_build(world, state, "watchtower", 0, cmds))
        || (keep && issue_build(world, state, "keep", DEFENSE_RESERVE, cmds));
}

fn issue_build(
    world: &World,
    state: &AiState,
    key: &str,
    reserve: i64,
    cmds: &mut Vec<Command>,
) -> bool {
    let player = world.player(state.player);
    let def = world.data.building_key(key);
    let bdef = def.and_then(|d| world.data.building(d));
    let hall = own_hall(world, state.player);
    let (Some(player), Some(def), Some(bdef), Some(hall)) = (player, def, bdef, hall) else {
        return false;
    };
    if crate::state::has_build_cmd(cmds, def) {
        return false;
    }
    let claimed = claimed_units(cmds);
    let hall_pos = hall.pos;
    let mut candidates: Vec<(u8, i64, EntityId)> = Vec::new();
    for id in own_settlers(world, state.player) {
        if claimed.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        if matches!(unit.order, Order::Build { .. } | Order::Repair { .. }) {
            continue;
        }
        let priority = if crate::state::is_idle(world, id) {
            0
        } else if crate::state::is_gathering(world, id).is_some()
            || matches!(unit.order, Order::Gather { .. })
        {
            1
        } else {
            2
        };
        candidates.push((priority, entity.pos.dist_sq(hall_pos), id));
    }
    candidates.sort();
    let Some((_, _, settler)) = candidates.first().copied() else {
        return false;
    };
    let res = player.resources;
    let res = [
        res[0] - reserve,
        res[1] - reserve,
        res[2] - reserve,
        res[3] - reserve,
    ];
    if bdef.era > player.era || !can_pay(res, &world.building_cost(state.player, bdef)) {
        return false;
    }
    let Some(tile) = crate::build_order::BuildPlan::find_build_tile_for(
        world,
        state.player,
        state.difficulty.use_fog(),
        def,
        hall.pos.tile(),
    ) else {
        return false;
    };
    cmds.push(Command::Build {
        units: vec![settler],
        def,
        tile,
        queue: false,
    });
    true
}

fn can_pay(resources: [i64; 4], cost: &hf_data::Cost) -> bool {
    resources[0] >= cost.food
        && resources[1] >= cost.timber
        && resources[2] >= cost.gold
        && resources[3] >= cost.stone
}
