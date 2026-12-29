//! `--demo fog` setup, scripted outrider Move and summary line (task 10.2).
//!
//! Player 0's two outriders start south of their hall, out of sight of player 1's
//! watchtower at (24, 24). The scripted Move to [`FOG_MOVE`] brings the tower
//! into player 0's vision, which the demo's summary line reports.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, Map, Terrain, World};

/// Destination of the fog demo's scripted outrider Move.
pub const FOG_MOVE: Pos = Pos::new(22_500, 24_500);

/// Top-left tile of player 0's hall.
const HOME_HALL: Tile = Tile { x: 8, y: 8 };
/// Top-left tile of player 1's hall.
const ENEMY_HALL: Tile = Tile { x: 34, y: 34 };
/// Player 1's watchtower, out of player 0's initial sight.
const WATCHTOWER: Tile = Tile { x: 24, y: 24 };
/// Player 0's settlers, just south of their hall's 4x4 footprint (8..=11, 8..=11).
const SETTLER_TILES: [(u16, u16); 3] = [(10, 12), (11, 12), (10, 13)];
/// Player 0's outriders, east of the hall and outside its footprint.
const OUTRIDER_TILES: [(u16, u16); 2] = [(12, 11), (13, 11)];
/// Player 1's levies, north-west of their hall.
const LEVY_TILES: [(u16, u16); 2] = [(33, 33), (34, 33)];

/// The `--demo fog` world plus the player-0 outriders that Move to the middle.
pub struct FogSetup {
    pub session: LocalSession,
    pub outriders: Vec<EntityId>,
}

/// The 48x48 fog demo map.
pub fn fog_map() -> Map {
    Map::new(48, 48, Terrain::Grass)
}

/// Spawns the `--demo fog` world.
pub fn fog_setup() -> FogSetup {
    let home = PlayerId(0);
    let enemy = PlayerId(1);
    let mut world = World::new(0);
    world.map = fog_map();

    if let Some(def) = world.data.building_key("hall") {
        world.spawn_building(def, home, HOME_HALL);
        world.spawn_building(def, enemy, ENEMY_HALL);
    }
    if let Some(def) = world.data.building_key("watchtower") {
        world.spawn_building(def, enemy, WATCHTOWER);
    }
    if let Some(def) = world.data.unit_key("settler") {
        for (x, y) in SETTLER_TILES {
            world.spawn_unit(def, home, Pos::tile_center(Tile { x, y }));
        }
    }
    let mut outriders = Vec::new();
    if let Some(def) = world.data.unit_key("outrider") {
        for (x, y) in OUTRIDER_TILES {
            if let Some(id) = world.spawn_unit(def, home, Pos::tile_center(Tile { x, y })) {
                outriders.push(id);
            }
        }
    }
    if let Some(def) = world.data.unit_key("levy") {
        for (x, y) in LEVY_TILES {
            world.spawn_unit(def, enemy, Pos::tile_center(Tile { x, y }));
        }
    }

    FogSetup {
        session: LocalSession::new(Game::from_world(world), home),
        outriders,
    }
}

/// The one command the fog demo scripts: Move every outrider to [`FOG_MOVE`].
pub fn fog_script(units: &[EntityId]) -> Command {
    Command::Move {
        units: units.to_vec(),
        to: FOG_MOVE,
        queue: false,
    }
}

