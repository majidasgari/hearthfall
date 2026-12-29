//! Regression test: Saltreach's `tar_hulls` ship armor bonus must apply to
//! damage computed against a ship target owned by that player.

use hf_core::{EntityId, PlayerId, Pos};
use hf_sim::World;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world
        .data
        .unit_key(key)
        .unwrap_or_else(|| panic!("missing unit {key}"));
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

#[test]
fn tar_hulls_reduces_ranged_damage_to_saltreach_ship() {
    let mut world = World::new(29);
    assert!(world.set_faction(P0, "saltreach"));

    let ship = spawn(&mut world, "fireship", P0, Pos::new(0, 0));
    // Bowman has no bonus against ships; both units sit at the default elevation.
    let attacker = spawn(&mut world, "bowman", P1, Pos::new(1000, 0));

    // Fireship base pierce armor is 6 (assets/data/units.toml); tar_hulls adds
    // +1 to ship pierce armor.
    assert_eq!(world.compute_damage(attacker, ship, 24, true), 18);

    let tech = world.data.tech_key("tar_hulls").expect("tar_hulls tech");
    world.players[0].techs.push(tech);
    world.players[0].techs.sort_unstable();
    assert!(world.has_tech(P0, tech));

    assert_eq!(world.compute_damage(attacker, ship, 24, true), 17);
}
