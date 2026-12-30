//! Phase 10 combat integration tests for the damage formula and melee splash.

use hf_sim::{Command, EntityId, PlayerId, Pos, SimEvent, Stance, Tile, UnitState, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    spawn_at(world, key, owner, Pos::tile_center(tile))
}

fn spawn_at(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn unit_mut(world: &mut World, id: EntityId) -> &mut UnitState {
    world
        .entities
        .get_mut(id)
        .expect("unit is alive")
        .unit
        .as_mut()
        .expect("unit state")
}

fn set_hp(world: &mut World, id: EntityId, hp: i32) {
    world.entities.get_mut(id).expect("entity is alive").hp = hp;
}

fn set_stance(world: &mut World, id: EntityId, stance: Stance) {
    unit_mut(world, id).stance = stance;
}

fn pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is alive").pos
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is alive").hp
}

fn attack_order(units: Vec<EntityId>, target: EntityId) -> (PlayerId, Command) {
    (
        P0,
        Command::Attack {
            units,
            target,
            queue: false,
        },
    )
}

#[test]
fn damage_formula_uses_melee_or_pierce_armor() {
    let mut world = World::new(1);
    let levy = spawn(&mut world, "levy", P0, Tile { x: 2, y: 2 });
    let footman = spawn(&mut world, "footman", P1, Tile { x: 3, y: 2 });
    let knight = spawn(&mut world, "knight", P1, Tile { x: 4, y: 2 });
    // Footman: 0 melee armor, 1 pierce armor.
    assert_eq!(world.compute_damage(levy, footman, 5, false), 5);
    assert_eq!(world.compute_damage(levy, footman, 5, true), 4);
    // Knight: 2 melee armor, 2 pierce armor.
    assert_eq!(world.compute_damage(levy, knight, 5, false), 3);
    assert_eq!(world.compute_damage(levy, knight, 5, true), 3);
}

#[test]
fn damage_formula_adds_bonuses_against_target_tags() {
    let mut world = World::new(2);
    let spear = spawn(&mut world, "spear_levy", P0, Tile { x: 2, y: 2 });
    let knight = spawn(&mut world, "knight", P1, Tile { x: 3, y: 2 });
    let levy = spawn(&mut world, "levy", P1, Tile { x: 4, y: 2 });
    // Spear Levy: attack 3, +12 against mounted; a knight has 2 melee armor.
    assert_eq!(world.compute_damage(spear, knight, 3, false), 13);
    // Infantry is not mounted: no bonus against a levy.
    assert_eq!(world.compute_damage(spear, levy, 3, false), 3);

    // Ram: attack 3, +120 against buildings; a palisade has no armor.
    let ram = spawn(&mut world, "ram", P0, Tile { x: 2, y: 4 });
    let palisade = world
        .data
        .building_key("palisade")
        .and_then(|def| world.spawn_building(def, P1, Tile { x: 3, y: 4 }))
        .expect("palisade spawns");
    assert_eq!(world.compute_damage(ram, palisade, 3, false), 123);
}

#[test]
fn damage_formula_scales_by_elevation_and_has_minimum_one() {
    let mut world = World::new(3);
    assert!(world.map.set_elevation(Tile { x: 3, y: 2 }, 2));
    let low = spawn(&mut world, "levy", P0, Tile { x: 2, y: 2 });
    let high = spawn(&mut world, "levy", P1, Tile { x: 3, y: 2 });
    assert_eq!(world.compute_damage(high, low, 8, false), 10);
    assert_eq!(world.compute_damage(low, high, 8, false), 6);
    // 1 * 75 / 100 floors to 0, but damage never drops below 1.
    assert_eq!(world.compute_damage(low, high, 1, false), 1);
}

#[test]
fn war_beast_splash_damages_nearby_enemies_only() {
    let mut world = World::new(9);
    let beast = spawn(&mut world, "war_beast", P0, Tile { x: 10, y: 10 });
    let primary = spawn(&mut world, "levy", P1, Tile { x: 11, y: 10 });
    let origin = pos(&world, primary);
    let near_a = spawn_at(&mut world, "levy", P1, Pos::new(origin.x + 700, origin.y));
    let near_b = spawn_at(&mut world, "levy", P1, Pos::new(origin.x, origin.y + 700));
    let far = spawn_at(
        &mut world,
        "levy",
        P1,
        Pos::new(origin.x + 701, origin.y + 701),
    );
    let friend = spawn_at(&mut world, "levy", P0, Pos::new(origin.x - 700, origin.y));
    set_hp(&mut world, primary, 500);
    for id in [primary, near_a, near_b, far, friend] {
        set_stance(&mut world, id, Stance::NoAttack);
    }
    let mut events = Vec::new();
    world.step(&[attack_order(vec![beast], primary)], &mut events);

    // War Beast attack 14 vs an unarmoured levy: 14 primary, thin splash 14 / 2 = 7.
    assert_eq!(hp(&world, primary), 500 - 14);
    assert_eq!(hp(&world, near_a), 45 - 7);
    assert_eq!(hp(&world, near_b), 45 - 7);
    assert_eq!(hp(&world, far), 45);
    assert_eq!(hp(&world, friend), 45);

    let attacked: Vec<EntityId> = events
        .iter()
        .filter_map(|event| match event {
            SimEvent::Attacked { target, .. } => Some(*target),
            _ => None,
        })
        .collect();
    assert_eq!(attacked, vec![primary]);
    for victim in [near_a, near_b] {
        assert!(events.iter().any(|event| {
            matches!(event, SimEvent::Dealt { target, amount, .. }
                if *target == victim && *amount == 7)
        }));
    }
    assert!(!events.iter().any(|event| {
        matches!(event, SimEvent::Dealt { target, .. }
            if *target == far || *target == friend)
    }));
}
