//! `--demo siege` setup, scripted Deploy/AttackMove and summary line (task 12.4).
//!
//! Player 0's siege force starts west of a palisade wall that spans the map with a
//! timber gate at its middle. The great sling deploys on turn 0; on turn 1 every
//! player-0 unit AttackMoves to the far side of the wall. The gate belongs to
//! player 1, so it is closed to player 0 and the army has to break through.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, Map, Terrain, World};

use crate::app::{App, Demo};
use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// Destination of the siege demo's scripted AttackMove, beyond the wall.
pub const SIEGE_MOVE: Pos = Pos::new(36_500, 24_500);

/// Camera centre of the siege demo, over the wall and the approaching army.
const SIEGE_FOCUS_X: i32 = 28_000;
const SIEGE_FOCUS_Y: i32 = 24_000;
/// Camera zoom of the siege demo.
const SIEGE_ZOOM: f32 = 1.0;
/// Column of player 1's palisade wall.
const WALL_X: u16 = 30;
/// Top-left tile of the 1x4 gate opening in that wall.
const GATE_TILE: Tile = Tile { x: 30, y: 24 };

/// The 48x48 siege demo map: flat grass with a dirt strip along the gate row.
pub fn siege_map() -> Map {
    let mut map = Map::new(48, 48, Terrain::Grass);
    for y in 23..=25u16 {
        for x in 0..48u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    map
}

/// Camera framing for the siege demo.
pub fn siege_camera() -> Camera {
    let (x, y) = pos_to_iso(SIEGE_FOCUS_X, SIEGE_FOCUS_Y);
    Camera {
        x,
        y,
        zoom: SIEGE_ZOOM,
    }
}

/// The `--demo siege` world.
pub struct SiegeSetup {
    pub session: LocalSession,
}

/// Spawns the `--demo siege` scenario.
pub fn siege_setup() -> SiegeSetup {
    let home = PlayerId(0);
    let enemy = PlayerId(1);
    let mut world = World::new(31);
    world.map = siege_map();

    if let Some(def) = world.data.building_key("hall") {
        world.spawn_building(def, home, Tile { x: 6, y: 6 });
    }
    if let Some(def) = world.data.building_key("watchtower") {
        world.spawn_building(def, home, Tile { x: 25, y: 22 });
    }
    spawn_units(
        &mut world,
        home,
        "settler",
        &[(10, 10), (11, 10), (10, 11), (11, 11)],
    );
    spawn_units(&mut world, home, "ram", &[(22, 22), (22, 23)]);
    spawn_units(&mut world, home, "boulder_engine", &[(20, 22)]);
    spawn_units(&mut world, home, "great_sling", &[(19, 24)]);

    // Player 1's barricade: a palisade wall spanning the map with a 1x4 gate.
    let gate_rows = GATE_TILE.y..=GATE_TILE.y + 3;
    if let Some(wall) = world.data.building_key("palisade") {
        for y in 0..48u16 {
            if gate_rows.contains(&y) {
                continue;
            }
            world.spawn_building(wall, enemy, Tile { x: WALL_X, y });
        }
    }
    if let Some(gate) = world.data.building_key("timber_gate") {
        world.spawn_building(gate, enemy, GATE_TILE);
    }
    spawn_units(&mut world, enemy, "levy", &[(33, 23), (33, 24), (33, 25)]);

    SiegeSetup {
        session: LocalSession::new(Game::from_world(world), home),
    }
}

/// Spawns a unit of `key` on each tile of `tiles`, ignoring unknown defs.
fn spawn_units(world: &mut World, owner: PlayerId, key: &str, tiles: &[(u16, u16)]) {
    let Some(def) = world.data.unit_key(key) else {
        return;
    };
    for &(x, y) in tiles {
        world.spawn_unit(def, owner, Pos::tile_center(Tile { x, y }));
    }
}

/// The `--demo siege` summary line.
pub fn siege_summary(world: &World) -> String {
    let p0 = living_units(world, PlayerId(0));
    let p1 = living_units(world, PlayerId(1));
    let buildings = world
        .entities
        .iter()
        .filter(|entity| {
            entity.hp > 0
                && world.data.building(entity.def).is_some()
                && world.data.unit(entity.def).is_none()
        })
        .count();
    let deployed = world
        .entities
        .iter()
        .filter(|entity| entity.unit.as_ref().is_some_and(|unit| unit.deployed))
        .count();
    format!("demo siege: p0 {p0} p1 {p1} buildings {buildings} deployed {deployed}")
}

/// Number of living real units of `owner`.
fn living_units(world: &World, owner: PlayerId) -> usize {
    world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == owner && entity.hp > 0 && world.data.unit(entity.def).is_some()
        })
        .count()
}

impl App {
    /// Scripts the siege demo: deploy the great sling on turn 0 and AttackMove
    /// every player-0 unit through the gate on turn 1.
    pub(crate) fn script_siege(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != Demo::Siege || tick_in_turn != 0 {
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if turn == 0 {
            let sling = session
                .world()
                .entities
                .iter()
                .find(|entity| {
                    entity.owner == PlayerId(0)
                        && session
                            .world()
                            .data
                            .unit(entity.def)
                            .is_some_and(|def| def.key == "great_sling")
                })
                .map(|entity| entity.id);
            if let Some(sling) = sling
                && let Some(session) = self.session.as_mut()
            {
                session.submit(vec![Command::Deploy {
                    units: vec![sling],
                    deployed: true,
                }]);
            }
        } else if turn == 1 {
            let units: Vec<EntityId> = session
                .world()
                .entities
                .iter()
                .filter(|entity| {
                    entity.owner == PlayerId(0)
                        && session.world().data.unit(entity.def).is_some()
                        && entity.unit.as_ref().is_some_and(|u| u.garrisoned.is_none())
                })
                .map(|entity| entity.id)
                .collect();
            if !units.is_empty()
                && let Some(session) = self.session.as_mut()
            {
                session.submit(vec![Command::AttackMove {
                    units,
                    to: SIEGE_MOVE,
                    queue: false,
                }]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_sim::World as SimWorld;

    fn count(world: &SimWorld, owner: PlayerId, key: &str) -> usize {
        world
            .entities
            .iter()
            .filter(|entity| {
                entity.owner == owner
                    && world
                        .data
                        .unit(entity.def)
                        .is_some_and(|def| def.key == key)
            })
            .count()
    }

    #[test]
    fn siege_demo_spawns_the_scripted_armies() {
        let setup = siege_setup();
        let world = setup.session.world();
        assert_eq!((world.map.width(), world.map.height()), (48, 48));
        assert_eq!(count(world, PlayerId(0), "settler"), 4);
        assert_eq!(count(world, PlayerId(0), "ram"), 2);
        assert_eq!(count(world, PlayerId(0), "boulder_engine"), 1);
        assert_eq!(count(world, PlayerId(0), "great_sling"), 1);
        assert_eq!(count(world, PlayerId(1), "levy"), 3);
        let buildings = world
            .entities
            .iter()
            .filter(|entity| world.data.building(entity.def).is_some())
            .count();
        assert!(buildings > 2 + 44);
    }

    #[test]
    fn siege_summary_reports_the_expected_format() {
        let setup = siege_setup();
        let line = siege_summary(setup.session.world());
        assert!(line.starts_with("demo siege: p0 "), "{line}");
        assert!(line.contains(" p1 3 "), "{line}");
        assert!(line.contains(" buildings "), "{line}");
        assert!(line.ends_with(" deployed 0"), "{line}");
    }
}
