//! Integration tests for projectiles, accuracy and Trajectory (phase 10, task 9.2).

use hf_core::{PlayerId, Pos, Tile};
use hf_sim::systems::projectile;
use hf_sim::{EntityId, ProjectileKind, SimEvent, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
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

fn hit_events(events: &[SimEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, SimEvent::ProjectileHit { .. }))
        .count()
}

#[test]
fn bowman_arrow_takes_travel_time_and_deals_damage_on_arrival() {
    let mut world = World::new(11);
    let bowman = spawn_unit(&mut world, "bowman", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let mut events = Vec::new();

    assert!(projectile::fire(&mut world, &mut events, bowman, target, 4));
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Arrow);
    assert_eq!(shot.speed, 1500);
    assert_eq!(shot.target_pos, Pos::new(4000, 1000));
    assert_eq!(hp(&world, target), 45, "no damage at fire time");
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileFired { kind, .. } if *kind == ProjectileKind::Arrow.code()
    )));

    events.clear();
    for _ in 0..10 {
        projectile::run(&mut world, &mut events);
    }
    assert_eq!(world.projectiles.len(), 1, "arrow still in flight");
    assert_eq!(hp(&world, target), 45);
    assert!(events.is_empty());

    for _ in 0..40 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    assert_eq!(hp(&world, target), 41);
    assert_eq!(hit_events(&events), 1);
    assert_eq!(dealt(&events, target), 4);
}

#[test]
fn moving_target_is_missed_but_impact_event_still_fires() {
    let mut world = World::new(12);
    let bowman = spawn_unit(&mut world, "bowman", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let mut events = Vec::new();

    assert!(projectile::fire(&mut world, &mut events, bowman, target, 4));
    events.clear();
    world.entities.get_mut(target).expect("target is live").pos = Pos::new(4000, 4000);

    for _ in 0..50 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    assert_eq!(hp(&world, target), 45);
    assert_eq!(hit_events(&events), 1);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::Dealt { .. }))
    );
}

