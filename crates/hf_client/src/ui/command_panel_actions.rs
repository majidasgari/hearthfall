//! Pure command-grid helpers: action buttons and their tooltip text.

use hf_core::{PlayerId, Resource};
use hf_data::{BuildingDef, Cost, Effect, GameData, Op, Stat, TechDef, TechKind, UnitDef};
use hf_sim::{EntityId, Stance, World};

use super::command_panel::{BUTTON_COUNT, PanelAction, panel_applies};
use crate::selection::Selection;

/// One button of the command grid and the slot it occupies.
#[derive(Clone, Debug)]
pub(crate) struct PanelButton {
    pub slot: usize,
    pub action: PanelAction,
    pub label: String,
    pub tooltip: String,
    pub enabled: bool,
}

const BUILD_PALETTE_LIMIT: usize = 11;
const STANCE_SLOT: usize = 11;

/// Stance buttons in slot order: stance, label, tooltip.
const STANCE_BUTTONS: [(Stance, &str, &str); 4] = [
    (Stance::Aggressive, "Aggressive", "Attacks enemies on sight"),
    (
        Stance::Defensive,
        "Defensive",
        "Fights back, does not chase",
    ),
    (
        Stance::HoldGround,
        "HoldGround",
        "Holds position and fights",
    ),
    (Stance::NoAttack, "NoAttack", "Never attacks"),
];

/// Builds the buttons for the current panel mode, or nothing when the panel
/// does not apply to the selection/building.
pub(crate) fn panel_buttons(
    world: &World,
    data: &GameData,
    player: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
) -> Vec<PanelButton> {
    if !panel_applies(world, player, selection, building) {
        return Vec::new();
    }
    match (selection.is_empty(), building) {
        (false, _) => unit_buttons(world, data, player, selection),
        (true, Some(id)) => building_buttons(world, data, player, id),
        (true, None) => Vec::new(),
    }
}

/// Unit mode: builder palette (when a builder is selected), stances, Stop.
fn unit_buttons(
    world: &World,
    data: &GameData,
    player: PlayerId,
    selection: &Selection,
) -> Vec<PanelButton> {
    let mut buttons = Vec::new();
    let has_builder = selection.units.iter().any(|&id| {
        world
            .entities
            .get(id)
            .and_then(|entity| data.unit(entity.def))
            .is_some_and(|unit| unit.special.iter().any(|s| s == "build"))
    });
    if has_builder {
        for (slot, building) in data
            .buildings()
            .filter(|building| building.era == 1)
            .take(BUILD_PALETTE_LIMIT)
            .enumerate()
        {
            buttons.push(PanelButton {
                slot,
                action: PanelAction::Build(building.def_id),
                label: initial(&building.name),
                tooltip: building_tooltip(world, player, building),
                enabled: true,
            });
        }
    }
    for (offset, (stance, name, tooltip)) in STANCE_BUTTONS.into_iter().enumerate() {
        buttons.push(PanelButton {
            slot: STANCE_SLOT + offset,
            action: PanelAction::SetStance(stance),
            label: short_label(name),
            tooltip: tooltip.to_string(),
            enabled: true,
        });
    }
    buttons.push(PanelButton {
        slot: STANCE_SLOT + STANCE_BUTTONS.len(),
        action: PanelAction::Stop,
        label: "Stop".to_string(),
        tooltip: "Stop: cancel orders and hold position".to_string(),
        enabled: true,
    });
    buttons
}

