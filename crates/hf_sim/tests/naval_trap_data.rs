//! Fish Trap resource seeds are data-driven: the completed trap copies
//! `amount_milli` from the `fish_trap` node definition.

use hf_data::Def;
use hf_sim::{PlayerId, Tile, World};

const P0: PlayerId = PlayerId(0);
const TILE: Tile = Tile { x: 4, y: 4 };

fn spawn_fish_trap(world: &mut World) -> hf_sim::EntityId {
    let def = world
        .data
        .building_key("fish_trap")
        .expect("fish_trap building def");
    world
        .spawn_building(def, P0, TILE)
        .expect("fish_trap spawns")
}

fn set_fish_trap_amount(world: &mut World, amount_milli: i64) {
    let mut found = false;
    for def in &mut world.data.defs {
        if let Def::Node(node) = def
            && node.key == "fish_trap"
        {
            node.amount_milli = amount_milli;
            found = true;
            break;
        }
    }
    assert!(found, "fish_trap node definition exists");
}

#[test]
fn default_fish_trap_uses_node_definition_amount() {
    let mut world = World::new(1);
    let id = spawn_fish_trap(&mut world);
    let resource = world
        .entities
        .get(id)
        .and_then(|entity| entity.resource.as_ref())
        .expect("finished fish_trap carries a resource");
    let node_key = world
        .data
        .node(resource.node)
        .expect("resource node def exists")
        .key
        .clone();
    assert_eq!(node_key, "fish_trap");
    assert_eq!(resource.remaining, 700_000);
    assert_eq!(resource.max, 700_000);
}

#[test]
fn changing_fish_trap_node_amount_changes_finished_trap() {
    let mut world = World::new(1);
    set_fish_trap_amount(&mut world, 123_000);
    let id = spawn_fish_trap(&mut world);
    let resource = world
        .entities
        .get(id)
        .and_then(|entity| entity.resource.as_ref())
        .expect("finished fish_trap carries a resource");
    let node_key = world
        .data
        .node(resource.node)
        .expect("resource node def exists")
        .key
        .clone();
    assert_eq!(node_key, "fish_trap");
    assert_eq!(resource.remaining, 123_000);
    assert_eq!(resource.max, 123_000);
}
