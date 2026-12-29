//! Chaplain healing, conversion and relic integration tests (task 14.1).

use hf_core::{EntityId, PlayerId, Pos, Resource, Tile};
use hf_data::Def;
use hf_sim::{Command, SimEvent, Stance, UnitState, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit def");
    world.spawn_unit(def, owner, pos).expect("unit spawn")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building def");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawn")
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("live entity")
        .unit
        .as_ref()
        .expect("unit state")
}

fn unit_mut(world: &mut World, id: EntityId) -> &mut UnitState {
    world
        .entities
        .get_mut(id)
        .expect("live entity")
        .unit
        .as_mut()
        .expect("unit state")
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("live entity").hp
}

fn set_hp(world: &mut World, id: EntityId, value: i32) {
    world.entities.get_mut(id).expect("live entity").hp = value;
}

fn owner(world: &World, id: EntityId) -> PlayerId {
    world.entities.get(id).expect("live entity").owner
}

fn no_attack(world: &mut World, id: EntityId) {
    unit_mut(world, id).stance = Stance::NoAttack;
}

fn give_tech(world: &mut World, player_id: PlayerId, key: &str) {
    let tech = world.data.tech_key(key).expect("tech key");
    world
        .players
        .get_mut(player_id.index())
        .expect("player")
        .techs
        .push(tech);
}

fn attack(units: Vec<EntityId>, target: EntityId) -> (PlayerId, Command) {
    (
        P0,
        Command::Attack {
            units,
            target,
            queue: false,
        },
    )
}

fn step(world: &mut World, cmds: &[(PlayerId, Command)]) -> Vec<SimEvent> {
    let mut events = Vec::new();
    world.step(cmds, &mut events);
    events
}

fn has_converted(events: &[SimEvent], target: EntityId, by: EntityId) -> bool {
    events.contains(&SimEvent::Converted { target, by })
}

fn no_converted(events: &[SimEvent]) -> bool {
    !events
        .iter()
        .any(|event| matches!(event, SimEvent::Converted { .. }))
}

#[test]
fn heal_is_one_hp_per_ten_ticks_capped_and_ignores_far_units() {
    let mut world = World::new(14101);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let friend = spawn(&mut world, "levy", P0, Pos::new(7000, 5000));
    let far = spawn(&mut world, "levy", P0, Pos::new(9001, 5000));
    set_hp(&mut world, friend, 43);
    set_hp(&mut world, far, 10);
    for _ in 0..9 {
        step(&mut world, &[]);
    }
    assert_eq!(hp(&world, friend), 43);
    step(&mut world, &[]);
    assert_eq!(hp(&world, friend), 44, "1 HP after 10 ticks");
    for _ in 0..9 {
        step(&mut world, &[]);
    }
    assert_eq!(hp(&world, friend), 44);
    step(&mut world, &[]);
    assert_eq!(hp(&world, friend), 45, "stops at max HP");
    assert_eq!(unit(&world, chaplain).heal_target, Some(friend));
    for _ in 0..20 {
        step(&mut world, &[]);
    }
    assert_eq!(hp(&world, friend), 45);
    assert_eq!(hp(&world, far), 10, "friend beyond 4 tiles is ignored");
    assert_eq!(unit(&world, chaplain).heal_target, None);
    assert_eq!(unit(&world, chaplain).heal_acc, 0);
}

#[test]
fn heal_targets_lowest_hp_ratio_then_lowest_entity_id() {
    let mut world = World::new(14102);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let settler = spawn(&mut world, "settler", P0, Pos::new(5500, 5000));
    let levy = spawn(&mut world, "levy", P0, Pos::new(8000, 5000));
    set_hp(&mut world, settler, 16); // 16/30 = 0.533
    set_hp(&mut world, levy, 18); // 18/45 = 0.400, lower ratio though farther
    for _ in 0..10 {
        step(&mut world, &[]);
    }
    assert_eq!(hp(&world, levy), 19, "ratio beats raw HP and distance");
    assert_eq!(hp(&world, settler), 16);

    set_hp(&mut world, settler, 30);
    set_hp(&mut world, levy, 45);
    let first = spawn(&mut world, "levy", P0, Pos::new(8000, 5000));
    let second = spawn(&mut world, "levy", P0, Pos::new(5500, 5500));
    set_hp(&mut world, first, 20);
    set_hp(&mut world, second, 20);
    assert!(first < second);
    for _ in 0..10 {
        step(&mut world, &[]);
    }
    assert_eq!(hp(&world, first), 21, "equal ratios tie-break on EntityId");
    assert_eq!(hp(&world, second), 20);
    assert_eq!(unit(&world, chaplain).heal_target, Some(first));
}