/// The `--demo fog` summary line: visible, explored and total tile counts.
pub fn fog_summary(world: &World, me: PlayerId) -> String {
    let mut visible = 0usize;
    let mut explored = 0usize;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            let tile = Tile { x, y };
            if world.is_visible(me, tile) {
                visible += 1;
            }
            if world.is_explored(me, tile) {
                explored += 1;
            }
        }
    }
    let total = usize::from(world.map.width()) * usize::from(world.map.height());
    format!("demo fog: visible {visible} explored {explored} total {total}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_sim::SimEvent;

    /// Tile of `FOG_MOVE` (22.5, 24.5).
    const MOVE_TILE: Tile = Tile { x: 22, y: 24 };
    /// The scripted Move executes on the first tick of turn 2 (input delay).
    const ARRIVE_CHECK_TICKS: u32 = 600;

    fn run_ticks(session: &mut LocalSession, ticks: u32) {
        let mut events: Vec<SimEvent> = Vec::new();
        for _ in 0..ticks {
            session.step_tick(&mut events);
        }
    }

    fn count_units(world: &World, owner: PlayerId, key: &str) -> usize {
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

    fn count_buildings(world: &World, owner: PlayerId, key: &str) -> usize {
        world
            .entities
            .iter()
            .filter(|entity| {
                entity.owner == owner
                    && world
                        .data
                        .building(entity.def)
                        .is_some_and(|def| def.key == key)
            })
            .count()
    }

    #[test]
    fn setup_spawns_the_scripted_forces() {
        let FogSetup { session, outriders } = fog_setup();
        assert_eq!(session.local_player(), PlayerId(0));
        let world = session.world();
        assert_eq!(world.tick, 0);
        assert_eq!((world.map.width(), world.map.height()), (48, 48));
        assert_eq!(world.map.terrain(Tile { x: 0, y: 0 }), Some(Terrain::Grass));
        assert_eq!(
            world.map.terrain(Tile { x: 47, y: 47 }),
            Some(Terrain::Grass)
        );

        assert_eq!(count_units(world, PlayerId(0), "settler"), 3);
        assert_eq!(count_units(world, PlayerId(0), "outrider"), 2);
        assert_eq!(count_units(world, PlayerId(0), "levy"), 0);
        assert_eq!(count_units(world, PlayerId(1), "levy"), 2);
        assert_eq!(count_units(world, PlayerId(1), "settler"), 0);
        assert_eq!(count_buildings(world, PlayerId(0), "hall"), 1);
        assert_eq!(count_buildings(world, PlayerId(1), "hall"), 1);
        assert_eq!(count_buildings(world, PlayerId(1), "watchtower"), 1);
        assert_eq!(count_buildings(world, PlayerId(0), "watchtower"), 0);
        assert!(
            world
                .entities
                .iter()
                .filter(|entity| entity.building.is_some())
                .all(|entity| entity
                    .building
                    .as_ref()
                    .is_some_and(|building| building.is_complete()))
        );

        assert_eq!(outriders.len(), 2);
        for id in &outriders {
            let entity = world.entities.get(*id).expect("outrider id resolves");
            assert_eq!(entity.owner, PlayerId(0));
            assert!(
                world
                    .data
                    .unit(entity.def)
                    .is_some_and(|def| def.key == "outrider")
            );
            assert!(entity.unit.is_some());
            let tile = entity.pos.tile();
            assert!(
                tile.x > 11 || tile.y > 11,
                "outrider must start outside the hall footprint, got {tile:?}"
            );
        }

        assert_eq!(
            fog_script(&outriders),
            Command::Move {
                units: outriders.clone(),
                to: FOG_MOVE,
                queue: false,
            }
        );
    }

    #[test]
    fn fresh_setup_reports_empty_vision() {
        let setup = fog_setup();
        let world = setup.session.world();
        let me = PlayerId(0);
        assert!(world.player(me).expect("player 0 exists").vision.is_empty());
        assert!(!world.is_visible(me, WATCHTOWER));
        assert!(!world.is_explored(me, WATCHTOWER));
        assert_eq!(
            fog_summary(world, me),
            "demo fog: visible 0 explored 0 total 2304"
        );
    }

    #[test]
    fn outrider_move_reveals_the_watchtower() {
        let FogSetup {
            mut session,
            outriders,
        } = fog_setup();
        assert!(
            !session.world().is_visible(PlayerId(0), WATCHTOWER),
            "the tower is hidden before any tick"
        );
        session.submit(vec![fog_script(&outriders)]);
        let mut events = Vec::new();
        session.step_tick(&mut events);
        assert!(
            !session.world().is_visible(PlayerId(0), WATCHTOWER),
            "the tower is still hidden after the first vision pass"
        );
        for _ in 1..ARRIVE_CHECK_TICKS {
            session.step_tick(&mut events);
        }

        let world = session.world();
        assert!(
            world.is_visible(PlayerId(0), WATCHTOWER),
            "the moved outriders see the watchtower"
        );
        assert!(world.is_explored(PlayerId(0), WATCHTOWER));
        let summary = fog_summary(world, PlayerId(0));
        assert!(summary.starts_with("demo fog: visible "));
        assert!(summary.ends_with("total 2304"));
    }

    #[test]
    fn outriders_reach_the_scripted_destination() {
        let FogSetup {
            mut session,
            outriders,
        } = fog_setup();
        session.submit(vec![fog_script(&outriders)]);
        run_ticks(&mut session, ARRIVE_CHECK_TICKS);

        let world = session.world();
        for id in &outriders {
            let entity = world.entities.get(*id).expect("outrider survives");
            let tile = entity.pos.tile();
            assert!(
                tile.x.abs_diff(MOVE_TILE.x) <= 2 && tile.y.abs_diff(MOVE_TILE.y) <= 2,
                "outrider {id:?} should be near {MOVE_TILE:?}, got {tile:?}"
            );
        }
    }
}
