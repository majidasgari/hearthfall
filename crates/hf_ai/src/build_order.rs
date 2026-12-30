//! Data-driven build orders and the core build/research/train planner.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_data::TechKind;
use hf_sim::{Command, Order, World};
use serde::{Deserialize, Serialize};

use crate::difficulty::AiDifficulty;
use crate::state::{self, AiPhase, AiState};

const EMBEDDED_PLANS: &str = include_str!("../../../assets/data/build_orders.toml");

pub type ParsedPlan = (String, String, u16, Vec<BuildStep>);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepAction {
    Build,
    Research,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildStep {
    pub action: StepAction,
    pub key: String,
    pub at: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPlan {
    pub id: String,
    pub difficulty: String,
    pub steps: Vec<BuildStep>,
    pub cursor: u32,
    pub settler_target: u16,
}

impl BuildPlan {
    /// Picks the embedded plan for `difficulty`, else `"any"`, else a fallback.
    pub fn for_difficulty(difficulty: AiDifficulty) -> Self {
        let key = difficulty.key();
        let parsed = Self::parse_toml(EMBEDDED_PLANS).unwrap_or_default();
        let pick = parsed
            .iter()
            .find(|(_, diff, _, _)| diff == key)
            .or_else(|| parsed.iter().find(|(_, diff, _, _)| diff == "any"));
        match pick {
            Some((id, diff, target, steps)) => Self {
                id: id.clone(),
                difficulty: diff.clone(),
                steps: steps.clone(),
                cursor: 0,
                settler_target: *target,
            },
            None => Self {
                id: "fallback".to_string(),
                difficulty: key.to_string(),
                steps: vec![
                    BuildStep {
                        action: StepAction::Build,
                        key: "cottage".to_string(),
                        at: 2,
                    },
                    BuildStep {
                        action: StepAction::Research,
                        key: "era_2".to_string(),
                        at: 12,
                    },
                ],
                cursor: 0,
                settler_target: 10,
            },
        }
    }

    pub fn parse_toml(text: &str) -> Result<Vec<ParsedPlan>, String> {
        crate::build_order_parse::parse_toml(text)
    }

    pub fn current(&self) -> Option<&BuildStep> {
        self.steps.get(self.cursor as usize)
    }

    pub fn advance(&mut self, world: &World, player: PlayerId) {
        let settlers = state::own_settler_count(world, player);
        while let Some(step) = self.steps.get(self.cursor as usize) {
            if settlers < effective_threshold(step, self.settler_target) {
                break;
            }
            if !step_done(world, player, step) {
                break;
            }
            self.cursor += 1;
        }
    }

    pub fn find_build_tile_for(
        world: &World,
        player: PlayerId,
        use_fog: bool,
        def: DefId,
        center: Tile,
    ) -> Option<Tile> {
        crate::build_place::find_build_tile_for(world, player, use_fog, def, center)
    }

    pub fn find_build_tile(world: &World, def: DefId, center: Tile) -> Option<Tile> {
        Self::find_build_tile_for(world, PlayerId::NATURE, false, def, center)
    }
}

/// Clamp research thresholds to `settler_target` so turtle plans progress.
fn effective_threshold(step: &BuildStep, settler_target: u16) -> u16 {
    let cap = if step.action == StepAction::Research {
        settler_target
    } else {
        u16::MAX
    };
    step.at.min(cap)
}
fn step_done(world: &World, player: PlayerId, step: &BuildStep) -> bool {
    match step.action {
        StepAction::Build => match world.data.building_key(&step.key) {
            Some(def) => state::has_building(world, player, def, true),
            None => false,
        },
        StepAction::Research => match world.data.tech_key(&step.key) {
            Some(def) => match world.data.tech(def) {
                Some(tech) if tech.kind == TechKind::Era => {
                    world.player(player).is_some_and(|p| p.era > tech.era)
                }
                Some(_) => world.has_tech(player, def),
                None => false,
            },
            None => false,
        },
    }
}
/// One AI thinking pass: advance the plan, train settlers, then work on the
/// current build or research step. Never mutates `world`.
pub fn think(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    let player = state.player;
    if state.phase == AiPhase::Resigned || world.player(player).is_none() {
        return;
    }
    state.plan.advance(world, player);
    let settlers = state::own_settler_count(world, player);
    let current = state.plan.current().cloned();
    let met = current
        .as_ref()
        .is_some_and(|step| settlers >= effective_threshold(step, state.plan.settler_target));
    if let Some(step) = current.as_ref()
        && step.action == StepAction::Research
        && met
    {
        let started = try_research(world, player, step, cmds);
        let active = started || research_active(world, player);
        let should_train =
            active || (settlers < state.plan.settler_target && hall_queue_empty(world, player));
        if should_train {
            try_train_settler(world, player, state.plan.settler_target, cmds);
        }
        return;
    }
    try_train_settler(world, player, state.plan.settler_target, cmds);
    if let Some(step) = current.as_ref()
        && step.action == StepAction::Build
        && met
    {
        try_build(world, player, state.difficulty.use_fog(), step, cmds);
    }
}

fn try_train_settler(world: &World, player: PlayerId, target: u16, cmds: &mut Vec<Command>) {
    let Some(settler) = world.data.unit_key("settler") else {
        return;
    };
    let Some(settler_def) = world.data.unit(settler) else {
        return;
    };
    let mut queued_settlers = 0u16;
    for entity in world.entities.iter() {
        if entity.owner == player
            && let Some(building) = entity.building.as_ref()
        {
            queued_settlers = queued_settlers
                .saturating_add(building.queue.iter().filter(|q| q.def == settler).count() as u16);
        }
    }
    if state::own_settler_count(world, player).saturating_add(queued_settlers) >= target {
        return;
    }
    if world
        .pop_used(player)
        .saturating_add(state::queued_all(world, player))
        >= world.pop_cap(player)
    {
        return;
    }
    if !state::affordable(world, player, &world.unit_cost(player, settler_def)) {
        return;
    }
    let mut hall: Option<(EntityId, usize)> = None;
    for entity in world.entities.iter() {
        if entity.owner != player {
            continue;
        }
        let Some(b) = entity.building.as_ref() else {
            continue;
        };
        let Some(def) = world.data.building(entity.def) else {
            continue;
        };
        if b.is_complete()
            && def.trains.contains(&settler)
            && hall.is_none_or(|(id, _)| entity.id < id)
        {
            hall = Some((entity.id, b.queue.len()));
        }
    }
    let Some((hall_id, queue_len)) = hall else {
        return;
    };
    if queue_len >= 2
        || cmds
            .iter()
            .any(|cmd| matches!(cmd, Command::Train { building, .. } if *building == hall_id))
    {
        return;
    }
    cmds.push(Command::Train {
        building: hall_id,
        def: settler,
        count: 1,
    });
}
fn try_build(
    world: &World,
    player: PlayerId,
    use_fog: bool,
    step: &BuildStep,
    cmds: &mut Vec<Command>,
) {
    let Some(def) = world.data.building_key(&step.key) else {
        return;
    };
    if !state::can_start_building(world, player, def)
        || state::has_build_cmd(cmds, def)
        || state::has_building(world, player, def, false)
    {
        return;
    }
    let Some(center) = state::home_center(world, player) else {
        return;
    };
    let Some(tile) = BuildPlan::find_build_tile_for(world, player, use_fog, def, center) else {
        return;
    };
    let claimed = state::claimed_units(cmds);
    let mut candidates: Vec<(bool, i64, EntityId)> = Vec::new();
    for id in state::own_settlers(world, player) {
        if claimed.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        let idle = entity
            .unit
            .as_ref()
            .is_some_and(|unit| matches!(unit.order, Order::Idle));
        let dist = entity.pos.dist_sq(Pos::tile_center(tile));
        candidates.push((!idle, dist, id));
    }
    candidates.sort();
    let units: Vec<_> = candidates.into_iter().take(2).map(|c| c.2).collect();
    if units.is_empty() {
        return;
    }
    cmds.push(Command::Build {
        units,
        def,
        tile,
        queue: false,
    });
}
fn hall_queue_empty(world: &World, player: PlayerId) -> bool {
    let Some(hall) = world.data.building_key("hall") else {
        return false;
    };
    world.entities.iter().all(|entity| {
        !(entity.owner == player
            && entity.def == hall
            && entity
                .building
                .as_ref()
                .is_some_and(|state| !state.queue.is_empty()))
    })
}
fn research_active(world: &World, player: PlayerId) -> bool {
    world.entities.iter().any(|entity| {
        entity.owner == player
            && entity
                .building
                .as_ref()
                .is_some_and(|state| state.research.is_some())
    })
}
fn try_research(
    world: &World,
    player: PlayerId,
    step: &BuildStep,
    cmds: &mut Vec<Command>,
) -> bool {
    let Some(def) = world.data.tech_key(&step.key) else {
        return false;
    };
    if step_done(world, player, step) || !world.tech_available(player, def) {
        return false;
    }
    let Some(tech) = world.data.tech(def) else {
        return false;
    };
    let any_research = research_active(world, player);
    if any_research
        || cmds
            .iter()
            .any(|cmd| matches!(cmd, Command::Research { .. }))
    {
        return false;
    }
    let building = world.entities.iter().find_map(|entity| {
        let state = entity.building.as_ref()?;
        (entity.owner == player
            && entity.def == tech.building
            && state.is_complete()
            && state.queue.is_empty()
            && state.research.is_none())
        .then_some(entity.id)
    });
    if let Some(building) = building {
        cmds.push(Command::Research { building, def });
        return true;
    }
    false
}
