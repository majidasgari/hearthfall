//! Army training, counter choice, attack waves, defense and resign reactions.

use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_data::{BuildingDef, Cost, TechKind};
use hf_sim::{Command, Order, World};

use crate::military_ops::{handle_attack, hunt_tuskers, try_builds};
use crate::scout;
use crate::scout_queries::{
    EnemyMix, building_key, enemy_mix, is_known, nearest_hostile, own_complete_abbeys, own_hall,
    own_military, settler_near, unit_key,
};
use crate::state::{AiPhase, AiState, DEFEND_WINDOW_TICKS, claimed_units};

const RESIGN_DELAY_TICKS: u32 = 1200;
const SETTLER_RADIUS_TILES: i32 = 6;

pub fn think(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    if state.phase == AiPhase::Resigned {
        return;
    }
    scout::refresh_enemy_seen(world, state);
    if update_resign(world, state, cmds) {
        return;
    }
    handle_defense(world, state, cmds);
    hunt_tuskers(world, state, cmds);
    train_army(world, state, cmds);
    try_builds(world, state, cmds);
    try_relics(world, state, cmds);
    if state.phase != AiPhase::Defending {
        let army = own_military(world, state.player);
        handle_attack(world, state, cmds, &army);
    }
}

fn update_resign(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) -> bool {
    if !resign_condition(world, state.player) {
        state.resign_since = None;
        return false;
    }
    let since = *state.resign_since.get_or_insert(world.tick);
    if world.tick.saturating_sub(since) < RESIGN_DELAY_TICKS {
        return false;
    }
    state.phase = AiPhase::Resigned;
    cmds.push(Command::Resign);
    true
}

fn resign_condition(world: &World, player: PlayerId) -> bool {
    let (mut hall, mut settler, mut units, mut production) = (false, false, 0u32, false);
    for e in world.entities.iter().filter(|e| e.owner == player) {
        if e.building.is_some() {
            let key = building_key(world, e);
            hall |= key == Some("hall");
            let trains = world
                .data
                .building(e.def)
                .is_some_and(|d| !d.trains.is_empty());
            production |= trains;
        } else if e.unit.is_some() && e.resource.is_none() {
            units = units.saturating_add(1);
            settler |= unit_key(world, e) == Some("settler");
        }
    }
    (!hall && !settler) || (units < 2 && !production)
}

