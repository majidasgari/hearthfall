//! Phase 14 integration tests for warship projectiles and Powder Raft combat.

use hf_sim::systems::{projectile, target};
use hf_sim::{
    Command, EntityId, PlayerId, Pos, ProjectileKind, SimEvent, Stance, Tile, World, apply_command,
};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn spawn_at(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    spawn_at(world, key, owner, Pos::tile_center(tile))
}

fn unit_mut(world: &mut World, id: EntityId) -> &mut hf_sim::UnitState {
    world
        .entities
        .get_mut(id)
        .expect("unit is live")
        .unit
        .as_mut()
        .expect("unit state exists")
}

fn set_stance(world: &mut World, id: EntityId, stance: Stance) {
    unit_mut(world, id).stance = stance;
}

fn set_hp(world: &mut World, id: EntityId, hp: i32) {
    world.entities.get_mut(id).expect("entity is live").hp = hp;
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is live").hp
}

fn dealt(events: &[SimEvent], target: EntityId) -> i32 {
    events
        .iter()
        .filter_map(|event| match event {
            SimEvent::Dealt {
                target: id, amount, ..
            } if *id == target => Some(*amount),
            _ => None,
        })
        .sum()
}

fn attack(world: &mut World, issuer: PlayerId, unit: EntityId, target: EntityId) {
    assert!(apply_command(
        world,
        issuer,
        &Command::Attack {
            units: vec![unit],
            target,
            queue: false,
        },
        &mut Vec::new(),
    ));
}

#[test]
fn war_galley_fires_arrows_and_kills_target() {
    let mut world = World::new(1401);
    let galley = spawn(&mut world, "war_galley", P0, Tile { x: 5, y: 5 });
    let victim = spawn(&mut world, "levy", P1, Tile { x: 7, y: 5 });
    set_hp(&mut world, victim, 12);
    set_stance(&mut world, victim, Stance::NoAttack);
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Arrow);
    assert_eq!(shot.speed, 1500);
    assert_eq!(shot.attack, 6);
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileFired { kind, .. } if *kind == ProjectileKind::Arrow.code()
    )));

    for _ in 0..200 {
        if world.entities.get(victim).is_none() {
            break;
        }
        world.step(&[], &mut events);
    }
    assert!(
        world.entities.get(victim).is_none(),
        "victim dies to arrows"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileHit { kind, .. } if *kind == ProjectileKind::Arrow.code()
    )));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == victim))
    );
    assert_eq!(dealt(&events, victim), 12);
    assert_eq!(world.entities.get(galley).expect("galley lives").hp, 120);
}

#[test]
fn fireship_fire_projectile_uses_spec_data_damage() {
    let mut world = World::new(1402);
    let fireship = spawn(&mut world, "fireship", P0, Tile { x: 5, y: 5 });
    let victim = spawn(&mut world, "powder_raft", P1, Tile { x: 6, y: 5 });
    set_stance(&mut world, victim, Stance::NoAttack);
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Fire);
    assert_eq!(shot.speed, 1200);
    assert_eq!(shot.splash_radius, 600);
    assert_eq!(shot.attack, 3);
    // Reload 250 ms = 5 ticks.
    assert_eq!(unit_mut(&mut world, fireship).attack_cd, 5);
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileFired { kind, .. } if *kind == ProjectileKind::Fire.code()
    )));

    events.clear();
    for _ in 0..40 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    // Closed SPEC §5.4 unit data (assets/data/units.toml): attack 3 plus +2 vs `ship`
    // bonus minus the powder_raft's pierce armor 3 = 2. This is the recorded SPEC-data
    // choice; the phase-spec line "fireship deals 110 damage on contact" conflicts with
    // the unit data (see docs/DECISIONS.md).
    let expected = 3 + 2 - 3;
    assert_eq!(world.compute_damage(fireship, victim, 3, true), expected);
    assert_eq!(hp(&world, victim), 60 - expected);
    assert_eq!(dealt(&events, victim), expected);
}

#[test]
fn powder_raft_self_destructs_and_spares_allies_and_owner() {
    let mut world = World::new(1403);
    let raft = spawn(&mut world, "powder_raft", P0, Tile { x: 5, y: 5 });
    let primary = spawn_at(&mut world, "war_galley", P2, Pos::new(6500, 5500));
    let neighbour = spawn_at(&mut world, "war_galley", P2, Pos::new(7100, 5500));
    let far = spawn_at(&mut world, "war_galley", P2, Pos::new(9500, 5500));
    // Player 1 is on player 0's team (an ally inside the blast radius).
    world.players[1].team = 0;
    let ally = spawn_at(&mut world, "war_galley", P1, Pos::new(6300, 5500));
    let own = spawn_at(&mut world, "war_galley", P0, Pos::new(6700, 5500));
    for id in [primary, neighbour, far, ally, own] {
        set_stance(&mut world, id, Stance::NoAttack);
    }
    attack(&mut world, P0, raft, primary);
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert!(world.entities.get(raft).is_none(), "raft removes itself");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == raft))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileHit { kind, .. } if *kind == ProjectileKind::PowderBurst.code()
    )));
    // Primary: attack 110 - pierce armor 6 = 104; splash neighbour: 52.
    assert_eq!(hp(&world, primary), 120 - 104);
    assert_eq!(dealt(&events, primary), 104);
    assert_eq!(hp(&world, neighbour), 120 - 52);
    assert_eq!(dealt(&events, neighbour), 52);
    assert_eq!(hp(&world, far), 120);
    assert_eq!(dealt(&events, far), 0);
    assert_eq!(hp(&world, ally), 120, "same-team ally is spared");
    assert_eq!(dealt(&events, ally), 0);
    assert_eq!(hp(&world, own), 120, "owner's own units are spared");
    assert_eq!(dealt(&events, own), 0);
    assert_eq!(dealt(&events, raft), 0);
}

