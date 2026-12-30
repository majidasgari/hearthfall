//! Defense must not target a stored attacker that has left visibility under fog.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::military;
use hf_ai::state::AiState;
use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, World};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("spawn unit")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("spawn building")
}

fn spawn_many(world: &mut World, key: &str, owner: PlayerId, n: u16, tile: Tile) -> Vec<EntityId> {
    let mut out = Vec::new();
    for i in 0..n {
        out.push(spawn_unit(
            world,
            key,
            owner,
            Tile {
                x: tile.x + i,
                y: tile.y,
            },
        ));
    }
    out
}

fn think_military(world: &World, state: &mut AiState) -> Vec<Command> {
    let mut cmds = Vec::new();
    military::think(world, state, &mut cmds);
    cmds
}

fn attack_target(cmds: &[Command]) -> Option<EntityId> {
    cmds.iter().find_map(|c| match c {
        Command::Attack { target, .. } => Some(*target),
        _ => None,
    })
}

fn defense_scenario(seed: u64) -> (World, EntityId, EntityId, AiState) {
    let mut world = World::new(seed);
    let hall = spawn_building(&mut world, "hall", ME, Tile { x: 4, y: 4 });
    spawn_many(&mut world, "levy", ME, 3, Tile { x: 8, y: 6 });
    let attacker = spawn_unit(&mut world, "levy", FOE, Tile { x: 14, y: 6 });
    world.reveal_owner_tiles(ME, Tile { x: 4, y: 4 }, 4);
    world.tick = 60;
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    state.attacked_at = Some(0);
    state.attacked_by = Some(attacker);
    state.attacked_target = Some(hall);
    (world, hall, attacker, state)
}

#[test]
fn hidden_recorded_attacker_is_not_targeted_and_falls_back_to_visible_hostile() {
    let (mut world, _hall, attacker, mut state) = defense_scenario(31);
    assert!(state.difficulty.use_fog(), "Standard must use fog");
    let attacker_tile = world.entities.get(attacker).expect("attacker").pos.tile();
    assert!(
        !world.is_visible(ME, attacker_tile),
        "attacker tile must start hidden"
    );

    // 1. Hidden attacker only: no hostile is known, so no Attack at all.
    let cmds = think_military(&world, &mut state);
    assert_eq!(
        attack_target(&cmds),
        None,
        "leaked hidden attacker: {cmds:?}"
    );
    assert!(
        !cmds.iter().any(|c| matches!(c, Command::Attack { .. })),
        "no Attack when no visible hostile exists: {cmds:?}"
    );

    // 2. Hidden attacker + visible hostile near the hall: target the visible one.
    let visible = spawn_unit(&mut world, "levy", FOE, Tile { x: 7, y: 5 });
    world.reveal_owner_tiles(ME, Tile { x: 7, y: 5 }, 2);
    assert!(world.is_visible(ME, Tile { x: 7, y: 5 }));
    assert!(!world.is_visible(ME, attacker_tile));
    let mut state = AiState::new(ME, AiDifficulty::Standard);
    state.attacked_at = Some(0);
    state.attacked_by = Some(attacker);
    let cmds = think_military(&world, &mut state);
    assert_eq!(attack_target(&cmds), Some(visible), "{cmds:?}");
    assert_ne!(attack_target(&cmds), Some(attacker));

    // 3. Original attacker visible (and nearest): it is targeted again.
    let (mut world, _hall, attacker, mut state) = defense_scenario(32);
    let attacker_tile = world.entities.get(attacker).expect("attacker").pos.tile();
    world.reveal_owner_tiles(ME, attacker_tile, 2);
    assert!(world.is_visible(ME, attacker_tile));
    let cmds = think_military(&world, &mut state);
    assert_eq!(attack_target(&cmds), Some(attacker), "{cmds:?}");
}