#[test]
fn conversion_rolls_duration_completes_and_sets_cooldown() {
    let mut world = World::new(14104);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let target = spawn(&mut world, "levy", P1, Pos::new(9000, 5000));
    no_attack(&mut world, target);
    let first = step(&mut world, &[attack(vec![chaplain], target)]);
    assert!(no_converted(&first));
    let ticks = unit(&world, chaplain).convert_progress;
    assert!((80..=200).contains(&ticks), "rolled ticks {ticks}");
    assert_eq!(owner(&world, target), P1);
    let mut seen = false;
    let mut extra = 0u32;
    while extra < 300 {
        let events = step(&mut world, &[]);
        extra += 1;
        if has_converted(&events, target, chaplain) {
            seen = true;
            break;
        }
    }
    assert!(seen, "Converted event emitted");
    assert_eq!(extra, ticks, "completes after exactly ticks further ticks");
    assert_eq!(owner(&world, target), P0);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);
}

#[test]
fn conversion_resets_when_target_leaves_range_without_cooldown() {
    let mut world = World::new(14105);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let target = spawn(&mut world, "levy", P1, Pos::new(9000, 5000));
    no_attack(&mut world, target);
    step(&mut world, &[attack(vec![chaplain], target)]);
    assert!(unit(&world, chaplain).convert_progress > 0);
    world.entities.get_mut(target).expect("target").pos = Pos::new(14001, 5000);
    let events = step(&mut world, &[]);
    assert!(no_converted(&events));
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(
        unit(&world, chaplain).faith_cd,
        0,
        "reset does not consume faith"
    );
    assert_eq!(owner(&world, target), P1);
    world.entities.get_mut(target).expect("target").pos = Pos::new(9000, 5000);
    step(&mut world, &[]);
    assert!(unit(&world, chaplain).convert_progress > 0);
}

#[test]
fn faith_cooldown_blocks_next_conversion_until_zero() {
    let mut world = World::new(14106);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let first = spawn(&mut world, "levy", P1, Pos::new(9000, 5000));
    no_attack(&mut world, first);
    step(&mut world, &[attack(vec![chaplain], first)]);
    let mut converted = false;
    for _ in 0..300 {
        if has_converted(&step(&mut world, &[]), first, chaplain) {
            converted = true;
            break;
        }
    }
    assert!(converted);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);

    let second = spawn(&mut world, "levy", P1, Pos::new(5000, 8000));
    no_attack(&mut world, second);
    step(&mut world, &[attack(vec![chaplain], second)]);
    assert_eq!(unit(&world, chaplain).faith_cd, 1199);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    for _ in 0..1198 {
        step(&mut world, &[]);
    }
    assert_eq!(unit(&world, chaplain).faith_cd, 1);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(owner(&world, second), P1);
    step(&mut world, &[]);
    assert_eq!(unit(&world, chaplain).faith_cd, 0);
    assert!(unit(&world, chaplain).convert_progress > 0);
}

#[test]
fn siege_units_are_immune_without_siege_conversion() {
    let mut world = World::new(14107);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let ram = spawn(&mut world, "ram", P1, Pos::new(8000, 5000));
    no_attack(&mut world, ram);
    let events = step(&mut world, &[attack(vec![chaplain], ram)]);
    assert!(no_converted(&events));
    assert_eq!(owner(&world, ram), P1);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);

    give_tech(&mut world, P0, "siege_conversion");
    unit_mut(&mut world, chaplain).faith_cd = 0;
    let events = step(&mut world, &[]);
    assert!(no_converted(&events));
    assert!(unit(&world, chaplain).convert_progress > 0);
    let mut seen = false;
    for _ in 0..300 {
        if has_converted(&step(&mut world, &[]), ram, chaplain) {
            seen = true;
            break;
        }
    }
    assert!(seen);
    assert_eq!(owner(&world, ram), P0);
}