#[test]
fn powder_raft_move_within_one_tile_of_hostile_ship_detonates() {
    let mut world = World::new(1404);
    world.map = hf_sim::Map::new(64, 64, hf_sim::Terrain::DeepWater);
    let raft = spawn(&mut world, "powder_raft", P0, Tile { x: 5, y: 5 });
    let ship = spawn(&mut world, "war_galley", P1, Tile { x: 6, y: 5 });
    set_stance(&mut world, ship, Stance::NoAttack);
    assert!(apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![raft],
            to: Pos::new(5500, 8500),
            queue: false,
        },
        &mut Vec::new(),
    ));
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert!(
        world.entities.get(raft).is_none(),
        "raft detonates and dies"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileFired { kind, .. } if *kind == ProjectileKind::PowderBurst.code()
    )));
    assert_eq!(hp(&world, ship), 120 - 104);
    assert_eq!(dealt(&events, ship), 104);
    assert_eq!(dealt(&events, raft), 0);
}

#[test]
fn gun_carrack_bullet_has_splash_500_and_damages_neighbour() {
    let mut world = World::new(1405);
    let carrack = spawn(&mut world, "gun_carrack", P0, Tile { x: 5, y: 5 });
    let primary = spawn_at(&mut world, "war_galley", P1, Pos::new(9500, 5500));
    let neighbour = spawn_at(&mut world, "war_galley", P1, Pos::new(9900, 5500));
    let far = spawn_at(&mut world, "war_galley", P1, Pos::new(10200, 5500));
    for id in [primary, neighbour, far] {
        set_stance(&mut world, id, Stance::NoAttack);
    }
    let mut events = Vec::new();

    assert!(projectile::fire(
        &mut world,
        &mut events,
        carrack,
        primary,
        40
    ));
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Bullet);
    assert_eq!(shot.splash_radius, 500);
    assert_eq!(shot.speed, ProjectileKind::Bullet.speed());
    events.clear();
    for _ in 0..60 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    // Attack 40 - pierce armor 6 = 34; wide-bullet splash deals half (17).
    assert_eq!(hp(&world, primary), 120 - 34);
    assert_eq!(dealt(&events, primary), 34);
    assert_eq!(hp(&world, neighbour), 120 - 17);
    assert_eq!(dealt(&events, neighbour), 17);
    assert_eq!(hp(&world, far), 120);
    assert_eq!(dealt(&events, far), 0);
}

#[test]
fn ship_arrow_cannot_hit_land_unit_out_of_range_but_can_in_range() {
    let mut world = World::new(1406);
    let galley = spawn(&mut world, "war_galley", P0, Tile { x: 5, y: 5 });
    let levy = spawn_at(&mut world, "levy", P1, Pos::new(12000, 5500));
    set_stance(&mut world, levy, Stance::NoAttack);
    attack(&mut world, P0, galley, levy);
    let mut events = Vec::new();

    // 6500 units > war galley range 6 tiles + 300 target radius.
    world.step(&[], &mut events);
    assert!(world.projectiles.is_empty());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
    );
    assert_eq!(hp(&world, levy), 45);

    world.entities.get_mut(levy).expect("levy lives").pos = Pos::new(8500, 5500);
    events.clear();
    world.step(&[], &mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileFired { kind, .. } if *kind == ProjectileKind::Arrow.code()
    )));
    for _ in 0..60 {
        if hp(&world, levy) < 45 {
            break;
        }
        world.step(&[], &mut events);
    }
    assert_eq!(hp(&world, levy), 45 - 6);
    assert_eq!(dealt(&events, levy), 6);
}

#[test]
fn fireship_cannot_hit_land_unit_out_of_range_but_can_in_range() {
    let mut world = World::new(1407);
    let fireship = spawn(&mut world, "fireship", P0, Tile { x: 5, y: 5 });
    let levy = spawn_at(&mut world, "levy", P1, Pos::new(9000, 5500));
    set_stance(&mut world, levy, Stance::NoAttack);
    attack(&mut world, P0, fireship, levy);
    let mut events = Vec::new();

    // 3500 units > fireship range 2 tiles + 300 target radius.
    world.step(&[], &mut events);
    assert!(world.projectiles.is_empty());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
    );
    assert_eq!(hp(&world, levy), 45);

    world.entities.get_mut(levy).expect("levy lives").pos = Pos::new(7000, 5500);
    events.clear();
    world.step(&[], &mut events);
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Fire);
    assert_eq!(shot.speed, 1200);
    assert_eq!(shot.splash_radius, 600);
    for _ in 0..40 {
        projectile::run(&mut world, &mut events);
    }
    // No ship tag on a levy: attack 3 - 0 armor.
    assert_eq!(hp(&world, levy), 45 - 3);
    assert_eq!(dealt(&events, levy), 3);
}

#[test]
fn unarmed_ships_never_acquire_targets() {
    for key in ["trade_barge", "ferry", "fishing_skiff"] {
        let mut world = World::new(1408);
        let ship = spawn(&mut world, key, P0, Tile { x: 5, y: 5 });
        let enemy = spawn(&mut world, "war_galley", P1, Tile { x: 6, y: 5 });
        assert_eq!(hp(&world, enemy), 120);
        target::run(&mut world);
        let unit = world
            .entities
            .get(ship)
            .expect("ship lives")
            .unit
            .as_ref()
            .expect("unit state");
        assert_eq!(unit.target, None, "{key} never acquires a target");
    }
}
