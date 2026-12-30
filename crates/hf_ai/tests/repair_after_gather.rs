//! Regression test: damaged buildings are repaired even when settlers are
//! already gathering after an earlier economy pass.

use hf_ai::difficulty::AiDifficulty;
use hf_ai::economy;
use hf_ai::state::AiState;
use hf_sim::{Command, EntityId, Order, PlayerId, Pos, Tile, World, apply_command};

const HOME: Tile = Tile { x: 20, y: 20 };

fn add_node(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).unwrap();
    world.spawn_resource(def, tile).unwrap()
}

#[test]
fn repairs_damaged_granary_after_settlers_are_gathering() {
    let mut world = World::new(7);
    let hall = world.data.building_key("hall").unwrap();
    let granary_def = world.data.building_key("granary").unwrap();
    let settler = world.data.unit_key("settler").unwrap();
    world.spawn_building(hall, PlayerId(0), HOME).unwrap();
    let granary = world
        .spawn_building(granary_def, PlayerId(0), Tile { x: 15, y: 20 })
        .unwrap();
    for i in 0..4 {
        let tile = Tile {
            x: 25 + (i % 4) as u16,
            y: 24 + (i / 4) as u16,
        };
        world
            .spawn_unit(settler, PlayerId(0), Pos::tile_center(tile))
            .unwrap();
    }
    let _bush = add_node(&mut world, "berry_bush", Tile { x: 24, y: 23 });
    let _tree = add_node(&mut world, "tree", Tile { x: 24, y: 24 });
    world.reveal_owner_tiles(PlayerId(0), HOME, 16);

    let mut state = AiState::new(PlayerId(0), AiDifficulty::Standard);
    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    for cmd in &cmds {
        apply_command(&mut world, PlayerId(0), cmd, &mut Vec::new());
    }
    assert!(
        cmds.iter().any(|cmd| matches!(cmd, Command::Gather { .. })),
        "first economy pass should assign gatherers"
    );

    world.entities.get_mut(granary).unwrap().hp = 100;

    let mut cmds = Vec::new();
    economy::think(&world, &mut state, &mut cmds);
    let repair = cmds.iter().find_map(|cmd| match cmd {
        Command::Repair { units, target, .. } if *target == granary => Some(units.clone()),
        _ => None,
    });
    let units = repair.expect("second economy pass should repair the damaged granary");
    assert!(!units.is_empty(), "repair command must name a settler");
    for id in units {
        let order = world.entities.get(id).unwrap().unit.as_ref().unwrap().order;
        assert!(
            !matches!(order, Order::Build { .. } | Order::Repair { .. }),
            "repair candidate must not already be building or repairing"
        );
    }
}