#[test]
fn buildings_are_immune_without_building_conversion_and_transfer_relics() {
    let mut world = World::new(14108);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let abbey = spawn_building(&mut world, "abbey", P1, Tile { x: 6, y: 5 });
    world
        .entities
        .get_mut(abbey)
        .expect("abbey")
        .building
        .as_mut()
        .expect("building state")
        .relics = 2;
    world.players[P1.index()].relics = 2;
    let events = step(&mut world, &[attack(vec![chaplain], abbey)]);
    assert!(no_converted(&events));
    assert_eq!(owner(&world, abbey), P1);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);

    give_tech(&mut world, P0, "building_conversion");
    unit_mut(&mut world, chaplain).faith_cd = 0;
    step(&mut world, &[]);
    assert!(unit(&world, chaplain).convert_progress > 0);
    let mut seen = false;
    for _ in 0..300 {
        if has_converted(&step(&mut world, &[]), abbey, chaplain) {
            seen = true;
            break;
        }
    }
    assert!(seen);
    assert_eq!(owner(&world, abbey), P0);
    assert_eq!(world.players[P0.index()].relics, 2);
    assert_eq!(world.players[P1.index()].relics, 0);
}

#[test]
fn monarch_units_are_always_immune() {
    let mut world = World::new(14109);
    for def in &mut world.data.defs {
        if let Def::Unit(unit) = def
            && unit.key == "levy"
        {
            unit.tags.push("monarch".to_owned());
        }
    }
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let monarch = spawn(&mut world, "levy", P1, Pos::new(8000, 5000));
    no_attack(&mut world, monarch);
    give_tech(&mut world, P0, "siege_conversion");
    give_tech(&mut world, P0, "building_conversion");
    let events = step(&mut world, &[attack(vec![chaplain], monarch)]);
    assert!(no_converted(&events));
    assert_eq!(owner(&world, monarch), P1);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);
}

#[test]
fn steadfast_heart_resists_without_rolling_and_consumes_cooldown() {
    let mut world = World::new(14110);
    let chaplain = spawn(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let target = spawn(&mut world, "levy", P1, Pos::new(8000, 5000));
    no_attack(&mut world, target);
    give_tech(&mut world, P1, "steadfast_heart");
    let rng_before = world.rng.clone();
    let events = step(&mut world, &[attack(vec![chaplain], target)]);
    assert!(no_converted(&events));
    assert_eq!(world.rng, rng_before, "failed attempt must not roll RNG");
    assert_eq!(owner(&world, target), P1);
    assert_eq!(unit(&world, chaplain).convert_progress, 0);
    assert_eq!(unit(&world, chaplain).faith_cd, 1200);
}

#[test]
fn chaplain_picks_up_relic_deposits_in_abbey_and_abbey_earns_gold() {
    let mut world = World::new(14111);
    for (x, y) in [(2u16, 2u16), (3, 2), (4, 2), (5, 2)] {
        assert!(world.spawn_relic(Tile { x, y }).is_some());
    }
    let relic = world
        .spawn_relic(Tile { x: 6, y: 2 })
        .expect("relic spawns");
    let chaplain = spawn(
        &mut world,
        "chaplain",
        P0,
        Pos::tile_center(Tile { x: 8, y: 2 }),
    );
    spawn_building(&mut world, "abbey", P0, Tile { x: 10, y: 2 });
    let gather = Command::Gather {
        units: vec![chaplain],
        target: relic,
        queue: false,
    };
    step(&mut world, &[(P0, gather)]);
    for _ in 0..100 {
        if world.entities.get(relic).is_none() {
            break;
        }
        step(&mut world, &[]);
    }
    assert!(world.entities.get(relic).is_none());
    assert!(unit(&world, chaplain).carrying_relic);
    let mv = Command::Move {
        units: vec![chaplain],
        to: Pos::tile_center(Tile { x: 9, y: 2 }),
        queue: false,
    };
    step(&mut world, &[(P0, mv)]);
    let gold_index = Resource::Gold.index();
    let mut deposited = false;
    for _ in 0..400 {
        let before = world.players[P0.index()].resources[gold_index];
        step(&mut world, &[]);
        let after = world.players[P0.index()].resources[gold_index];
        if world.players[P0.index()].relics == 1 {
            assert_eq!(after, before + 25, "deposit tick pays +25 gold");
            deposited = true;
            break;
        }
        assert_eq!(after, before, "no relic income before deposit");
    }
    assert!(deposited);
    assert!(!unit(&world, chaplain).carrying_relic);
    for _ in 0..2 {
        let before = world.players[P0.index()].resources[gold_index];
        step(&mut world, &[]);
        let after = world.players[P0.index()].resources[gold_index];
        assert_eq!(after, before + 25);
    }
}