fn handle_defense(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    let Some(t) = state.attacked_at else {
        if state.phase == AiPhase::Defending {
            if let Some(hall) = own_hall(world, state.player)
                && hall
                    .building
                    .as_ref()
                    .is_some_and(|b| !b.garrison.is_empty())
            {
                cmds.push(Command::TownBell {
                    hall: hall.id,
                    ring: false,
                });
            }
            state.phase = AiPhase::Growing;
        }
        return;
    };
    let since = world.tick.saturating_sub(t);
    let reaction = state.difficulty.reaction_ticks();
    let window = reaction.saturating_add(DEFEND_WINDOW_TICKS);
    if since > window {
        state.attacked_at = None;
        if state.phase == AiPhase::Defending {
            if let Some(hall) = own_hall(world, state.player)
                && hall
                    .building
                    .as_ref()
                    .is_some_and(|b| !b.garrison.is_empty())
            {
                cmds.push(Command::TownBell {
                    hall: hall.id,
                    ring: false,
                });
            }
            state.phase = AiPhase::Growing;
        }
        return;
    }
    if since < reaction {
        return;
    }
    let Some(hall) = own_hall(world, state.player) else {
        return;
    };
    let (hall_pos, hall_id) = (hall.pos, hall.id);
    let claimed = claimed_units(cmds);
    let group: Vec<EntityId> = own_military(world, state.player)
        .into_iter()
        .filter(|id| !claimed.contains(id))
        .collect();
    let recorded = state.attacked_by.is_some() || state.attacked_target.is_some();
    let target = match state.attacked_by {
        Some(id) => world
            .entities
            .get(id)
            .filter(|e| {
                e.hp > 0 && world.hostile(state.player, e.owner) && is_known(world, state, e)
            })
            .map(|e| e.id)
            .or_else(|| nearest_hostile(world, state, hall_pos, false)),
        None => nearest_hostile(world, state, hall_pos, false),
    };
    let threat_near_hall = if recorded {
        target.is_some()
    } else {
        target
            .and_then(|id| world.entities.get(id))
            .is_some_and(|e| e.pos.chebyshev_tiles(hall_pos) <= 12)
    };
    if !threat_near_hall {
        state.attacked_at = None;
        if state.phase == AiPhase::Defending {
            if hall
                .building
                .as_ref()
                .is_some_and(|b| !b.garrison.is_empty())
            {
                cmds.push(Command::TownBell {
                    hall: hall_id,
                    ring: false,
                });
            }
            state.phase = AiPhase::Growing;
        }
        return;
    }
    if let Some(target) = target {
        let ordered = group.iter().any(|id| {
            world
                .entities
                .get(*id)
                .and_then(|e| e.unit.as_ref())
                .is_some_and(|u| u.order == Order::Attack { target })
        });
        if !ordered && !group.is_empty() {
            cmds.push(Command::Attack {
                units: group,
                target,
                queue: false,
            });
        }
    }
    state.phase = AiPhase::Defending;
    let bell_end = reaction.saturating_add(reaction.div_ceil(2).max(1));
    let ring = if recorded {
        let attacked_settler = state.attacked_settler_near_hall
            || state.attacked_target.is_some_and(|target| {
                world.entities.get(target).is_some_and(|e| {
                    e.owner == state.player
                        && unit_key(world, e) == Some("settler")
                        && e.pos.chebyshev_tiles(hall_pos) <= SETTLER_RADIUS_TILES
                })
            });
        state.difficulty.skill() >= 1 && since < bell_end && attacked_settler
    } else {
        let near = settler_near(world, state.player, hall_pos, SETTLER_RADIUS_TILES);
        let threat_near = target
            .and_then(|id| world.entities.get(id))
            .is_some_and(|e| e.pos.chebyshev_tiles(hall_pos) <= SETTLER_RADIUS_TILES + 2);
        state.difficulty.skill() >= 1 && since < bell_end && near && threat_near
    };
    if ring {
        cmds.push(Command::TownBell {
            hall: hall_id,
            ring: true,
        });
    } else if since >= bell_end
        && hall
            .building
            .as_ref()
            .is_some_and(|b| !b.garrison.is_empty())
    {
        cmds.push(Command::TownBell {
            hall: hall_id,
            ring: false,
        });
    }
}

fn train_army(world: &World, state: &AiState, cmds: &mut Vec<Command>) {
    let difficulty = state.difficulty;
    let interval = [80u32, 50, 0, 0, 0][usize::from(difficulty.skill())];
    if difficulty.skill() <= 1 && !(world.tick / interval).is_multiple_of(2) {
        return;
    }
    let Some(player) = world.player(state.player) else {
        return;
    };
    let skill = difficulty.skill();
    if skill <= 1 && player.era < 2 {
        return;
    }
    if skill == 2 && player.era < 3 && !era_research_active(world, state.player) {
        return;
    }
    let army_cap = [6usize, 8, 9, 16, 18][usize::from(skill)];
    if own_military(world, state.player).len() >= army_cap {
        return;
    }
    let cap = world.pop_cap(state.player);
    let queued = world
        .entities
        .iter()
        .filter(|e| e.owner == state.player)
        .filter_map(|e| e.building.as_ref())
        .fold(0u16, |sum, b| sum.saturating_add(b.queue.len() as u16));
    let used = world.pop_used(state.player).saturating_add(queued);
    if used >= cap {
        return;
    }
    let mix = if difficulty.skill() >= 2 {
        enemy_mix(world, state)
    } else {
        EnemyMix::Balanced
    };
    let (mut budget, mut reserved) = (player.resources, 0u16);
    for e in world.entities.iter() {
        if e.owner != state.player {
            continue;
        }
        let (Some(bstate), Some(bdef)) = (e.building.as_ref(), world.data.building(e.def)) else {
            continue;
        };
        let production = matches!(
            bdef.key.as_str(),
            "barracks" | "archery_yard" | "stables" | "engine_works"
        );
        if !production || !bstate.is_complete() || bstate.queue.len() >= 2 {
            continue;
        }
        if used.saturating_add(reserved) >= cap {
            break;
        }
        let Some(def) = choose_unit(world, state, bdef, mix, &mut budget, e.id.index) else {
            continue;
        };
        cmds.push(Command::Train {
            building: e.id,
            def,
            count: 1,
        });
        reserved = reserved.saturating_add(1);
    }
}

