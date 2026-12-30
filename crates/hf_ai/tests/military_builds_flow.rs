//! Integration tests proving military buildings are raised when economy has
//! already claimed every idle settler as a gatherer.

use hf_ai::Game;
use hf_ai::difficulty::AiDifficulty;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Order, World};

const ME: PlayerId = PlayerId(0);
const HOME: Tile = Tile { x: 20, y: 20 };
const MAX_STEPS: usize = 120;

fn spawn_building(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world.spawn_building(def, ME, tile).expect("spawn building")
}

fn spawn_settler(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler def");
    world
        .spawn_unit(def, ME, Pos::tile_center(tile))
        .expect("spawn settler")
}

/// Standard AI world with a Hall, drop-offs, enough population room that
/// economy does not start a cottage, and five visible idle settlers.
fn base_game(era: u8, extra: &[(&str, Tile)]) -> (Game, Vec<EntityId>) {
    let mut world = World::new(7);
    spawn_building(&mut world, "hall", HOME);
    spawn_building(&mut world, "cottage", Tile { x: 16, y: 20 });
    spawn_building(&mut world, "granary", Tile { x: 16, y: 23 });
    spawn_building(&mut world, "sawpit", Tile { x: 12, y: 20 });
    spawn_building(&mut world, "quarry_post", Tile { x: 12, y: 23 });
    spawn_building(&mut world, "barracks", Tile { x: 26, y: 20 });
    for &(key, tile) in extra {
        spawn_building(&mut world, key, tile);
    }
    let berry = world.data.node_key("berry_bush").expect("berry node");
    world
        .spawn_resource(berry, Tile { x: 26, y: 26 })
        .expect("spawn berry");
    let settlers: Vec<EntityId> = (0..5)
        .map(|i| spawn_settler(&mut world, Tile { x: 24, y: 26 + i }))
        .collect();
    world.reveal_owner_tiles(ME, HOME, 32);
    world.players[0].era = era;
    world.players[0].resources = [3_000_000; 4];
    let game = Game::from_world(world).with_ais(vec![(ME, AiDifficulty::Standard)]);
    (game, settlers)
}

fn has_site(world: &World, key: &str) -> bool {
    let Some(def) = world.data.building_key(key) else {
        return false;
    };
    world.entities.iter().any(|e| {
        e.owner == ME && e.def == def && e.building.as_ref().is_some_and(|b| b.build_ticks_left > 0)
    })
}

fn assert_target_build_flow(era: u8, target: &str, extra: &[(&str, Tile)]) {
    let (mut game, settlers) = base_game(era, extra);
    let mut events = Vec::new();

    game.step(&[], &mut events);
    assert_eq!(game.tick(), 1);
    assert!(
        !has_site(&game.world, target),
        "{target} site must not exist before any AI think"
    );

    // Standard AI first thinks on tick 30 (interval 30, player slot 0).
    for _ in 0..30 {
        events.clear();
        game.step(&[], &mut events);
    }
    assert_eq!(game.tick(), 31);
    assert!(
        !has_site(&game.world, target),
        "economy claims every idle settler for Gathering on the first think"
    );
    for &id in &settlers {
        let order = game
            .world
            .entities
            .get(id)
            .and_then(|e| e.unit.as_ref())
            .map(|u| u.order);
        assert!(
            matches!(order, Some(Order::Gather { .. })),
            "settler {id:?} should be gathering after first think, got {order:?}"
        );
    }

    // The next think happens on tick 60; military must now borrow a gatherer.
    let mut built = false;
    for _ in 31..MAX_STEPS {
        events.clear();
        game.step(&[], &mut events);
        if has_site(&game.world, target) {
            built = true;
            break;
        }
    }
    assert!(
        built,
        "{target} construction site never appeared within {MAX_STEPS} steps"
    );
}

#[test]
fn standard_ai_builds_watchtower_after_economy_claims_settlers() {
    assert_target_build_flow(2, "watchtower", &[]);
}

#[test]
fn standard_ai_builds_keep_after_economy_claims_settlers() {
    assert_target_build_flow(3, "keep", &[("watchtower", Tile { x: 24, y: 20 })]);
}

#[test]
fn standard_ai_builds_great_monument_after_economy_claims_settlers() {
    assert_target_build_flow(4, "great_monument", &[]);
}
