//! `--demo battle` setup, scripted AttackMove and summary line.

use hf_ai::Game;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_net::LocalSession;
use hf_sim::{Command, World};

use crate::battle_map::battle_map;

/// Destination of the battle demo's AttackMove: the centre of tile (33, 24),
/// just in front of player 1's line, on the dirt strip across the map.
pub const BATTLE_MOVE: Pos = Pos::new(33_500, 24_500);

/// Seed of the battle demo world (deterministic).
const BATTLE_SEED: u64 = 29;

/// Player 0's roster, in spawn order.
const ARMY_ROSTER: [(&str, usize); 3] = [("levy", 6), ("bowman", 4), ("knight", 1)];
/// Player 0's spawn tiles, in the same order as [`ARMY_ROSTER`]. The line starts
/// east of the map edge so the 500-tick demo reaches combat early enough for deaths.
const ARMY_TILES: [(u16, u16); 11] = [
    (13, 21),
    (14, 21),
    (15, 21),
    (16, 21),
    (13, 22),
    (14, 22),
    (15, 22),
    (16, 22),
    (13, 23),
    (14, 23),
    (15, 23),
];
/// Player 1's roster, in spawn order.
const DEFENDER_ROSTER: [(&str, usize); 2] = [("levy", 5), ("bowman", 3)];
/// Player 1's spawn tiles, in the same order as [`DEFENDER_ROSTER`].
const DEFENDER_TILES: [(u16, u16); 8] = [
    (37, 21),
    (38, 21),
    (39, 21),
    (40, 21),
    (37, 22),
    (38, 22),
    (39, 22),
    (40, 22),
];
/// Player 1's watchtower, on the free tile just south of its line.
const WATCHTOWER_TILE: Tile = Tile { x: 38, y: 24 };

/// The `--demo battle` world plus the player-0 unit ids that AttackMove.
pub struct BattleSetup {
    pub session: LocalSession,
    pub army: Vec<EntityId>,
}

/// Spawns the battle demo: a 48x48 map with player 0's 11-unit army on the
/// west side and player 1's 8 units and watchtower on the east side.
pub fn battle_setup() -> BattleSetup {
    let owner = PlayerId(0);
    let enemy = PlayerId(1);
    let mut world = World::new(BATTLE_SEED);
    world.map = battle_map();

    let mut army = Vec::new();
    spawn_group(&mut world, owner, &ARMY_ROSTER, &ARMY_TILES, &mut army);
    let mut defenders = Vec::new();
    spawn_group(
        &mut world,
        enemy,
        &DEFENDER_ROSTER,
        &DEFENDER_TILES,
        &mut defenders,
    );
    if let Some(def) = world.data.building_key("watchtower") {
        world.spawn_building(def, enemy, WATCHTOWER_TILE);
    }

    let session = LocalSession::new(Game::from_world(world), owner);
    BattleSetup { session, army }
}

/// The one command the battle demo scripts: AttackMove player 0's whole army
/// across the middle of the map.
pub fn battle_attack_move(army: &[EntityId]) -> Command {
    Command::AttackMove {
        units: army.to_vec(),
        to: BATTLE_MOVE,
        queue: false,
    }
}

/// The `--demo battle` summary line: living player-0 units, living player-1
/// units including buildings, accumulated damage and projectiles fired.
pub fn battle_summary(world: &World, damage: i64, projectiles: u32) -> String {
    let p0 = world
        .entities
        .iter()
        .filter(|entity| entity.owner == PlayerId(0) && world.data.unit(entity.def).is_some())
        .count();
    let p1 = world
        .entities
        .iter()
        .filter(|entity| {
            entity.owner == PlayerId(1)
                && (world.data.unit(entity.def).is_some()
                    || world.data.building(entity.def).is_some())
        })
        .count();
    format!("demo battle: p0 {p0} p1 {p1} damage {damage} projectiles {projectiles}")
}

/// Spawns each roster entry on the next tile of `tiles`, appending the ids
/// that spawned to `out`. Missing definitions or occupied tiles are skipped.
fn spawn_group(
    world: &mut World,
    owner: PlayerId,
    roster: &[(&str, usize)],
    tiles: &[(u16, u16)],
    out: &mut Vec<EntityId>,
) {
    let mut index = 0usize;
    for &(key, count) in roster {
        let Some(def) = world.data.unit_key(key) else {
            continue;
        };
        for _ in 0..count {
            let Some(&(x, y)) = tiles.get(index) else {
                return;
            };
            index += 1;
            if let Some(id) = world.spawn_unit(def, owner, Pos::tile_center(Tile { x, y })) {
                out.push(id);
            }
        }
    }
}
