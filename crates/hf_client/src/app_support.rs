//! `--demo support` setup, scripted orders and summary line (phase 15).
//!
//! Player 0 has a chapel (hall), an Abbey, two Markets, two Chaplains, five
//! relics and a Trade Wagon. One Chaplain fetches a relic and auto-delivers it to
//! the Abbey; the other converts a nearby enemy levy; the wagon trades between
//! the two own markets.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Resource, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, Map, Stance, Terrain, World};

use crate::app::{App, Demo};
use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// Camera centre of the support demo, over the chapel, Abbey and markets.
const SUPPORT_FOCUS_X: i32 = 19_000;
const SUPPORT_FOCUS_Y: i32 = 14_000;
/// Camera zoom so the whole support settlement fits on screen.
const SUPPORT_ZOOM: f32 = 0.78;

/// The 48x48 support demo map: open grass with a dirt yard near the Abbey.
pub fn support_map() -> Map {
    let mut map = Map::new(48, 48, Terrain::Grass);
    for y in 12..=18u16 {
        for x in 10..=23u16 {
            map.set_terrain(Tile { x, y }, Terrain::Dirt);
        }
    }
    map
}

/// Camera framing for the support demo.
pub fn support_camera() -> Camera {
    let (x, y) = pos_to_iso(SUPPORT_FOCUS_X, SUPPORT_FOCUS_Y);
    Camera {
        x,
        y,
        zoom: SUPPORT_ZOOM,
    }
}

/// Running state of the `--demo support` script.
#[derive(Clone, Debug, Default)]
pub struct SupportState {
    pub relic_chaplain: Option<EntityId>,
    pub convert_chaplain: Option<EntityId>,
    pub wagon: Option<EntityId>,
    pub home_market: Option<EntityId>,
    pub far_market: Option<EntityId>,
    pub relic: Option<EntityId>,
    pub converted: u32,
    pub started: bool,
}

/// The `--demo support` world plus its scripted unit ids.
pub struct SupportSetup {
    pub session: LocalSession,
    pub state: SupportState,
}

/// Spawns the `--demo support` scenario.
pub fn support_setup() -> SupportSetup {
    let home = PlayerId(0);
    let enemy = PlayerId(1);
    let mut world = World::new(51);
    world.map = support_map();

    spawn_building(&mut world, "hall", home, Tile { x: 6, y: 8 });
    spawn_building(&mut world, "abbey", home, Tile { x: 13, y: 8 });
    let home_market = spawn_building(&mut world, "market", home, Tile { x: 9, y: 15 });
    let far_market = spawn_building(&mut world, "market", home, Tile { x: 20, y: 15 });

    // Five relics per map: one next to the fetching Chaplain, four scattered.
    let relic_tiles = [
        Tile { x: 12, y: 11 },
        Tile { x: 24, y: 9 },
        Tile { x: 26, y: 14 },
        Tile { x: 30, y: 20 },
        Tile { x: 36, y: 24 },
    ];
    let mut first_relic = None;
    for tile in relic_tiles {
        if let Some(id) = world.spawn_relic(tile)
            && first_relic.is_none()
        {
            first_relic = Some(id);
        }
    }

    let relic_chaplain = spawn_unit(&mut world, "chaplain", home, Tile { x: 11, y: 11 });
    let convert_chaplain = spawn_unit(&mut world, "chaplain", home, Tile { x: 18, y: 11 });
    let wagon = spawn_unit(&mut world, "trade_wagon", home, Tile { x: 10, y: 14 });
    // A passive enemy levy so the second Chaplain can demonstrate conversion.
    if let Some(levy) = spawn_unit(&mut world, "levy", enemy, Tile { x: 20, y: 11 })
        && let Some(unit) = world
            .entities
            .get_mut(levy)
            .and_then(|entity| entity.unit.as_mut())
    {
        unit.stance = Stance::NoAttack;
    }

    let state = SupportState {
        relic_chaplain,
        convert_chaplain,
        wagon,
        home_market,
        far_market,
        relic: first_relic,
        converted: 0,
        started: false,
    };
    SupportSetup {
        session: LocalSession::new(Game::from_world(world), home),
        state,
    }
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> Option<EntityId> {
    let def = world.data.building_key(key)?;
    world.spawn_building(def, owner, tile)
}

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> Option<EntityId> {
    let def = world.data.unit_key(key)?;
    world.spawn_unit(def, owner, Pos::tile_center(tile))
}

/// The `--demo support` summary line.
pub fn support_summary(world: &World, converted: u32) -> String {
    let player = world.player(PlayerId(0));
    let gold = player.map_or(0, |p| p.resources[Resource::Gold.index()] / 1000);
    let relics = player.map_or(0, |p| p.relics);
    let price = world.market.price[Resource::Food.index()];
    format!("demo support: gold {gold} relics {relics} converted {converted} price {price}")
}

impl App {
    /// Scripts the support demo on the first tick of turn 0: send one Chaplain
    /// to fetch the nearby relic and the Trade Wagon to its home market.
    pub(crate) fn script_support(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != Demo::Support || self.support.started || turn != 0 || tick_in_turn != 0 {
            return;
        }
        self.support.started = true;
        let mut commands = Vec::new();
        if let (Some(chaplain), Some(relic)) = (self.support.relic_chaplain, self.support.relic) {
            commands.push(Command::Gather {
                units: vec![chaplain],
                target: relic,
                queue: false,
            });
        }
        if let (Some(wagon), Some(market)) = (self.support.wagon, self.support.home_market) {
            commands.push(Command::Gather {
                units: vec![wagon],
                target: market,
                queue: false,
            });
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
    fn support_demo_spawns_buildings_units_and_five_relics() {
        let setup = support_setup();
        let world = setup.session.world();
        assert_eq!((world.map.width(), world.map.height()), (48, 48));
        let count_buildings = |key: &str| {
            world
                .entities
                .iter()
                .filter(|entity| {
                    world
                        .data
                        .building(entity.def)
                        .is_some_and(|def| def.key == key)
                })
                .count()
        };
        assert_eq!(count_buildings("hall"), 1);
        assert_eq!(count_buildings("abbey"), 1);
        assert_eq!(count_buildings("market"), 2);
        let count_units = |key: &str| {
            world
                .entities
                .iter()
                .filter(|entity| {
                    world
                        .data
                        .unit(entity.def)
                        .is_some_and(|def| def.key == key)
                })
                .count()
        };
        assert_eq!(count_units("chaplain"), 2);
        assert_eq!(count_units("trade_wagon"), 1);
        let relics = world
            .entities
            .iter()
            .filter(|entity| {
                entity
                    .resource
                    .as_ref()
                    .and_then(|resource| world.data.node(resource.node))
                    .is_some_and(|node| node.key == "relic")
            })
            .count();
        assert_eq!(relics, 5);
        let line = support_summary(world, 0);
        assert!(
            line.starts_with("demo support: gold ") && line.contains(" price 100000"),
            "{line}"
        );
    }
}
