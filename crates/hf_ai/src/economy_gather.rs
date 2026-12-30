//! Gatherer ratio assignment and resource-node selection.

use hf_core::{EntityId, PlayerId, Pos, Resource, Tile};
use hf_sim::{Command, Order, World};

use crate::state::{self, AiState};

const LAND_NODES: [&str; 7] = [
    "berry_bush",
    "goat",
    "field",
    "shore_fish",
    "tree",
    "gold",
    "stone",
];

fn best_node(
    world: &World,
    state: &AiState,
    pos: Pos,
    res: Resource,
    claimed_fields: &[EntityId],
) -> Option<EntityId> {
    let player = state.player;
    let fog = state.difficulty.use_fog();
    let mut best: Option<(i64, EntityId)> = None;
    for entity in world.entities.iter() {
        let Some(resource) = entity.resource.as_ref() else {
            continue;
        };
        let Some(node) = world.data.node(resource.node) else {
            continue;
        };
        if resource.remaining <= 0 || node.yields != res || !LAND_NODES.contains(&node.key.as_str())
        {
            continue;
        }
        if node.key == "field"
            && (resource.owner != Some(player)
                || claimed_fields.contains(&entity.id)
                || field_taken(world, player, entity.id))
        {
            continue;
        }
        if fog && !world.is_visible(player, entity.pos.tile()) {
            continue;
        }
        if state::near_tusker(world, player, fog, entity.pos.tile(), 6)
            || line_near_tusker(world, player, fog, pos.tile(), entity.pos.tile())
        {
            continue;
        }
        let mut score = pos.dist_sq(entity.pos);
        let mut drop_dist: Option<i64> = None;
        for building in world.entities.iter() {
            if building.owner != player {
                continue;
            }
            let Some(bstate) = building.building.as_ref() else {
                continue;
            };
            if !bstate.is_complete() {
                continue;
            }
            let Some(def) = world.data.building(building.def) else {
                continue;
            };
            if !def.dropoff.contains(&node.yields) {
                continue;
            }
            let dist = entity.pos.dist_sq(building.pos);
            if drop_dist.is_none_or(|best_dist| dist < best_dist) {
                drop_dist = Some(dist);
            }
        }
        if let Some(dist) = drop_dist {
            score = score.saturating_add(dist);
        }
        let key = (score, entity.id);
        if best.is_none_or(|b| key < b) {
            best = Some(key);
        }
    }
    best.map(|(_, id)| id)
}

/// Approximate check that a straight walk between two tiles passes near a tusker.
fn line_near_tusker(world: &World, player: PlayerId, use_fog: bool, from: Tile, to: Tile) -> bool {
    let dx = i32::from(to.x) - i32::from(from.x);
    let dy = i32::from(to.y) - i32::from(from.y);
    let steps = dx.abs().max(dy.abs()).max(1);
    let samples = steps.min(32);
    for i in 0..=samples {
        let x = i32::from(from.x) + dx * i / samples;
        let y = i32::from(from.y) + dy * i / samples;
        if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y))
            && state::near_tusker(world, player, use_fog, Tile { x, y }, 2)
        {
            return true;
        }
    }
    false
}

fn field_taken(world: &World, player: PlayerId, target: EntityId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity.unit.as_ref().is_some_and(
                |unit| matches!(unit.order, Order::Gather { target: t } if t == target),
            )
    })
}

pub(crate) fn assign_gatherers(
    world: &World,
    state: &AiState,
    cmds: &mut Vec<Command>,
    claimed: &[EntityId],
) {
    let player = state.player;
    let settlers = state::own_settlers(world, player);
    let weights = state::gather_weights(world, state);
    let desired = state::desired_counts(settlers.len() as i32, weights);
    let mut counts = state::gather_counts(world, player, claimed);
    let skill = state.difficulty.skill();
    let limit = if skill <= 1 {
        usize::from(skill) + 1
    } else {
        usize::MAX
    };
    let mut assigned = 0usize;
    let mut claimed_fields: Vec<EntityId> = Vec::new();
    for id in settlers {
        if assigned >= limit {
            break;
        }
        if claimed.contains(&id) || !state::is_idle(world, id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        let pos = entity.pos;
        let mut targets: [Option<EntityId>; 4] = [None; 4];
        for (index, res) in Resource::ALL.iter().enumerate() {
            targets[index] = best_node(world, state, pos, *res, &claimed_fields);
        }
        let mut best_res: Option<usize> = None;
        for index in 0..4 {
            if targets[index].is_none() {
                continue;
            }
            let better = match best_res {
                None => true,
                Some(cur) => {
                    (desired[index] - counts[index], weights[index])
                        > (desired[cur] - counts[cur], weights[cur])
                }
            };
            if better {
                best_res = Some(index);
            }
        }
        let Some(res_index) = best_res else {
            continue;
        };
        let Some(target) = targets[res_index] else {
            continue;
        };
        cmds.push(Command::Gather {
            units: vec![id],
            target,
            queue: false,
        });
        counts[res_index] += 1;
        assigned += 1;
        let is_field = world
            .entities
            .get(target)
            .and_then(|e| e.resource.as_ref())
            .and_then(|r| world.data.node(r.node))
            .is_some_and(|node| node.key == "field");
        if is_field {
            claimed_fields.push(target);
        }
    }
    if skill >= 2 {
        reassign_one(world, state, cmds, claimed, &desired, &mut counts);
    }
}

/// Moves one surplus gatherer to a resource below its desired count.
fn reassign_one(
    world: &World,
    state: &AiState,
    cmds: &mut Vec<Command>,
    claimed: &[EntityId],
    desired: &[i32; 4],
    counts: &mut [i32; 4],
) {
    let player = state.player;
    let mut deficit: Option<usize> = None;
    for index in 0..4 {
        if counts[index] < desired[index]
            && (deficit.is_none_or(|d| desired[index] - counts[index] > desired[d] - counts[d]))
        {
            deficit = Some(index);
        }
    }
    let Some(res_index) = deficit else {
        return;
    };
    let res = Resource::ALL[res_index];
    let mut surplus: Option<(i32, EntityId)> = None;
    for id in state::own_settlers(world, player) {
        if claimed.contains(&id) {
            continue;
        }
        let Some((_, current)) = state::is_gathering(world, id) else {
            continue;
        };
        let cidx = current.index();
        if counts[cidx] <= desired[cidx] || current == res {
            continue;
        }
        let key = (counts[cidx] - desired[cidx], id);
        if surplus.is_none_or(|best| key > best) {
            surplus = Some(key);
        }
    }
    let Some((_, id)) = surplus else {
        return;
    };
    let Some(pos) = world.entities.get(id).map(|e| e.pos) else {
        return;
    };
    let Some(target) = best_node(world, state, pos, res, &[]) else {
        return;
    };
    cmds.push(Command::Gather {
        units: vec![id],
        target,
        queue: false,
    });
    let Some((_, current)) = state::is_gathering(world, id) else {
        return;
    };
    counts[current.index()] -= 1;
    counts[res_index] += 1;
}