/// Building mode: trains, then research, then Cancel, filling slots in order.
fn building_buttons(
    world: &World,
    data: &GameData,
    player: PlayerId,
    building: EntityId,
) -> Vec<PanelButton> {
    let Some(entity) = world.entities.get(building) else {
        return Vec::new();
    };
    let Some(state) = entity.building.as_ref() else {
        return Vec::new();
    };
    let Some(player_state) = world.player(player) else {
        return Vec::new();
    };
    let building_def = entity.def;
    let mut buttons = Vec::new();
    for unit in data.units() {
        if unit.from != Some(building_def) {
            continue;
        }
        if !world.faction_allows_def(player, unit.def_id) {
            continue;
        }
        if unit
            .requires_tech
            .is_some_and(|t| !world.has_tech(player, t))
        {
            continue;
        }
        let enabled = affordable(player_state, &world.unit_cost(player, unit))
            && unit.era <= player_state.era;
        push_button(
            &mut buttons,
            PanelAction::Train(unit.def_id),
            short_label(&unit.name),
            unit_tooltip(world, player, unit),
            enabled,
        );
    }
    for tech in data.techs() {
        if tech.building != building_def {
            continue;
        }
        if !world.faction_allows_def(player, tech.def_id) {
            continue;
        }
        let listed = match tech.kind {
            TechKind::Normal => {
                tech.era <= player_state.era && !player_state.techs.contains(&tech.def_id)
            }
            TechKind::Era => player_state.era == tech.era,
        };
        if !listed {
            continue;
        }
        let enabled = state.research.is_none()
            && state.queue.is_empty()
            && world.tech_available(player, tech.def_id);
        push_button(
            &mut buttons,
            PanelAction::Research(tech.def_id),
            tech_label(tech),
            tech_tooltip(world, player, tech),
            enabled,
        );
    }
    if !state.queue.is_empty() || state.research.is_some() {
        push_button(
            &mut buttons,
            PanelAction::CancelQueue(0),
            "X".to_string(),
            "Cancel: remove first queued item or research".to_string(),
            true,
        );
    }
    buttons
}

/// Appends one button in the next free slot, ignoring anything past slot 15.
fn push_button(
    buttons: &mut Vec<PanelButton>,
    action: PanelAction,
    label: String,
    tooltip: String,
    enabled: bool,
) {
    if buttons.len() >= BUTTON_COUNT {
        return;
    }
    buttons.push(PanelButton {
        slot: buttons.len(),
        action,
        label,
        tooltip,
        enabled,
    });
}

/// True when the player can pay the whole cost.
fn affordable(player: &hf_sim::Player, cost: &Cost) -> bool {
    [
        Resource::Food,
        Resource::Timber,
        Resource::Gold,
        Resource::Stone,
    ]
    .into_iter()
    .all(|resource| player.resources[resource.index()] >= cost.get(resource))
}

fn initial(name: &str) -> String {
    name.chars().next().map(String::from).unwrap_or_default()
}

/// First three characters of a name, used for action buttons that have no
/// established one-letter icon (units, stances and Stop).
fn short_label(name: &str) -> String {
    let label: String = name.chars().take(3).collect();
    if label.is_empty() {
        "?".to_string()
    } else {
        label
    }
}

/// Short research button label: initials of the name's words, or `E2`/`E3`/`E4`
/// for era advances.
fn tech_label(tech: &TechDef) -> String {
    if tech.kind == TechKind::Era {
        return format!("E{}", tech.era.saturating_add(1));
    }
    let mut label = String::new();
    for word in tech.name.split_whitespace() {
        if let Some(first) = word.chars().next() {
            label.push(first.to_ascii_uppercase());
            if label.chars().count() == 3 {
                break;
            }
        }
    }
    if label.is_empty() {
        "?".to_string()
    } else {
        label
    }
}

/// Formats `cost` as `"<amount> <resource>"` pairs for non-zero components.
pub(crate) fn cost_label(cost: &Cost) -> String {
    [
        (cost.food, "food"),
        (cost.timber, "timber"),
        (cost.gold, "gold"),
        (cost.stone, "stone"),
    ]
    .into_iter()
    .filter(|(amount, _)| *amount != 0)
    .map(|(amount, name)| format!("{} {}", amount / 1000, name))
    .collect::<Vec<_>>()
    .join(" ")
}

fn cost_line(cost: &Cost) -> String {
    let label = cost_label(cost);
    if label.is_empty() {
        "Cost: free".to_string()
    } else {
        format!("Cost: {label}")
    }
}

