//! Integration tests for gate and wall passability (phase 13, task 12.1).

use hf_sim::path::MoveLayer;
use hf_sim::path::astar::astar;
use hf_sim::{Map, PlayerId, Terrain, Tile, World};

/// Owner of every gate and wall in these tests (and the gate owner).
const OWNER: PlayerId = PlayerId(0);
/// A player on their own team: never allied with [`OWNER`].
const ENEMY: PlayerId = PlayerId(1);
/// A player we put on [`OWNER`]'s team, making them an ally.
const ALLY: PlayerId = PlayerId(2);

const GATE_KEYS: [&str; 2] = ["timber_gate", "stone_gate"];

/// Spawns a finished building of `key` owned by `owner` at `tile`.
fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns inside the map");
}

/// Inclusive footprint tiles of `key` with its top-left tile at `origin`.
fn footprint(world: &World, key: &str, origin: Tile) -> Vec<Tile> {
    let id = world.data.building_key(key).expect("building definition");
    let def = world.data.building(id).expect("building definition");
    let (top_left, bottom_right) = hf_sim::building_footprint(def, origin);
    let mut tiles = Vec::new();
    for y in top_left.y..=bottom_right.y {
        for x in top_left.x..=bottom_right.x {
            tiles.push(Tile { x, y });
        }
    }
    tiles
}

/// Joins `ally` to `owner`'s team so `World::allied(ally, owner)` is true.
fn ally_to(world: &mut World, ally: PlayerId, owner: PlayerId) {
    world.players[ally.index()].team = world.players[owner.index()].team;
}

/// 40x20 grass map with a wall line at x = 20 that only a 1x4 gate at y 8..=11
/// leaves open; the gate belongs to [`OWNER`].
fn gate_world(gate_key: &str) -> World {
    let mut world = World::new(12);
    world.map = Map::new(40, 20, Terrain::Grass);
    let gate_origin = Tile { x: 20, y: 8 };
    spawn(&mut world, gate_key, OWNER, gate_origin);
    for y in 0..20u16 {
        if (8..=11).contains(&y) {
            continue;
        }
        spawn(&mut world, "palisade", OWNER, Tile { x: 20, y });
    }
    world
}

/// A tile is one of the gate's footprint tiles.
fn is_gate_tile(gate_tiles: &[Tile], tile: Tile) -> bool {
    gate_tiles.contains(&tile)
}

#[test]
fn gate_footprint_is_passable_for_owner_and_ally_but_blocked_for_enemy() {
    for key in GATE_KEYS {
        let mut world = World::new(11);
        ally_to(&mut world, ALLY, OWNER);
        let origin = Tile { x: 10, y: 10 };
        spawn(&mut world, key, OWNER, origin);
        let tiles = footprint(&world, key, origin);
        assert_eq!(tiles.len(), 4, "{key} has a 1x4 footprint");

        let owner_grid = world.pass_grid_for(OWNER, MoveLayer::Land);
        let ally_grid = world.pass_grid_for(ALLY, MoveLayer::Land);
        let enemy_grid = world.pass_grid_for(ENEMY, MoveLayer::Land);
        for tile in tiles {
            assert!(
                owner_grid.get(tile),
                "{key}: footprint tile {tile:?} is passable for its owner"
            );
            assert!(
                ally_grid.get(tile),
                "{key}: footprint tile {tile:?} is passable for an ally"
            );
            assert!(
                !enemy_grid.get(tile),
                "{key}: footprint tile {tile:?} blocks an enemy"
            );
        }
    }
}

#[test]
fn astar_passes_through_the_gate_for_owner_and_ally_but_not_the_enemy() {
    for key in GATE_KEYS {
        let mut world = gate_world(key);
        ally_to(&mut world, ALLY, OWNER);
        assert!(world.allied(ALLY, OWNER), "ally team setup");
        let gate_tiles = footprint(&world, key, Tile { x: 20, y: 8 });
        let start = Tile { x: 10, y: 10 };
        let goal = Tile { x: 30, y: 10 };

        for player in [OWNER, ALLY] {
            let grid = world.pass_grid_for(player, MoveLayer::Land);
            let result = astar(&grid, start, goal, 0);
            assert!(
                result.complete,
                "{key}: {player:?} finds a route through the wall line"
            );
            assert!(
                result.path.iter().any(|&t| is_gate_tile(&gate_tiles, t)),
                "{key}: {player:?} path crosses the gate, got {:?}",
                result.path
            );
            assert!(
                result.path.iter().all(|&t| grid.get(t)),
                "{key}: {player:?} path stays on passable tiles"
            );
        }

        let enemy_grid = world.pass_grid_for(ENEMY, MoveLayer::Land);
        let result = astar(&enemy_grid, start, goal, 0);
        assert!(
            !result.complete,
            "{key}: the enemy cannot cross the unbroken wall line"
        );
        assert!(
            result.path.iter().all(|&t| !is_gate_tile(&gate_tiles, t)),
            "{key}: enemy path must not contain gate tiles, got {:?}",
            result.path
        );
    }
}

#[test]
fn walls_block_every_player() {
    let mut world = World::new(13);
    let palisade = Tile { x: 5, y: 5 };
    let stone_wall = Tile { x: 7, y: 5 };
    spawn(&mut world, "palisade", OWNER, palisade);
    spawn(&mut world, "stone_wall", OWNER, stone_wall);

    let mut wall_tiles = footprint(&world, "palisade", palisade);
    wall_tiles.extend(footprint(&world, "stone_wall", stone_wall));
    for raw in 0u8..8 {
        let player = PlayerId(raw);
        let grid = world.pass_grid_for(player, MoveLayer::Land);
        for &tile in &wall_tiles {
            assert!(
                !grid.get(tile),
                "{tile:?} must block player {raw}, own walls included"
            );
        }
    }
}

#[test]
fn pass_grid_for_differs_between_owner_and_enemy_only_at_gate_tiles() {
    for key in GATE_KEYS {
        let mut world = World::new(14);
        let origin = Tile { x: 10, y: 10 };
        spawn(&mut world, key, OWNER, origin);
        let tiles = footprint(&world, key, origin);
        let owner_grid = world.pass_grid_for(OWNER, MoveLayer::Land);
        let enemy_grid = world.pass_grid_for(ENEMY, MoveLayer::Land);

        for &tile in &tiles {
            assert!(owner_grid.get(tile), "{key}: owner passes {tile:?}");
            assert!(!enemy_grid.get(tile), "{key}: enemy is blocked at {tile:?}");
            assert_ne!(
                owner_grid.get(tile),
                enemy_grid.get(tile),
                "{key}: grids must differ at gate tile {tile:?}"
            );
        }

        for y in 0..world.map.height() {
            for x in 0..world.map.width() {
                let tile = Tile { x, y };
                if is_gate_tile(&tiles, tile) {
                    continue;
                }
                assert_eq!(
                    owner_grid.get(tile),
                    enemy_grid.get(tile),
                    "{key}: only gate tiles may differ between players, {tile:?} does"
                );
            }
        }
    }
}
