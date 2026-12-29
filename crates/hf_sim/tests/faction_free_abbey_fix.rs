//! Phase 16 review fix 2: the first free Sunmarch Abbey tech is restored
//! when its research is cancelled or the Abbey is deleted/destroyed.

use hf_core::{EntityId, PlayerId, Tile};
use hf_data::{Cost, TechDef};
use hf_sim::{Command, World, apply_command, systems};

const P0: PlayerId = PlayerId(0);

fn world_with_faction(seed: u64, key: &str) -> World {
    let mut world = World::new(seed);
    assert!(world.set_faction(P0, key), "faction {key} exists");
    world
}

fn spawn_abbey(world: &mut World, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key("abbey").expect("abbey key");
    world
        .spawn_building(def, P0, Tile { x, y })
        .expect("abbey spawns")
}

fn tech_def(world: &World, key: &str) -> TechDef {
    let id = world.data.tech_key(key).expect("tech key");
    world.data.tech(id).expect("tech def").clone()
}

fn issue(world: &mut World, cmd: &Command) -> bool {
    apply_command(world, P0, cmd, &mut Vec::new())
}

fn research_left(world: &World, building: EntityId) -> Option<hf_core::DefId> {
    let state = world.entities.get(building)?.building.as_ref()?;
    state.research.map(|(def, _)| def)
}

#[test]
fn cancelled_free_abbey_research_restores_bonus() {
    let mut world = world_with_faction(16_201, "sunmarch");
    world.players[0].era = 3;
    world.players[0].resources = [0; 4];
    let abbey = spawn_abbey(&mut world, 10, 10);
    let tech = tech_def(&world, "fervent_preaching");
    let tech_id = tech.def_id;
    assert!(world.free_first_abbey_tech(P0));
    assert_eq!(world.tech_cost(P0, &tech), Cost::default());

    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: tech_id,
        }
    ));
    assert!(world.players[0].free_abbey_tech_used);
    assert_eq!(world.players[0].resources, [0; 4]);
    assert_eq!(research_left(&world, abbey), Some(tech_id));

    assert!(issue(
        &mut world,
        &Command::CancelQueue {
            building: abbey,
            slot: 0,
        }
    ));
    assert_eq!(research_left(&world, abbey), None);
    assert!(!world.players[0].free_abbey_tech_used);
    assert!(world.free_first_abbey_tech(P0));
    assert_eq!(world.tech_cost(P0, &tech), Cost::default());
    assert_eq!(world.tech_cost(P0, &tech).gold, 0);
    assert_eq!(world.players[0].resources, [0; 4]);

    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: tech_id,
        }
    ));
    assert_eq!(research_left(&world, abbey), Some(tech_id));
    assert_eq!(world.players[0].resources, [0; 4]);
}

#[test]
fn deleted_abbey_restores_free_research_bonus() {
    let mut world = world_with_faction(16_202, "sunmarch");
    world.players[0].era = 3;
    world.players[0].resources = [0; 4];
    let abbey = spawn_abbey(&mut world, 10, 10);
    let first = tech_def(&world, "fervent_preaching");
    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: first.def_id,
        }
    ));
    assert!(world.players[0].free_abbey_tech_used);

    assert!(issue(&mut world, &Command::Delete { entity: abbey }));
    assert!(world.entities.get(abbey).is_none());
    assert!(!world.players[0].free_abbey_tech_used);
    assert!(world.free_first_abbey_tech(P0));

    let second = tech_def(&world, "long_faith");
    assert_eq!(world.tech_cost(P0, &second), Cost::default());
    let abbey = spawn_abbey(&mut world, 12, 10);
    assert_eq!(world.players[0].resources, [0; 4]);
    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: second.def_id,
        }
    ));
    assert_eq!(research_left(&world, abbey), Some(second.def_id));
    assert_eq!(world.players[0].resources, [0; 4]);
}

#[test]
fn destroyed_abbey_restores_free_research_bonus() {
    let mut world = world_with_faction(16_203, "sunmarch");
    world.players[0].era = 3;
    world.players[0].resources = [0; 4];
    let abbey = spawn_abbey(&mut world, 10, 10);
    let first = tech_def(&world, "fervent_preaching");
    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: first.def_id,
        }
    ));
    assert!(world.players[0].free_abbey_tech_used);

    world.entities.get_mut(abbey).expect("abbey").hp = 0;
    systems::death::run(&mut world, &mut Vec::new());
    assert!(world.entities.get(abbey).is_none());
    assert!(!world.players[0].free_abbey_tech_used);
    assert!(world.free_first_abbey_tech(P0));

    let second = tech_def(&world, "long_faith");
    assert_eq!(world.tech_cost(P0, &second), Cost::default());
    let abbey = spawn_abbey(&mut world, 12, 10);
    assert_eq!(world.players[0].resources, [0; 4]);
    assert!(issue(
        &mut world,
        &Command::Research {
            building: abbey,
            def: second.def_id,
        }
    ));
    assert_eq!(research_left(&world, abbey), Some(second.def_id));
    assert_eq!(world.players[0].resources, [0; 4]);
}