/// Tooltip for a builder-palette building: name, cost and build time.
pub(crate) fn building_tooltip(world: &World, player: PlayerId, def: &BuildingDef) -> String {
    let cost = world.building_cost(player, def);
    format!(
        "{}\n{}\nBuild: {}s",
        def.name,
        cost_line(&cost),
        def.build_ticks / 20
    )
}

/// Tooltip for a train button: name, cost, stats and train time.
pub(crate) fn unit_tooltip(world: &World, player: PlayerId, def: &UnitDef) -> String {
    let cost = world.unit_cost(player, def);
    format!(
        "{}\n{}\nHP {} Attack {}\nArmor {}/{}\nTrain: {}s",
        def.name,
        cost_line(&cost),
        def.hp,
        def.attack,
        def.armor_melee,
        def.armor_pierce,
        def.train_ticks / 20
    )
}

/// Tooltip for a research button: name, cost, research time and effects.
pub(crate) fn tech_tooltip(world: &World, player: PlayerId, tech: &TechDef) -> String {
    let cost = world.tech_cost(player, tech);
    format!(
        "{}\n{}\nResearch: {}s\n{}",
        tech.name,
        cost_line(&cost),
        tech.research_ticks / 20,
        effect_summary(tech)
    )
}

/// One-line summary of a technology's effects or its flag meaning.
pub(crate) fn effect_summary(tech: &TechDef) -> String {
    if !tech.effects.is_empty() {
        return tech
            .effects
            .iter()
            .map(effect_text)
            .collect::<Vec<_>>()
            .join(", ");
    }
    if tech.kind == TechKind::Era {
        return "Advances to the next era".to_string();
    }
    flag_text(&tech.key)
        .unwrap_or("No direct effect")
        .to_string()
}

/// Formats one effect as `"<stat> <value> (<tags>)"`.
fn effect_text(effect: &Effect) -> String {
    let amount = match effect.op {
        Op::Add if effect.value >= 0 => format!("+{}", effect.value),
        Op::Add => effect.value.to_string(),
        Op::MulPermille => format!("x{}/1000", effect.value),
    };
    let tags = if effect.tags.is_empty() {
        "all".to_string()
    } else {
        effect.tags.join(", ")
    };
    format!("{} {} ({})", stat_label(effect.stat), amount, tags)
}

fn stat_label(stat: Stat) -> &'static str {
    match stat {
        Stat::Attack => "Attack",
        Stat::ArmorMelee => "Armor Melee",
        Stat::ArmorPierce => "Armor Pierce",
        Stat::RangeTiles => "Range",
        Stat::ReloadPermille => "Reload",
        Stat::SpeedPermille => "Speed",
        Stat::Hp => "HP",
        Stat::Carry => "Carry",
        Stat::GatherPermille => "Gather Speed",
        Stat::BuildPermille => "Build Speed",
        Stat::BuildingHpPermille => "Building HP",
        Stat::SightTiles => "Sight",
        Stat::ConversionPermille => "Conversion",
        Stat::FaithRechargePermille => "Faith Recharge",
        Stat::ArrowRangeTiles => "Arrow Range",
        Stat::TrainPermille => "Train Speed",
        Stat::CostPermille => "Cost",
        Stat::RelicGoldPermille => "Relic Gold",
        Stat::HpPermille => "HP Multiplier",
        Stat::FreeFirstAbbeyTech => "Free Abbey Tech",
        Stat::TradeGoldPermille => "Trade Gold",
    }
}

/// Meaning of the flag-only technologies (empty `effects`).
fn flag_text(key: &str) -> Option<&'static str> {
    match key {
        "trajectory" => Some("Archery Yard leading shots"),
        "black_powder" => Some("Enables Gunner and Bombard"),
        "field_surgery" => Some("Faster healing"),
        "cartography" => Some("Shared ally vision"),
        "tower_bombards" => Some("Enables Bombard Tower"),
        "siege_conversion" => Some("Converts siege"),
        "building_conversion" => Some("Converts buildings"),
        "steadfast_heart" => Some("Resists conversion"),
        _ => None,
    }
}

#[cfg(test)]
#[path = "command_panel_actions_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "command_panel_actions_faction_tests.rs"]
mod faction_tests;
