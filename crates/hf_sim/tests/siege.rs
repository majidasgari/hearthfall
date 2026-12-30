//! Integration tests for siege deployment and siege-unit projectiles (phase 13, task 12.4).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::systems::siege;
use hf_sim::{
    Command, Order, ProjectileKind, Route, SimEvent, Stance, UnitState, World, apply_command,
};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("entity is live")
        .unit
        .as_ref()
        .expect("unit state")
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is live").hp
}

fn deploy(world: &mut World, units: Vec<EntityId>, deployed: bool) {
    apply_command(
        world,
        P0,
        &Command::Deploy { units, deployed },
        &mut Vec::new(),
    );
}

fn fired(events: &[SimEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
}

fn hit(events: &[SimEvent], kind: ProjectileKind) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            SimEvent::ProjectileHit { kind: code, .. } if *code == kind.code()
        )
    })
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

#[test]
fn deploy_counts_down_and_undeploy_clears_immediately() {
    let mut world = World::new(7);
    let sling_def = world.data.unit_key("great_sling").expect("great sling");
    let sling = world
        .spawn_unit(sling_def, P0, Pos::new(2500, 2500))
        .expect("great sling spawns");
    let levy_def = world.data.unit_key("levy").expect("levy");

    assert_eq!(siege::DEPLOY_TICKS, 120);
    assert!(siege::deployable(
        world.data.unit(sling_def).expect("great sling def")
    ));
    assert!(!siege::deployable(
        world.data.unit(levy_def).expect("levy def")
    ));

    let start = unit(&world, sling);
    assert!(!start.deployed);
    assert_eq!(start.deploy_ticks, 0);

    deploy(&mut world, vec![sling], true);
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 120);

    let mut events = Vec::new();
    for _ in 0..30 {
        world.step(&[], &mut events);
    }
    assert_eq!(unit(&world, sling).deploy_ticks, 90);

    // Deploying again while already deployed must not restart the countdown.
    deploy(&mut world, vec![sling], true);
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 90);

    for _ in 0..90 {
        world.step(&[], &mut events);
    }
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 0);

    // Deploying an already ready unit keeps it ready.
    deploy(&mut world, vec![sling], true);
    assert_eq!(unit(&world, sling).deploy_ticks, 0);

    // Undeploy clears both fields immediately, without waiting for a tick.
    deploy(&mut world, vec![sling], false);
    let state = unit(&world, sling);
    assert!(!state.deployed);
    assert_eq!(state.deploy_ticks, 0);

    // A fresh deploy from not-deployed restarts the whole timer.
    deploy(&mut world, vec![sling], true);
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 120);

    for _ in 0..5 {
        world.step(&[], &mut events);
    }
    assert_eq!(unit(&world, sling).deploy_ticks, 115);

    // Undeploying mid-countdown also clears immediately.
    deploy(&mut world, vec![sling], false);
    let state = unit(&world, sling);
    assert!(!state.deployed);
    assert_eq!(state.deploy_ticks, 0);
}

#[test]
fn deploy_stops_a_moving_unit_and_ignores_non_deployables() {
    let mut world = World::new(8);
    let sling = spawn_unit(&mut world, "great_sling", P0, Pos::new(2500, 2500));
    let levy = spawn_unit(&mut world, "levy", P0, Pos::new(6000, 2500));
    let ram = spawn_unit(&mut world, "ram", P0, Pos::new(10000, 2500));
    let mut events = Vec::new();

    apply_command(
        &mut world,
        P0,
        &Command::Move {
            units: vec![sling],
            to: Pos::new(4500, 2500),
            queue: false,
        },
        &mut events,
    );
    for _ in 0..5 {
        world.step(&[], &mut events);
    }
    assert!(unit(&world, sling).moving, "sling walks before deploy");

    deploy(&mut world, vec![sling], true);
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 120);
    assert!(!state.moving);
    assert_eq!(state.target, None);
    assert_eq!(state.route, Route::None);
    assert!(state.path.is_empty());
    assert_eq!(state.gather, None);
    assert_eq!(state.order, Order::Idle);

    // Non-deployables ignore Deploy in both directions.
    deploy(&mut world, vec![levy, ram], true);
    for id in [levy, ram] {
        let state = unit(&world, id);
        assert!(!state.deployed);
        assert_eq!(state.deploy_ticks, 0);
    }
    deploy(&mut world, vec![levy, ram], false);
    for id in [levy, ram] {
        let state = unit(&world, id);
        assert!(!state.deployed);
        assert_eq!(state.deploy_ticks, 0);
    }

    // A mixed list only changes the deployable unit.
    deploy(&mut world, vec![levy, sling, ram], false);
    let state = unit(&world, sling);
    assert!(!state.deployed);
    assert_eq!(state.deploy_ticks, 0);
    for id in [levy, ram] {
        let state = unit(&world, id);
        assert!(!state.deployed);
        assert_eq!(state.deploy_ticks, 0);
    }

    deploy(&mut world, vec![levy, sling, ram], true);
    let state = unit(&world, sling);
    assert!(state.deployed);
    assert_eq!(state.deploy_ticks, 120);
    for id in [levy, ram] {
        let state = unit(&world, id);
        assert!(!state.deployed);
        assert_eq!(state.deploy_ticks, 0);
    }
}

