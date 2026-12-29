//! Phase 10 combat integration tests: melee attacks, cooldowns, chase and death cleanup.

use hf_data::Def;
use hf_sim::systems::{combat, death};
use hf_sim::{
    Command, EntityId, Order, PlayerId, Pos, SimEvent, Stance, Tile, UnitState, World,
    apply_command,
};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .as_ref()
        .expect("unit state")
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
fn explicit_attack_kills_target_and_clears_attackers() {
    let mut world = World::new(4);
    let first = spawn(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let second = spawn(&mut world, "levy", P0, Tile { x: 6, y: 4 });
    let victim = spawn(&mut world, "levy", P1, Tile { x: 6, y: 5 });
    set_hp(&mut world, victim, 1);
    set_stance(&mut world, victim, Stance::NoAttack);
    let mut events = Vec::new();
    world.step(&[attack_order(vec![first, second], victim)], &mut events);

    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == victim))
    );
    assert!(world.entities.get(victim).is_none());
    for attacker in [first, second] {
        let state = unit(&world, attacker);
        assert_eq!(state.order, Order::Idle);
        assert_eq!(state.target, None);
        assert!(!state.moving);
    }
}

#[test]
fn attack_command_rejects_own_unknown_and_dead_targets() {
    let mut world = World::new(5);
    let levy = spawn(&mut world, "levy", P0, Tile { x: 3, y: 3 });
    let own = spawn(&mut world, "levy", P0, Tile { x: 4, y: 3 });
    let enemy = spawn(&mut world, "levy", P1, Tile { x: 5, y: 3 });
    let unknown = EntityId {
        index: 900,
        generation: 1,
    };
    let attempt = |world: &mut World, target: EntityId| {
        apply_command(
            world,
            P0,
            &Command::Attack {
                units: vec![levy],
                target,
                queue: false,
            },
            &mut Vec::new(),
        )
    };
    assert!(!attempt(&mut world, own));
    assert!(!attempt(&mut world, unknown));
    assert!(world.entities.remove(enemy).is_some());
    // A stale id for an entity that was removed is rejected like a missing one.
    assert!(!attempt(&mut world, enemy));
    let state = unit(&world, levy);
    assert_eq!(state.order, Order::Idle);
    assert_eq!(state.target, None);
}

#[test]
fn attack_order_on_missing_target_becomes_idle() {
    let mut world = World::new(6);
    let levy = spawn(&mut world, "levy", P0, Tile { x: 3, y: 3 });
    let missing = EntityId {
        index: 999,
        generation: 1,
    };
    {
        let state = unit_mut(&mut world, levy);
        state.order = Order::Attack { target: missing };
        state.target = Some(missing);
    }
    let origin = pos(&world, levy);
    let mut events = Vec::new();
    combat::run(&mut world, &mut events);

    let state = unit(&world, levy);
    assert_eq!(state.order, Order::Idle);
    assert_eq!(state.target, None);
    assert!(!state.moving);
    assert_eq!(state.dest, origin);
    assert!(events.is_empty());
}

#[test]
fn levy_attacks_every_forty_ticks() {
    let mut world = World::new(7);
    let attacker = spawn(&mut world, "levy", P0, Tile { x: 10, y: 10 });
    let defender = spawn(&mut world, "levy", P1, Tile { x: 11, y: 10 });
    set_hp(&mut world, defender, 100_000);
    set_stance(&mut world, defender, Stance::NoAttack);
    let mut hit_ticks = Vec::new();
    let mut events = Vec::new();
    for tick in 0..121u32 {
        events.clear();
        let commands: Vec<(PlayerId, Command)> = if tick == 0 {
            vec![attack_order(vec![attacker], defender)]
        } else {
            Vec::new()
        };
        world.step(&commands, &mut events);
        if events.iter().any(|event| {
            matches!(event, SimEvent::Attacked { target, by }
                if *target == defender && *by == attacker)
        }) {
            hit_ticks.push(tick);
        }
    }
    assert_eq!(hit_ticks, vec![0, 40, 80, 120]);
    assert!(hit_ticks.windows(2).all(|pair| pair[1] - pair[0] == 40));
    assert_eq!(hp(&world, defender), 100_000 - 4 * 5);
}

