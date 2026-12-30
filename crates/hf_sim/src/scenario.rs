//! Building a simulation world from scenario data (phase 22, M21).

use hf_core::{DefId, PlayerId, Pos, RES_SCALE, Resource, TICKS_PER_SECOND, Tile};
use hf_data::GameData;
use hf_data::scenario::{Scenario, ScenarioCondition, ScenarioEffect};

use crate::command::Relation;
use crate::map::{Map, Terrain};
use crate::match_state::{GameState, VictoryCondition};
use crate::systems::trigger::{Condition, Effect, Trigger};
use crate::world::World;

/// Parses a scenario terrain name, case-insensitively.
fn parse_terrain(name: &str) -> Option<Terrain> {
    match name.to_ascii_lowercase().as_str() {
        "grass" => Some(Terrain::Grass),
        "dirt" => Some(Terrain::Dirt),
        "sand" => Some(Terrain::Sand),
        "snow" => Some(Terrain::Snow),
        "shallows" => Some(Terrain::Shallows),
        "deep_water" | "deepwater" => Some(Terrain::DeepWater),
        "road" => Some(Terrain::Road),
        "cliff" => Some(Terrain::Cliff),
        _ => None,
    }
}

/// Parses a resource key, case-insensitively.
fn parse_resource(name: &str) -> Option<Resource> {
    match name.to_ascii_lowercase().as_str() {
        "food" => Some(Resource::Food),
        "timber" => Some(Resource::Timber),
        "gold" => Some(Resource::Gold),
        "stone" => Some(Resource::Stone),
        _ => None,
    }
}

/// Parses a diplomacy relation; unknown names default to neutral.
fn parse_relation(name: &str) -> Relation {
    match name.to_ascii_lowercase().as_str() {
        "ally" => Relation::Ally,
        "hostile" | "enemy" => Relation::Enemy,
        _ => Relation::Neutral,
    }
}

fn tile_of(tile: [u16; 2]) -> Tile {
    Tile {
        x: tile[0],
        y: tile[1],
    }
}

/// Resolves a def key that may name a unit, building or node.
fn resolve_any_def(data: &GameData, key: &str) -> Option<DefId> {
    data.unit_ids
        .get(key)
        .or_else(|| data.building_ids.get(key))
        .or_else(|| data.node_ids.get(key))
        .copied()
}

fn convert_condition(data: &GameData, condition: &ScenarioCondition) -> Option<Condition> {
    match condition {
        ScenarioCondition::Timer { seconds } => Some(Condition::Timer {
            ticks: seconds.saturating_mul(TICKS_PER_SECOND),
        }),
        ScenarioCondition::ObjectDestroyed { def, player } => Some(Condition::ObjectDestroyed {
            def: resolve_any_def(data, def)?,
            player: *player,
        }),
        ScenarioCondition::UnitsInArea {
            player,
            tile,
            radius,
            count,
        } => Some(Condition::UnitsInArea {
            player: *player,
            tile: tile_of(*tile),
            radius: *radius,
            count: *count,
        }),
        ScenarioCondition::Resources {
            player,
            res,
            amount,
        } => Some(Condition::Resources {
            player: *player,
            res: parse_resource(res)?,
            amount: amount.saturating_mul(RES_SCALE),
        }),
        ScenarioCondition::Research { player, tech } => Some(Condition::Research {
            player: *player,
            tech: *data.tech_ids.get(tech)?,
        }),
        ScenarioCondition::Flag { id } => Some(Condition::Flag { id: *id }),
        ScenarioCondition::BuildingComplete { def, player } => Some(Condition::BuildingComplete {
            def: *data.building_ids.get(def)?,
            player: *player,
        }),
        ScenarioCondition::Relics { player, count } => Some(Condition::Relics {
            player: *player,
            count: *count,
        }),
    }
}

