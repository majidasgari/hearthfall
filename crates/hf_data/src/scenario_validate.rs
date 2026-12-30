//! Validation helpers for scenario TOML data.

use crate::error::LoadError;
use crate::load::GameData;

use super::{PLAYER_SLOTS, Scenario, ScenarioCondition, ScenarioEffect};

fn valid_terrain_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "grass"
            | "dirt"
            | "sand"
            | "snow"
            | "shallows"
            | "deep_water"
            | "deepwater"
            | "road"
            | "cliff"
    )
}

fn valid_ai(ai: &str) -> bool {
    matches!(ai, "" | "easy" | "standard" | "hard" | "novice" | "brutal")
}

fn valid_resource(res: &str) -> bool {
    matches!(res, "food" | "timber" | "gold" | "stone")
}

fn valid_relation(relation: &str) -> bool {
    matches!(relation, "ally" | "neutral" | "hostile")
}

fn check_slot(slot: u8, label: &str, messages: &mut Vec<String>) {
    if slot >= PLAYER_SLOTS {
        messages.push(format!("{label}: player slot {slot} out of range 0..=7"));
    }
}

fn check_tile(tile: [u16; 2], size: u16, label: &str, messages: &mut Vec<String>) {
    if tile[0] >= size || tile[1] >= size {
        messages.push(format!(
            "{label}: tile [{}, {}] outside map size {size}",
            tile[0], tile[1]
        ));
    }
}

fn validate_players(scenario: &Scenario, data: &GameData, messages: &mut Vec<String>) {
    for (index, player) in scenario.player.iter().enumerate() {
        let label = format!("player[{index}]");
        check_slot(player.slot, &label, messages);
        if !player.faction.is_empty() && !data.faction_ids.contains_key(&player.faction) {
            messages.push(format!("{label}: unknown faction '{}'", player.faction));
        }
        if !valid_ai(&player.ai) {
            messages.push(format!("{label}: unknown ai '{}'", player.ai));
        }
    }
}

fn validate_objects(scenario: &Scenario, data: &GameData, messages: &mut Vec<String>) {
    for (index, object) in scenario.object.iter().enumerate() {
        let label = format!("object[{index}]");
        match object.kind.as_str() {
            "unit" => {
                if !data.unit_ids.contains_key(&object.def) {
                    messages.push(format!("{label}: unknown unit def '{}'", object.def));
                }
            }
            "building" => {
                if !data.building_ids.contains_key(&object.def) {
                    messages.push(format!("{label}: unknown building def '{}'", object.def));
                }
            }
            "node" => {
                if !data.node_ids.contains_key(&object.def) {
                    messages.push(format!("{label}: unknown node def '{}'", object.def));
                }
            }
            "relic" => {
                if !object.def.is_empty() && object.def != "relic" {
                    messages.push(format!(
                        "{label}: relic def must be 'relic' or empty, got '{}'",
                        object.def
                    ));
                }
                if !data.node_ids.contains_key("relic") {
                    messages.push(format!(
                        "{label}: relic node def 'relic' is missing from data"
                    ));
                }
            }
            other => messages.push(format!(
                "{label}: unknown object kind '{other}' (expected unit, building, node or relic)"
            )),
        }
    }
}

fn validate_paint(scenario: &Scenario, messages: &mut Vec<String>) {
    for (index, paint) in scenario.paint.iter().enumerate() {
        let label = format!("paint[{index}]");
        if !valid_terrain_name(&paint.terrain) {
            messages.push(format!(
                "{label}: unknown terrain '{}' (expected grass, dirt, sand, snow, shallows, deep_water, road or cliff)",
                paint.terrain
            ));
        }
        check_tile(paint.tile, scenario.size, &label, messages);
    }
}