#[test]
fn zero_reload_melee_still_needs_one_tick_between_hits() {
    let mut world = World::new(8);
    let footman = world.data.unit_key("footman").expect("footman definition");
    match world.data.defs.get_mut(usize::from(footman.0)) {
        Some(Def::Unit(def)) => def.reload_ticks = 0,
        _ => panic!("footman is a unit definition"),
    }
    let attacker = spawn(&mut world, "footman", P0, Tile { x: 10, y: 10 });
    let defender = spawn(&mut world, "levy", P1, Tile { x: 11, y: 10 });
    set_hp(&mut world, defender, 1000);
    set_stance(&mut world, defender, Stance::NoAttack);
    let mut hit_ticks = Vec::new();
    let mut events = Vec::new();
    for tick in 0..3u32 {
        events.clear();
        let commands: Vec<(PlayerId, Command)> = if tick == 0 {
            vec![attack_order(vec![attacker], defender)]
        } else {
            Vec::new()
        };
        world.step(&commands, &mut events);
        if events.iter().any(|event| {
            matches!(event, SimEvent::Attacked { target, by }
                if *target == defender && *by == attacker)
        }) {
            hit_ticks.push(tick);
        }
    }
    assert_eq!(hit_ticks, vec![0, 1, 2]);
}

#[test]
fn aggressive_attack_order_chases_distant_target() {
    let mut world = World::new(10);
    let attacker = spawn(&mut world, "levy", P0, Tile { x: 5, y: 10 });
    let target = spawn(&mut world, "levy", P1, Tile { x: 15, y: 10 });
    set_stance(&mut world, target, Stance::NoAttack);
    let target_pos = pos(&world, target);
    let mut events = Vec::new();
    world.step(&[attack_order(vec![attacker], target)], &mut events);

    let state = unit(&world, attacker);
    assert_eq!(state.order, Order::Attack { target });
    assert_eq!(state.target, Some(target));
    assert!(state.moving);
    assert_eq!(state.dest, target_pos);
}

#[test]
fn hold_ground_attack_order_does_not_chase() {
    let mut world = World::new(11);
    let attacker = spawn(&mut world, "levy", P0, Tile { x: 5, y: 10 });
    let target = spawn(&mut world, "levy", P1, Tile { x: 15, y: 10 });
    set_stance(&mut world, attacker, Stance::HoldGround);
    set_stance(&mut world, target, Stance::NoAttack);
    let attacker_pos = pos(&world, attacker);
    let mut events = Vec::new();
    world.step(&[attack_order(vec![attacker], target)], &mut events);

    let state = unit(&world, attacker);
    assert_eq!(state.order, Order::Attack { target });
    assert!(!state.moving);
    assert_eq!(state.dest, attacker_pos);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::Attacked { .. } | SimEvent::Dealt { .. }))
    );
}

#[test]
fn death_removes_dead_entities_clears_links_and_keeps_carcasses() {
    let mut world = World::new(12);
    let dead = spawn(&mut world, "levy", P1, Tile { x: 3, y: 3 });
    set_hp(&mut world, dead, 0);

    // An elk carcass (animal node, animal flag cleared) must survive with hp 0.
    let carcass = world
        .data
        .node_key("elk")
        .and_then(|def| world.spawn_resource(def, Tile { x: 10, y: 10 }))
        .expect("elk spawns");
    {
        let entity = world.entities.get_mut(carcass).expect("elk is alive");
        entity.hp = 0;
        entity.resource.as_mut().expect("elk resource").animal = false;
    }

    // A field is a building carrying a non-animal resource node: it is removed.
    let field = world
        .data
        .building_key("field")
        .and_then(|def| world.spawn_building(def, P1, Tile { x: 12, y: 12 }))
        .expect("field spawns");
    set_hp(&mut world, field, 0);

    let watcher = spawn(&mut world, "levy", P0, Tile { x: 4, y: 3 });
    {
        let state = unit_mut(&mut world, watcher);
        state.order = Order::Attack { target: dead };
        state.target = Some(dead);
    }
    let idle_watcher = spawn(&mut world, "levy", P0, Tile { x: 4, y: 4 });
    unit_mut(&mut world, idle_watcher).target = Some(dead);

    let mut events = Vec::new();
    death::run(&mut world, &mut events);

    assert!(world.entities.get(dead).is_none());
    assert!(world.entities.get(field).is_none());
    assert!(world.entities.get(carcass).is_some());
    assert_eq!(
        events,
        vec![SimEvent::Died { id: dead }, SimEvent::Died { id: field }]
    );

    let state = unit(&world, watcher);
    assert_eq!(state.order, Order::Idle);
    assert_eq!(state.target, None);
    assert!(!state.moving);
    assert_eq!(state.dest, pos(&world, watcher));
    assert_eq!(unit(&world, idle_watcher).target, None);
}