#[test]
fn gunner_accuracy_700_scatters_misses() {
    let mut world = World::new(1234);
    let gunner_def = world.data.unit_key("gunner").expect("gunner definition");
    assert_eq!(
        world
            .data
            .unit(gunner_def)
            .expect("gunner definition loaded")
            .accuracy_permille,
        700
    );
    let gunner = spawn_unit(&mut world, "gunner", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let target_pos = Pos::new(4000, 1000);
    let mut events = Vec::new();
    let mut scattered = 0;

    for _ in 0..200 {
        world.projectiles.clear();
        events.clear();
        assert!(projectile::fire(
            &mut world,
            &mut events,
            gunner,
            target,
            16
        ));
        let shot = world.projectiles.last().expect("shot was fired");
        if shot.target_pos != target_pos {
            scattered += 1;
        }
    }
    assert!(
        (20..=120).contains(&scattered),
        "scattered shots: {scattered} of 200"
    );
    assert_eq!(hp(&world, target), 45);
}

fn trajectory_world(with_tech: bool) -> (World, EntityId, EntityId) {
    let mut world = World::new(123);
    let bowman = spawn_unit(&mut world, "bowman", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    world.snapshot_positions();
    world.entities.get_mut(target).expect("target is live").pos = Pos::new(4300, 1000);
    if with_tech {
        let tech = world.data.tech_key("trajectory").expect("trajectory tech");
        world.players[0].techs.push(tech);
    }
    (world, bowman, target)
}

#[test]
fn trajectory_tech_leads_a_moving_target() {
    let (mut world, bowman, target) = trajectory_world(true);
    let mut events = Vec::new();
    assert!(projectile::fire(&mut world, &mut events, bowman, target, 4));

    let shot = &world.projectiles[0];
    let moved = Pos::new(4300, 1000);
    let distance = Pos::new(1000, 1000).dist(moved);
    let ticks = (distance + 74) / 75;
    let expected_x = i64::from(moved.x) + 300 * ticks;
    assert_eq!(i64::from(shot.target_pos.x), expected_x);
    assert_eq!(shot.target_pos.y, 1000);
    assert!(shot.target_pos.x > moved.x);
}

#[test]
fn without_trajectory_the_target_position_is_not_led() {
    let (mut world, bowman, target) = trajectory_world(false);
    let mut events = Vec::new();
    assert!(projectile::fire(&mut world, &mut events, bowman, target, 4));
    assert_eq!(world.projectiles[0].target_pos, Pos::new(4300, 1000));
}

#[test]
fn boulder_splash_hits_a_neighbour_and_own_units() {
    let mut world = World::new(21);
    let engine = spawn_unit(&mut world, "boulder_engine", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let neighbour = spawn_unit(&mut world, "levy", P1, Pos::new(4500, 1000));
    let own = spawn_unit(&mut world, "levy", P0, Pos::new(4100, 1000));
    let far = spawn_unit(&mut world, "levy", P1, Pos::new(7000, 1000));
    let mut events = Vec::new();

    assert!(projectile::fire(
        &mut world,
        &mut events,
        engine,
        target,
        38
    ));
    assert_eq!(world.projectiles[0].kind, ProjectileKind::Boulder);
    events.clear();
    for _ in 0..100 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    assert_eq!(hp(&world, target), 45 - 38);
    assert_eq!(hp(&world, neighbour), 45 - 19);
    assert_eq!(hp(&world, own), 45 - 19);
    assert_eq!(hp(&world, far), 45);
    assert_eq!(dealt(&events, target), 38);
    assert_eq!(dealt(&events, neighbour), 19);
    assert_eq!(dealt(&events, own), 19);
    assert!(!events.iter().any(|event| matches!(
        event,
        SimEvent::Dealt { target: id, .. } if *id == far
    )));
    assert_eq!(hit_events(&events), 1);
}

#[test]
fn bolt_pierces_units_on_the_line_and_ignores_others() {
    let mut world = World::new(31);
    let thrower = spawn_unit(&mut world, "bolt_thrower", P0, Pos::new(1000, 1000));
    let primary = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let behind = spawn_unit(&mut world, "levy", P1, Pos::new(2500, 1000));
    let off_line = spawn_unit(&mut world, "levy", P1, Pos::new(2500, 1400));
    let own = spawn_unit(&mut world, "levy", P0, Pos::new(3000, 1000));
    let mut events = Vec::new();

    assert!(projectile::fire(
        &mut world,
        &mut events,
        thrower,
        primary,
        12
    ));
    assert_eq!(world.projectiles[0].kind, ProjectileKind::Bolt);
    events.clear();
    for _ in 0..50 {
        projectile::run(&mut world, &mut events);
    }
    assert!(world.projectiles.is_empty());
    assert_eq!(hp(&world, primary), 45 - 12);
    assert_eq!(hp(&world, behind), 45 - 12);
    assert_eq!(hp(&world, off_line), 45);
    assert_eq!(hp(&world, own), 45);
    assert_eq!(dealt(&events, primary), 12);
    assert_eq!(dealt(&events, behind), 12);
    assert_eq!(hit_events(&events), 1);
}

#[test]
fn powder_burst_resolves_in_the_same_tick() {
    let mut world = World::new(41);
    let raft = spawn_unit(&mut world, "powder_raft", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(1300, 1000));
    let mut events = Vec::new();

    assert!(projectile::fire(&mut world, &mut events, raft, target, 110));
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::PowderBurst);
    assert_eq!(shot.speed, 0);
    events.clear();
    projectile::run(&mut world, &mut events);

    assert!(world.projectiles.is_empty());
    assert_eq!(hp(&world, target), 45 - 110);
    assert_eq!(dealt(&events, target), 110);
    assert_eq!(hp(&world, raft), 60);
    assert!(!events.iter().any(|event| matches!(
        event,
        SimEvent::Dealt { target: id, .. } if *id == raft
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::ProjectileHit { kind, .. } if *kind == ProjectileKind::PowderBurst.code()
    )));
}

#[test]
fn fire_uses_the_kind_mapped_from_the_unit_definition() {
    let mut world = World::new(52);
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(5000, 5000));
    let cases = [
        ("bowman", ProjectileKind::Arrow),
        ("marksman", ProjectileKind::Arrow),
        ("horsebow", ProjectileKind::Arrow),
        ("war_galley", ProjectileKind::Arrow),
        ("gunner", ProjectileKind::Bullet),
        ("bombard", ProjectileKind::Bullet),
        ("great_sling", ProjectileKind::Stone),
        ("boulder_engine", ProjectileKind::Boulder),
        ("bolt_thrower", ProjectileKind::Bolt),
        ("fireship", ProjectileKind::Fire),
        ("powder_raft", ProjectileKind::PowderBurst),
    ];
    let mut events = Vec::new();

    for (key, expected) in cases {
        let attacker = spawn_unit(&mut world, key, P0, Pos::new(1000, 1000));
        world.projectiles.clear();
        assert!(
            projectile::fire(&mut world, &mut events, attacker, target, 1),
            "{key} fires"
        );
        let shot = world.projectiles.last().expect("shot was fired");
        assert_eq!(shot.kind, expected, "{key}");
        assert_eq!(shot.speed, expected.speed(), "{key}");
        assert_eq!(shot.splash_radius, expected.splash_radius(), "{key}");
        assert_eq!(shot.pierce, expected == ProjectileKind::Bolt, "{key}");
    }
}

#[test]
fn fire_rejects_dead_or_invalid_attackers_and_targets() {
    let mut world = World::new(51);
    let bowman = spawn_unit(&mut world, "bowman", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(4000, 1000));
    let mut events = Vec::new();

    world.entities.get_mut(target).expect("target is live").hp = 0;
    assert!(!projectile::fire(
        &mut world,
        &mut events,
        bowman,
        target,
        4
    ));
    world.entities.get_mut(target).expect("target is live").hp = 45;

    let tree_def = world.data.node_key("tree").expect("tree definition");
    let tree = world
        .spawn_resource(tree_def, Tile { x: 8, y: 8 })
        .expect("tree spawns");
    assert!(!projectile::fire(&mut world, &mut events, bowman, tree, 4));

    let wall_def = world
        .data
        .building_key("palisade")
        .expect("palisade definition");
    let wall = world
        .spawn_building(wall_def, P1, Tile { x: 20, y: 20 })
        .expect("palisade spawns");
    assert!(!projectile::fire(&mut world, &mut events, wall, target, 4));
    assert!(projectile::fire(&mut world, &mut events, bowman, wall, 4));
    assert_eq!(world.projectiles.len(), 1);

    world.entities.remove(bowman).expect("bowman removed");
    assert!(!projectile::fire(
        &mut world,
        &mut events,
        bowman,
        target,
        4
    ));

    let bowman = spawn_unit(&mut world, "bowman", P0, Pos::new(1000, 1000));
    world.entities.remove(target).expect("target removed");
    assert!(!projectile::fire(
        &mut world,
        &mut events,
        bowman,
        target,
        4
    ));
    assert_eq!(world.projectiles.len(), 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
    );
}
