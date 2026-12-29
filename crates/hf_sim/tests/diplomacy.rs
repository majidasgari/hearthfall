//! Integration tests for diplomacy (task 14.5): relation matrix, the
//! `SetDiplomacy` command, combat targeting and allied vision with cartography.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, Relation, World, apply_command};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn step(world: &mut World) {
    world.step(&[], &mut Vec::new());
}

/// Steps until the vision pass for the current tick has run (tick % 4 == 0
/// before the step), returning with the world one tick past that pass.
fn next_vision_pass(world: &mut World) {
    while !world.tick.is_multiple_of(4) {
        step(world);
    }
    step(world);
}

fn spawn(world: &mut World, key: &str, owner: PlayerId, at: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(at))
        .expect("unit spawns")
}

fn diplo(world: &mut World, issuer: PlayerId, to: PlayerId, relation: Relation) -> bool {
    let command = Command::SetDiplomacy { to, relation };
    apply_command(world, issuer, &command, &mut Vec::new())
}

fn target_of(world: &World, id: EntityId) -> Option<EntityId> {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state")
        .target
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("unit is alive").hp
}

fn visible_count(world: &World, player: PlayerId) -> usize {
    let mut count = 0;
    for y in 0..world.map.height() {
        for x in 0..world.map.width() {
            if world.is_visible(player, Tile { x, y }) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn default_relations_are_hostile_offsymmetric_and_symmetric() {
    let world = World::new(1401);
    for a in 0u8..8 {
        for b in 0u8..8 {
            let pa = PlayerId(a);
            let pb = PlayerId(b);
            let expected = if a == b {
                Relation::Ally
            } else {
                Relation::Enemy
            };
            assert_eq!(world.relation(pa, pb), expected, "({a}, {b})");
            assert_eq!(world.relation(pa, pb), world.relation(pb, pa));
        }
    }
    assert!(world.hostile(P0, P1));
    assert!(!world.allied(P0, P1));
    assert!(world.allied(P0, P0));
    assert!(!world.hostile(P0, P0));
}

#[test]
fn set_diplomacy_updates_both_directions_and_validates_slots() {
    let mut world = World::new(1402);
    assert!(diplo(&mut world, P0, P1, Relation::Ally));
    assert_eq!(world.diplomacy[0][1], Relation::Ally);
    assert_eq!(world.diplomacy[1][0], Relation::Ally);
    assert!(world.allied(P0, P1));
    assert!(world.allied(P1, P0));
    assert!(!world.hostile(P0, P1));
    assert!(!world.hostile(P1, P0));
    // Other pairs are untouched.
    assert_eq!(world.relation(P0, P2), Relation::Enemy);
    assert_eq!(world.relation(P1, P2), Relation::Enemy);

    // Setting the same relation again is still a valid command.
    assert!(diplo(&mut world, P0, P1, Relation::Ally));

    assert!(diplo(&mut world, P1, P0, Relation::Neutral));
    assert_eq!(world.diplomacy[0][1], Relation::Neutral);
    assert_eq!(world.diplomacy[1][0], Relation::Neutral);
    assert!(!world.allied(P0, P1));
    assert!(!world.allied(P1, P0));
    assert!(!world.hostile(P0, P1));
    assert!(!world.hostile(P1, P0));

    assert!(diplo(&mut world, P0, P1, Relation::Enemy));
    assert!(world.hostile(P0, P1));
    assert!(world.hostile(P1, P0));
    assert!(!world.allied(P0, P1));

    // Invalid: self, inactive target, non-player target, non-player issuer.
    assert!(!diplo(&mut world, P0, P0, Relation::Ally));
    assert_eq!(world.diplomacy[0][0], Relation::Ally);
    world.players[1].active = false;
    assert!(!diplo(&mut world, P0, P1, Relation::Ally));
    assert_eq!(world.diplomacy[0][1], Relation::Enemy);
    assert_eq!(world.diplomacy[1][0], Relation::Enemy);
    world.players[1].active = true;
    assert!(!diplo(&mut world, P0, PlayerId(9), Relation::Ally));
    assert!(!diplo(&mut world, PlayerId(9), P0, Relation::Ally));
    assert!(!diplo(&mut world, P0, PlayerId::NATURE, Relation::Ally));
}

#[test]
fn diplomacy_changes_targeting_and_attack_permission() {
    let mut world = World::new(1403);
    let a = spawn(&mut world, "levy", P0, Tile { x: 10, y: 10 });
    let b = spawn(&mut world, "levy", P1, Tile { x: 11, y: 10 });

    // Default Enemy: P0's levy acquires and hits P1's levy.
    step(&mut world);
    assert_eq!(target_of(&world, a), Some(b));

    // Ally: the target is cleared and no damage is dealt while allied.
    assert!(diplo(&mut world, P0, P1, Relation::Ally));
    let hp_a = hp_of(&world, a);
    let hp_b = hp_of(&world, b);
    step(&mut world);
    assert_eq!(target_of(&world, a), None);
    assert_eq!(target_of(&world, b), None);
    assert_eq!(hp_of(&world, a), hp_a);
    assert_eq!(hp_of(&world, b), hp_b);
    let attack = Command::Attack {
        units: vec![a],
        target: b,
        queue: false,
    };
    assert!(!apply_command(&mut world, P0, &attack, &mut Vec::new()));

    // Enemy again: explicit attack is accepted and auto-targeting resumes.
    assert!(diplo(&mut world, P0, P1, Relation::Enemy));
    assert!(apply_command(&mut world, P0, &attack, &mut Vec::new()));
    step(&mut world);
    assert_eq!(target_of(&world, a), Some(b));
    // The levy's attack cooldown was spent on the first hostile tick, so wait
    // for the reload before checking that damage resumes.
    for _ in 0..80 {
        if hp_of(&world, b) < hp_b {
            break;
        }
        step(&mut world);
    }
    assert!(hp_of(&world, b) < hp_b);
}

#[test]
fn allied_vision_is_shared_only_with_cartography() {
    let mut world = World::new(1404);
    let a = Tile { x: 10, y: 10 };
    let b = Tile { x: 40, y: 40 };
    spawn(&mut world, "settler", P0, a);
    spawn(&mut world, "settler", P1, b);
    // P2 is neither allied nor a source of sight; give it cartography to prove
    // cartography alone does not reveal tiles for non-allies.
    let tech = world
        .data
        .tech_key("cartography")
        .expect("cartography tech");
    world.players[2].techs.push(tech);
    assert!(diplo(&mut world, P0, P1, Relation::Ally));

    // Without cartography each ally sees only its own square.
    step(&mut world);
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(visible_count(&world, P1), 121);
    assert_eq!(visible_count(&world, P2), 0);
    assert!(world.is_visible(P0, a));
    assert!(!world.is_visible(P0, b));
    assert!(world.is_visible(P1, b));
    assert!(!world.is_visible(P1, a));

    // P0 researches cartography: P0's sight is shared with ally P1, but P1
    // (no cartography) does not reveal its square to P0.
    world.players[0].techs.push(tech);
    next_vision_pass(&mut world);
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(visible_count(&world, P1), 242);
    assert_eq!(visible_count(&world, P2), 0);
    assert!(world.is_visible(P0, a));
    assert!(!world.is_visible(P0, b));
    assert!(world.is_visible(P1, a));
    assert!(world.is_visible(P1, b));
    assert!(!world.is_visible(P2, a));
    assert!(!world.is_visible(P2, b));

    // Removing P0's cartography stops sharing in that direction; P1's shared
    // tile a stays explored only, while P0 never saw b.
    world.players[0].techs.clear();
    next_vision_pass(&mut world);
    assert_eq!(visible_count(&world, P0), 121);
    assert_eq!(visible_count(&world, P1), 121);
    assert!(!world.is_visible(P0, b));
    assert!(!world.is_visible(P1, a));
    assert!(!world.is_explored(P0, b));
    assert!(world.is_explored(P1, a));

    // Reverse direction: cartography on P1 shares P1's sight with P0 only.
    world.players[1].techs.push(tech);
    next_vision_pass(&mut world);
    assert_eq!(visible_count(&world, P0), 242);
    assert_eq!(visible_count(&world, P1), 121);
    assert_eq!(visible_count(&world, P2), 0);
    assert!(world.is_visible(P0, a));
    assert!(world.is_visible(P0, b));
    assert!(!world.is_visible(P1, a));
    assert!(world.is_visible(P1, b));
}