#[test]
fn great_sling_cannot_fire_until_deployed_for_120_ticks() {
    let mut world = World::new(9);
    let sling = spawn_unit(&mut world, "great_sling", P0, Pos::new(8500, 8500));
    // Hall (4x4, origin 16,8) centre is (18000, 10000): 9734 units from the
    // sling, inside range 16 and outside min range 4.
    let hall = spawn_building(&mut world, "hall", P1, Tile { x: 16, y: 8 });
    let hall_hp = hp(&world, hall);
    let mut events = Vec::new();

    apply_command(
        &mut world,
        P0,
        &Command::Attack {
            units: vec![sling],
            target: hall,
            queue: false,
        },
        &mut events,
    );

    // 119 undeployed ticks: no shot may leave the great sling.
    for tick in 0..119 {
        events.clear();
        world.step(&[], &mut events);
        assert!(
            !fired(&events),
            "undeployed great sling fired at tick {tick}"
        );
        assert!(
            world.projectiles.is_empty(),
            "projectile launched at tick {tick}"
        );
        assert_eq!(hp(&world, hall), hall_hp, "hall damaged at tick {tick}");
    }
    let state = unit(&world, sling);
    assert!(!state.deployed);
    assert_eq!(state.deploy_ticks, 0);

    deploy(&mut world, vec![sling], true);
    assert_eq!(unit(&world, sling).deploy_ticks, siege::DEPLOY_TICKS);

    let mut fired_at = None;
    for tick in 0..(siege::DEPLOY_TICKS + 5) {
        events.clear();
        world.step(&[], &mut events);
        let deploy_ticks = unit(&world, sling).deploy_ticks;
        if fired(&events) {
            assert_eq!(deploy_ticks, 0, "fired while still deploying");
            fired_at = Some(tick);
            break;
        }
        assert!(
            deploy_ticks > 0,
            "great sling did not fire after deployment finished at tick {tick}"
        );
    }
    assert!(fired_at.is_some(), "great sling never fired");
    assert!(
        !world.projectiles.is_empty(),
        "the fired stone is in flight"
    );
    assert_eq!(hp(&world, hall), hall_hp, "no damage until the stone lands");
}

#[test]
fn boulder_splash_hurts_the_firing_players_own_unit() {
    let mut world = World::new(10);
    let engine = spawn_unit(&mut world, "boulder_engine", P0, Pos::new(1500, 1500));
    // The allied levy sits 500 units from the palisade aim point (6500,3500):
    // inside the 1000 splash radius but outside the 250 primary tolerance.
    let ally = spawn_unit(&mut world, "levy", P0, Pos::new(7000, 3500));
    let target = spawn_building(&mut world, "palisade", P1, Tile { x: 6, y: 3 });
    let ally_hp = hp(&world, ally);
    let target_hp = hp(&world, target);
    let mut events = Vec::new();

    // The ally must stay put: it is a bystander, not a combatant.
    apply_command(
        &mut world,
        P0,
        &Command::SetStance {
            units: vec![ally],
            stance: Stance::NoAttack,
        },
        &mut events,
    );
    apply_command(
        &mut world,
        P0,
        &Command::Attack {
            units: vec![engine],
            target,
            queue: false,
        },
        &mut events,
    );

    let mut splash = 0;
    let mut resolved = false;
    for _ in 0..300 {
        events.clear();
        world.step(&[], &mut events);
        splash += dealt(&events, ally);
        if hit(&events, ProjectileKind::Boulder) {
            resolved = true;
            break;
        }
    }
    assert!(resolved, "boulder projectile never resolved");
    assert_eq!(splash, 19, "ally takes half of the boulder's 38 damage");
    assert_eq!(hp(&world, ally), ally_hp - 19);
    assert_eq!(hp(&world, target), target_hp - 38);
}

#[test]
fn bolt_pierce_hits_two_units_in_a_line() {
    let mut world = World::new(11);
    let thrower = spawn_unit(&mut world, "bolt_thrower", P0, Pos::new(1500, 1500));
    // Both levies lie on the horizontal line from the thrower to the front one.
    let behind = spawn_unit(&mut world, "levy", P1, Pos::new(3500, 1500));
    let front = spawn_unit(&mut world, "levy", P1, Pos::new(5500, 1500));
    let behind_hp = hp(&world, behind);
    let front_hp = hp(&world, front);
    let mut events = Vec::new();

    // No auto-acquisition or movement: both targets stay on the line.
    apply_command(
        &mut world,
        P1,
        &Command::SetStance {
            units: vec![behind, front],
            stance: Stance::NoAttack,
        },
        &mut events,
    );
    apply_command(
        &mut world,
        P0,
        &Command::Attack {
            units: vec![thrower],
            target: front,
            queue: false,
        },
        &mut events,
    );

    let mut resolved = false;
    for _ in 0..200 {
        events.clear();
        world.step(&[], &mut events);
        if hit(&events, ProjectileKind::Bolt) {
            resolved = true;
            break;
        }
    }
    assert!(resolved, "bolt projectile never resolved");
    assert_eq!(dealt(&events, front), 12, "front levy is the primary hit");
    assert_eq!(dealt(&events, behind), 12, "behind levy is pierced");
    assert_eq!(hp(&world, front), front_hp - 12);
    assert_eq!(hp(&world, behind), behind_hp - 12);
}
