//! `scout::think` keeps fog-aware enemy sighting history in `AiState::enemy_seen`.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::scout;
use hf_ai::state::AiState;
use hf_core::{PlayerId, Pos, Tile};
use hf_sim::World;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) {
    let def = world.data.unit_key(key).expect("unit def");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("spawn unit");
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("spawn building");
}

fn think_scout(world: &World, state: &mut AiState) {
    let mut cmds = Vec::new();
    scout::think(world, state, &mut cmds);
}

#[test]
fn enemy_seen_retains_history_and_merges_current_visible_counts() {
    let mut world = World::new(41);
    let levy_tile = Tile { x: 40, y: 40 };
    spawn_unit(&mut world, "levy", FOE, levy_tile);
    spawn_unit(&mut world, "levy", FOE, Tile { x: 41, y: 40 });
    spawn_building(&mut world, "hall", FOE, Tile { x: 44, y: 40 });
    world.reveal_owner_tiles(ME, Tile { x: 42, y: 40 }, 5);

    let mut state = AiState::new(ME, AiDifficulty::Standard);
    think_scout(&world, &mut state);

    let levy = world.data.unit_key("levy").expect("levy");
    let hall = world.data.building_key("hall").expect("hall");
    assert_eq!(state.enemy_seen.len(), 2, "{:?}", state.enemy_seen);
    assert_eq!(
        state
            .enemy_seen
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>(),
        [(levy, 2), (hall, 1)].into_iter().collect(),
    );
    let mut sorted = state.enemy_seen.clone();
    sorted.sort_by_key(|(def, _)| *def);
    assert_eq!(
        sorted, state.enemy_seen,
        "enemy_seen must stay sorted by DefId"
    );

    // Lose all vision: previously recorded sightings must remain.
    world.players[0].vision.clear();
    think_scout(&world, &mut state);
    assert_eq!(state.enemy_seen, sorted, "history must survive lost vision");

    // Expose only one levy tile: its count updates, the unseen hall stays recorded.
    let width = usize::from(world.map.width());
    let height = usize::from(world.map.height());
    world.players[0].vision = vec![0; width * height];
    world.players[0].vision[usize::from(levy_tile.y) * width + usize::from(levy_tile.x)] = 2;
    think_scout(&world, &mut state);
    assert_eq!(state.enemy_seen.len(), 2, "{:?}", state.enemy_seen);
    let counts: std::collections::BTreeMap<_, _> = state.enemy_seen.iter().copied().collect();
    assert_eq!(
        counts.get(&levy),
        Some(&1),
        "visible count replaces old count"
    );
    assert_eq!(counts.get(&hall), Some(&1), "unseen hall entry is retained");
    let mut sorted = state.enemy_seen.clone();
    sorted.sort_by_key(|(def, _)| *def);
    assert_eq!(
        sorted, state.enemy_seen,
        "enemy_seen must stay sorted by DefId"
    );
}
