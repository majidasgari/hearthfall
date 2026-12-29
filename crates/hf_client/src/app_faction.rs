//! `--demo factions` setup, camera framing and summary line (phase 16).

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Map, Terrain, World};

use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// Camera centre of the faction demo, between the two keeps.
const FACTION_FOCUS: i32 = 16_000;
/// Camera zoom framing both keeps and their unique units.
const FACTION_ZOOM: f32 = 0.9;
/// Faction keys shown by the two demo players.
const P0_FACTION: &str = "aldermere";
const P1_FACTION: &str = "durnholt";

/// The 48x48 faction demo map: flat open grass.
pub fn faction_map() -> Map {
    Map::new(48, 48, Terrain::Grass)
}

/// Camera framing for the faction demo.
pub fn faction_camera() -> Camera {
    let (x, y) = pos_to_iso(FACTION_FOCUS, FACTION_FOCUS);
    Camera {
        x,
        y,
        zoom: FACTION_ZOOM,
    }
}

/// Running state of the `--demo factions` scenario.
#[derive(Clone, Debug, Default)]
pub struct FactionState {
    pub p0_faction: String,
    pub p1_faction: String,
    pub p0_unit: Option<EntityId>,
    pub p1_unit: Option<EntityId>,
    pub started: bool,
}

/// The `--demo factions` world plus its two factions and unique-unit ids.
pub struct FactionSetup {
    pub session: LocalSession,
    pub state: FactionState,
}

/// Spawns the `--demo factions` scenario: Aldermere keeps and a Mere Longbow
/// for player 0, Durnholt keeps and a Shieldbreaker for player 1.
pub fn faction_setup() -> FactionSetup {
    let mut world = World::new(61);
    world.map = faction_map();
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    assert!(world.set_faction(p0, P0_FACTION));
    assert!(world.set_faction(p1, P1_FACTION));

    spawn_building(&mut world, "keep", p0, Tile { x: 8, y: 12 });
    spawn_building(&mut world, "keep", p1, Tile { x: 24, y: 12 });
    let p0_unit = spawn_unit(&mut world, "mere_longbow", p0, Tile { x: 14, y: 16 });
    let p1_unit = spawn_unit(&mut world, "shieldbreaker", p1, Tile { x: 19, y: 16 });

    let state = FactionState {
        p0_faction: P0_FACTION.to_owned(),
        p1_faction: P1_FACTION.to_owned(),
        p0_unit,
        p1_unit,
        started: false,
    };
    FactionSetup {
        session: LocalSession::new(Game::from_world(world), p0),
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

/// The `--demo factions` summary line.
pub fn faction_summary(world: &World, p0_key: &str, p1_key: &str) -> String {
    format!(
        "demo factions: p0 {p0_key} p1 {p1_key} checksum {}",
        world.checksum()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faction_demo_has_two_factions_and_unique_units() {
        let setup = faction_setup();
        let world = setup.session.world();
        assert_eq!((world.map.width(), world.map.height()), (48, 48));
        assert_eq!(setup.state.p0_faction, "aldermere");
        assert_eq!(setup.state.p1_faction, "durnholt");
        assert_ne!(setup.state.p0_faction, setup.state.p1_faction);
        assert_eq!(
            world.player(PlayerId(0)).and_then(|p| p.faction),
            world.data.faction_key("aldermere")
        );
        assert_eq!(
            world.player(PlayerId(1)).and_then(|p| p.faction),
            world.data.faction_key("durnholt")
        );
        let unit_key = |id: Option<EntityId>| {
            id.and_then(|id| world.entities.get(id))
                .and_then(|entity| world.data.unit(entity.def))
                .map(|def| def.key.as_str())
        };
        assert_eq!(unit_key(setup.state.p0_unit), Some("mere_longbow"));
        assert_eq!(unit_key(setup.state.p1_unit), Some("shieldbreaker"));
    }

    #[test]
    fn faction_summary_matches_contract() {
        let setup = faction_setup();
        let world = setup.session.world();
        let line = faction_summary(world, &setup.state.p0_faction, &setup.state.p1_faction);
        assert_eq!(
            line,
            format!(
                "demo factions: p0 aldermere p1 durnholt checksum {}",
                world.checksum()
            )
        );
    }
}
