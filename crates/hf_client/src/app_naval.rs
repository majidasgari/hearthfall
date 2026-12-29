//! `--demo naval` setup, scripted fishing orders and summary line (phase 14).
//!
//! A 48x48 map with a central lake: player 0 has a Harbor, two fishing skiffs,
//! a war galley and a ferry carrying four levy; player 1 has a Harbor and a war
//! galley. The skiffs are ordered to gather on turn 0 and the galleys fight.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, Map, Terrain, World, apply_command};

use crate::app::{App, Demo};
use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// Camera centre of the naval demo, over the middle of the lake.
const NAVAL_FOCUS_X: i32 = 23_500;
const NAVAL_FOCUS_Y: i32 = 22_000;
/// Camera zoom of the naval demo so both shores fit on screen.
const NAVAL_ZOOM: f32 = 0.72;

/// Left and right water columns of the lake (inclusive).
const LAKE_X0: u16 = 8;
const LAKE_X1: u16 = 39;
/// Top and bottom water rows of the lake (inclusive).
const LAKE_Y0: u16 = 14;
const LAKE_Y1: u16 = 33;

/// The 48x48 naval demo map: grass with a shallow-rimmed central lake.
pub fn naval_map() -> Map {
    let mut map = Map::new(48, 48, Terrain::Grass);
    for y in LAKE_Y0..=LAKE_Y1 {
        for x in LAKE_X0..=LAKE_X1 {
            let rim = x == LAKE_X0 || x == LAKE_X1 || y == LAKE_Y0 || y == LAKE_Y1;
            let terrain = if rim {
                Terrain::Shallows
            } else {
                Terrain::DeepWater
            };
            map.set_terrain(Tile { x, y }, terrain);
        }
    }
    map
}

/// Camera framing for the naval demo.
pub fn naval_camera() -> Camera {
    let (x, y) = pos_to_iso(NAVAL_FOCUS_X, NAVAL_FOCUS_Y);
    Camera {
        x,
        y,
        zoom: NAVAL_ZOOM,
    }
}

/// The `--demo naval` world.
pub struct NavalSetup {
    pub session: LocalSession,
}

/// Spawns the `--demo naval` scenario.
pub fn naval_setup() -> NavalSetup {
    let home = PlayerId(0);
    let enemy = PlayerId(1);
    let mut world = World::new(41);
    world.map = naval_map();
    spawn_building(&mut world, "harbor", home, Tile { x: 8, y: 22 });
    spawn_building(&mut world, "harbor", enemy, Tile { x: 24, y: 14 });

    // Deep fish and two skiffs adjacent to them on the west side of the lake.
    spawn_node(&mut world, "deep_fish", Tile { x: 11, y: 20 });
    spawn_node(&mut world, "deep_fish", Tile { x: 14, y: 27 });
    spawn_unit(&mut world, "fishing_skiff", home, Tile { x: 11, y: 21 });
    spawn_unit(&mut world, "fishing_skiff", home, Tile { x: 14, y: 28 });
    spawn_unit(&mut world, "war_galley", home, Tile { x: 21, y: 18 });
    spawn_unit(&mut world, "war_galley", enemy, Tile { x: 25, y: 18 });

    // Ferry off the west shore with four levy already aboard.
    let ferry = spawn_unit(&mut world, "ferry", home, Tile { x: 8, y: 26 });
    let levy: Vec<EntityId> = [(7, 25), (7, 26), (7, 27), (7, 26)]
        .into_iter()
        .filter_map(|(x, y)| spawn_unit(&mut world, "levy", home, Tile { x, y }))
        .collect();
    if let Some(ferry) = ferry {
        let _ = apply_command(
            &mut world,
            home,
            &Command::Garrison {
                units: levy,
                target: ferry,
            },
            &mut Vec::new(),
        );
    }
    NavalSetup {
        session: LocalSession::new(Game::from_world(world), home),
    }
}

/// Spawns a finished building at `tile`, ignoring unknown definitions.
fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> Option<EntityId> {
    let def = world.data.building_key(key)?;
    world.spawn_building(def, owner, tile)
}

/// Spawns a resource node at `tile`, ignoring unknown definitions.
fn spawn_node(world: &mut World, key: &str, tile: Tile) -> Option<EntityId> {
    let def = world.data.node_key(key)?;
    world.spawn_resource(def, tile)
}

/// Spawns a unit at `tile`, ignoring unknown definitions.
fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> Option<EntityId> {
    let def = world.data.unit_key(key)?;
    world.spawn_unit(def, owner, Pos::tile_center(tile))
}

/// The `--demo naval` summary line.
pub fn naval_summary(world: &World) -> String {
    let p0 = living_ships(world, PlayerId(0));
    let p1 = living_ships(world, PlayerId(1));
    let food = world
        .player(PlayerId(0))
        .map_or(0, |player| player.resources[0] / 1000);
    format!("demo naval: p0 ships {p0} p1 ships {p1} food {food}")
}

/// Number of living ships of `owner`.
fn living_ships(world: &World, owner: PlayerId) -> usize {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner
                && entity.hp > 0
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.tags.iter().any(|tag| tag == "ship"))
        })
        .count()
}

impl App {
    /// Scripts the naval demo: on turn 0 each fishing skiff gathers its nearest
    /// deep fish node. The galleys acquire each other automatically.
    pub(crate) fn script_naval(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != Demo::Naval || tick_in_turn != 0 || turn != 0 {
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let world = session.world();
        let mut commands = Vec::new();
        for entity in world.entities.iter() {
            let is_skiff = entity.owner == PlayerId(0)
                && world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == "fishing_skiff");
            if !is_skiff {
                continue;
            }
            let mut best: Option<(i32, EntityId)> = None;
            for node in world.entities.iter() {
                let Some(resource) = node.resource.as_ref() else {
                    continue;
                };
                let is_fish = world
                    .data
                    .node(resource.node)
                    .is_some_and(|def| def.key == "deep_fish");
                if !is_fish {
                    continue;
                }
                let dist = entity.pos.chebyshev_tiles(node.pos);
                let candidate = (dist, node.id);
                if best.is_none_or(|current| candidate < current) {
                    best = Some(candidate);
                }
            }
            if let Some((_, target)) = best {
                commands.push(Command::Gather {
                    units: vec![entity.id],
                    target,
                    queue: false,
                });
            }
        }
        if !commands.is_empty()
            && let Some(session) = self.session.as_mut()
        {
            session.submit(commands);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naval_demo_spawns_harbors_ships_and_aboard_levy() {
        let setup = naval_setup();
        let world = setup.session.world();
        assert_eq!((world.map.width(), world.map.height()), (48, 48));
        assert_eq!(living_ships(world, PlayerId(0)), 4);
        assert_eq!(living_ships(world, PlayerId(1)), 1);
        let garrisoned = world
            .entities
            .iter()
            .filter(|entity| {
                entity.owner == PlayerId(0)
                    && entity
                        .unit
                        .as_ref()
                        .is_some_and(|unit| unit.garrisoned.is_some())
            })
            .count();
        assert_eq!(garrisoned, 4);
    }

    #[test]
    fn naval_summary_reports_the_expected_format() {
        let setup = naval_setup();
        let line = naval_summary(setup.session.world());
        assert!(line.starts_with("demo naval: p0 ships "), "{line}");
        assert!(line.contains(" p1 ships 1 food "), "{line}");
    }
}