fn validate_condition(
    data: &GameData,
    size: u16,
    condition: &ScenarioCondition,
    label: &str,
    messages: &mut Vec<String>,
) {
    match condition {
        ScenarioCondition::Timer { .. } | ScenarioCondition::Flag { .. } => {}
        ScenarioCondition::ObjectDestroyed { def, player } => {
            if !data.unit_ids.contains_key(def)
                && !data.building_ids.contains_key(def)
                && !data.node_ids.contains_key(def)
            {
                messages.push(format!(
                    "{label}: object_destroyed def '{def}' is not a known unit, building or node"
                ));
            }
            if let Some(slot) = player {
                check_slot(*slot, label, messages);
            }
        }
        ScenarioCondition::UnitsInArea { player, tile, .. } => {
            check_slot(*player, label, messages);
            check_tile(*tile, size, label, messages);
        }
        ScenarioCondition::Resources { player, res, .. } => {
            check_slot(*player, label, messages);
            if !valid_resource(res) {
                messages.push(format!(
                    "{label}: unknown resource '{res}' (expected food, timber, gold or stone)"
                ));
            }
        }
        ScenarioCondition::Research { player, tech } => {
            check_slot(*player, label, messages);
            if !data.tech_ids.contains_key(tech) {
                messages.push(format!("{label}: unknown tech '{tech}'"));
            }
        }
        ScenarioCondition::BuildingComplete { def, player } => {
            if !data.building_ids.contains_key(def) {
                messages.push(format!(
                    "{label}: building_complete def '{def}' is not a known building"
                ));
            }
            check_slot(*player, label, messages);
        }
        ScenarioCondition::Relics { player, .. } => {
            check_slot(*player, label, messages);
        }
    }
}

fn validate_effect(
    data: &GameData,
    size: u16,
    effect: &ScenarioEffect,
    label: &str,
    messages: &mut Vec<String>,
) {
    match effect {
        ScenarioEffect::Message { .. } | ScenarioEffect::SetFlag { .. } => {}
        ScenarioEffect::Spawn {
            def, player, tile, ..
        } => {
            if !data.unit_ids.contains_key(def) {
                messages.push(format!("{label}: spawn def '{def}' is not a known unit"));
            }
            check_slot(*player, label, messages);
            check_tile(*tile, size, label, messages);
        }
        ScenarioEffect::GiveResources { player, res, .. } => {
            check_slot(*player, label, messages);
            if !valid_resource(res) {
                messages.push(format!(
                    "{label}: unknown resource '{res}' (expected food, timber, gold or stone)"
                ));
            }
        }
        ScenarioEffect::ChangeDiplomacy { a, b, relation } => {
            check_slot(*a, label, messages);
            check_slot(*b, label, messages);
            if !valid_relation(relation) {
                messages.push(format!(
                    "{label}: unknown relation '{relation}' (expected ally, neutral or hostile)"
                ));
            }
        }
        ScenarioEffect::MoveCamera { tile } => check_tile(*tile, size, label, messages),
        ScenarioEffect::Win { player } => {
            if let Some(slot) = player {
                check_slot(*slot, label, messages);
            }
        }
        ScenarioEffect::Lose { player } => check_slot(*player, label, messages),
    }
}

fn validate_triggers(scenario: &Scenario, data: &GameData, messages: &mut Vec<String>) {
    for (t_index, trigger) in scenario.trigger.iter().enumerate() {
        for (c_index, condition) in trigger.condition.iter().enumerate() {
            let label = format!("trigger[{t_index}].condition[{c_index}]");
            validate_condition(data, scenario.size, condition, &label, messages);
        }
        for (e_index, effect) in trigger.effect.iter().enumerate() {
            let label = format!("trigger[{t_index}].effect[{e_index}]");
            validate_effect(data, scenario.size, effect, &label, messages);
        }
    }
}

/// Validates all def ids, factions, techs, resources and terrains in `scenario`.
pub fn validate_scenario(scenario: &Scenario, data: &GameData) -> Result<(), LoadError> {
    let mut messages = Vec::new();
    validate_players(scenario, data, &mut messages);
    validate_objects(scenario, data, &mut messages);
    validate_paint(scenario, &mut messages);
    validate_triggers(scenario, data, &mut messages);
    if messages.is_empty() {
        Ok(())
    } else {
        Err(LoadError {
            file: "scenario".to_owned(),
            messages,
        })
    }
}