fn era_research_active(world: &World, player: PlayerId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity.building.as_ref().is_some_and(|state| {
                state.research.is_some_and(|(def, _)| {
                    world
                        .data
                        .tech(def)
                        .is_some_and(|tech| tech.kind == TechKind::Era)
                })
            })
    })
}

fn choose_unit(
    world: &World,
    state: &AiState,
    bdef: &BuildingDef,
    mix: EnemyMix,
    budget: &mut [i64; 4],
    slot: u32,
) -> Option<DefId> {
    let player = world.player(state.player)?;
    for &key in preferences(&bdef.key, mix, world.tick, slot) {
        let Some(def) = world.data.unit_key(key) else {
            continue;
        };
        let Some(unit) = world.data.unit(def) else {
            continue;
        };
        let allowed = bdef.trains.contains(&def)
            && unit.era <= player.era
            && unit.from == Some(bdef.def_id)
            && world.faction_allows_def(state.player, def)
            && unit
                .requires_tech
                .is_none_or(|t| world.has_tech(state.player, t));
        if !allowed {
            continue;
        }
        let cost = world.unit_cost(state.player, unit);
        if can_pay(*budget, &cost) {
            deduct(budget, &cost);
            return Some(def);
        }
    }
    None
}

fn preferences(key: &str, mix: EnemyMix, tick: u32, slot: u32) -> &'static [&'static str] {
    let bow: &[&str] = &["bowman", "javelineer", "horsebow", "gunner"];
    let jav: &[&str] = &["javelineer", "bowman", "horsebow", "gunner"];
    let even = (tick / 30 + slot).is_multiple_of(2);
    match key {
        "barracks" if mix == EnemyMix::Cavalry => &["spear_levy", "levy"],
        "barracks" => &["levy", "spear_levy"],
        "archery_yard" => match mix {
            EnemyMix::Archers => jav,
            EnemyMix::Cavalry => bow,
            EnemyMix::Balanced if even => bow,
            EnemyMix::Balanced => jav,
        },
        "stables" => &["dune_rider", "knight", "outrider", "war_beast"],
        "engine_works" => &["ram", "bolt_thrower", "boulder_engine", "bombard"],
        _ => &[],
    }
}

fn try_relics(world: &World, state: &AiState, cmds: &mut Vec<Command>) {
    let abbeys = own_complete_abbeys(world, state.player);
    let Some(relic_def) = world.data.node_key("relic") else {
        return;
    };
    if abbeys.is_empty() {
        return;
    }
    let relics: Vec<(EntityId, Pos)> = world
        .entities
        .iter()
        .filter(|e| {
            e.resource.as_ref().is_some_and(|r| r.node == relic_def)
                && e.hp > 0
                && is_known(world, state, e)
        })
        .map(|e| (e.id, e.pos))
        .collect();
    let mut claimed = claimed_units(cmds);
    for e in world.entities.iter() {
        if e.owner != state.player || e.resource.is_some() || claimed.contains(&e.id) {
            continue;
        }
        let (Some(unit), Some(def)) = (e.unit.as_ref(), world.data.unit(e.def)) else {
            continue;
        };
        let chaplain = def.special.iter().any(|s| s == "carry_relic");
        let ready = unit.garrisoned.is_none() && unit.order == Order::Idle && !unit.carrying_relic;
        if !ready || !chaplain {
            continue;
        }
        if let Some(&(rid, _)) = relics.iter().min_by_key(|(id, p)| (e.pos.dist_sq(*p), *id)) {
            cmds.push(Command::Gather {
                units: vec![e.id],
                target: rid,
                queue: false,
            });
            claimed.push(e.id);
        }
    }
}

fn can_pay(resources: [i64; 4], cost: &Cost) -> bool {
    resources[0] >= cost.food
        && resources[1] >= cost.timber
        && resources[2] >= cost.gold
        && resources[3] >= cost.stone
}

fn deduct(budget: &mut [i64; 4], cost: &Cost) {
    budget[0] -= cost.food;
    budget[1] -= cost.timber;
    budget[2] -= cost.gold;
    budget[3] -= cost.stone;
}