fn convert_effect(data: &GameData, effect: &ScenarioEffect) -> Option<Effect> {
    match effect {
        ScenarioEffect::Message { text } => Some(Effect::Message { text: text.clone() }),
        ScenarioEffect::Spawn {
            def,
            player,
            tile,
            count,
        } => Some(Effect::Spawn {
            def: *data.unit_ids.get(def)?,
            player: *player,
            tile: tile_of(*tile),
            count: *count,
        }),
        ScenarioEffect::GiveResources {
            player,
            res,
            amount,
        } => Some(Effect::GiveResources {
            player: *player,
            res: parse_resource(res)?,
            amount: amount.saturating_mul(RES_SCALE),
        }),
        ScenarioEffect::ChangeDiplomacy { a, b, relation } => Some(Effect::ChangeDiplomacy {
            a: *a,
            b: *b,
            relation: parse_relation(relation),
        }),
        ScenarioEffect::MoveCamera { tile } => Some(Effect::MoveCamera {
            tile: tile_of(*tile),
        }),
        ScenarioEffect::Win { player } => Some(Effect::Win { player: *player }),
        ScenarioEffect::Lose { player } => Some(Effect::Lose { player: *player }),
        ScenarioEffect::SetFlag { id } => Some(Effect::SetFlag { id: *id }),
    }
}

fn convert_triggers(data: &GameData, scen: &Scenario) -> Vec<Trigger> {
    let mut triggers = Vec::new();
    for row in &scen.trigger {
        let Some(conditions) = row
            .condition
            .iter()
            .map(|condition| convert_condition(data, condition))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let Some(effects) = row
            .effect
            .iter()
            .map(|effect| convert_effect(data, effect))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        triggers.push(Trigger {
            conditions,
            effects,
            once: row.once,
            fired: false,
        });
    }
    triggers
}

/// Builds a running world from `scen` using `data`.
pub fn build_world(data: &GameData, scen: &Scenario) -> World {
    let mut world = World::new_with(scen.seed, data.clone());

    world.map = Map::new(scen.size, scen.size, Terrain::Grass);
    world.path_queue = Default::default();
    world.flows.clear();
    for row in &scen.paint {
        let tile = tile_of(row.tile);
        if let Some(terrain) = parse_terrain(&row.terrain) {
            world.map.set_terrain(tile, terrain);
        }
        if let Some(elevation) = row.elevation {
            world.map.set_elevation(tile, elevation);
        }
    }

    world.settings.map = scen.id.clone();
    world.settings.map_size = scen.size;
    world.settings.teams = scen.player.iter().map(|row| row.team).collect();
    world.state = GameState::Running;
    world.victory.condition = VictoryCondition::Conquest;
    world.victory.hill_center = Tile {
        x: scen.size / 2,
        y: scen.size / 2,
    };

    for player in &mut world.players {
        player.active = false;
        player.faction = None;
    }
    for row in &scen.player {
        let Some(player) = world.players.get_mut(usize::from(row.slot)) else {
            continue;
        };
        player.active = true;
        player.team = row.team;
        player.faction = if row.faction.is_empty() {
            None
        } else {
            data.faction_ids.get(&row.faction).copied()
        };
    }

    for object in &scen.object {
        let tile = tile_of(object.tile);
        match object.kind.as_str() {
            "unit" => {
                if let Some(def) = data.unit_key(&object.def) {
                    world.spawn_unit(def, PlayerId(object.player), Pos::tile_center(tile));
                }
            }
            "building" => {
                if let Some(def) = data.building_key(&object.def) {
                    world.spawn_building(def, PlayerId(object.player), tile);
                }
            }
            "node" => {
                if let Some(def) = data.node_ids.get(&object.def).copied() {
                    world.spawn_resource(def, tile);
                }
            }
            "relic" if object.def.is_empty() || object.def == "relic" => {
                world.spawn_relic(tile);
            }
            _ => {}
        }
    }

    world.triggers = convert_triggers(data, scen);
    world.flags.clear();
    world
}
