//! Integration tests for technology research, effects and era advancement.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_data::{Stat, TechKind};
use hf_sim::{BuildingState, Command, SimEvent, World, apply_command};

const OWNER: PlayerId = PlayerId(0);
const RICH: i64 = 100_000_000;

fn rich_world(seed: u64) -> World {
    let mut world = World::new(seed);
    world.players[0].resources = [RICH; 4];
    world
}

fn tech_id(world: &World, key: &str) -> DefId {
    world.data.tech_key(key).expect("tech key")
}

fn spawn(world: &mut World, key: &str, owner: PlayerId, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key(key).expect("building key");
    world
        .spawn_building(def, owner, Tile { x, y })
        .expect("spawn")
}

fn spawn_unit(world: &mut World, key: &str, x: u16, y: u16) -> EntityId {
    let def = world.data.unit_key(key).expect("unit key");
    world
        .spawn_unit(def, OWNER, Pos::tile_center(Tile { x, y }))
        .expect("spawn")
}

fn stat_of(world: &World, key: &str, stat: Stat) -> i32 {
    let def = world.data.unit_key(key).expect("unit key");
    let unit = world.data.unit(def).expect("unit def");
    world.unit_stat(OWNER, unit, stat)
}

fn state(world: &World, b: EntityId) -> &BuildingState {
    let entity = world.entities.get(b).expect("building");
    entity.building.as_ref().expect("state")
}

fn state_mut(world: &mut World, b: EntityId) -> &mut BuildingState {
    let entity = world.entities.get_mut(b).expect("building");
    entity.building.as_mut().expect("state")
}

fn unit_pos(world: &World, unit: EntityId) -> Pos {
    world.entities.get(unit).expect("unit").pos
}

fn unit_hp(world: &World, unit: EntityId) -> i32 {
    world.entities.get(unit).expect("unit").hp
}

fn research_left(world: &World, building: EntityId) -> Option<(DefId, u32)> {
    world.entities.get(building)?.building.as_ref()?.research
}

fn research_done(events: &[SimEvent]) -> Vec<(PlayerId, DefId)> {
    events
        .iter()
        .filter_map(|event| match event {
            SimEvent::ResearchDone { player, def } => Some((*player, *def)),
            _ => None,
        })
        .collect()
}

fn research(world: &mut World, building: EntityId, key: &str) -> bool {
    let def = tech_id(world, key);
    apply_command(
        world,
        OWNER,
        &Command::Research { building, def },
        &mut Vec::new(),
    )
}

fn move_east(world: &mut World, unit: EntityId, dx: i32) {
    let pos = unit_pos(world, unit);
    let to = Pos::new(pos.x + dx, pos.y);
    let cmd = Command::Move {
        units: vec![unit],
        to,
        queue: false,
    };
    assert!(apply_command(world, OWNER, &cmd, &mut Vec::new()));
}

/// Runs a research command through `World::step` until it completes after
/// exactly `research_ticks` ticks.
fn run_research(world: &mut World, building: EntityId, key: &str) -> Vec<SimEvent> {
    let def = tech_id(world, key);
    let ticks = world.data.tech(def).expect("tech def").research_ticks;
    let mut events = Vec::new();
    let cmd = Command::Research { building, def };
    world.step(&[(OWNER, cmd)], &mut events);
    assert_eq!(
        research_left(world, building),
        Some((def, ticks - 1)),
        "{key} was rejected"
    );
    for _ in 1..ticks {
        assert!(
            research_left(world, building).is_some(),
            "{key} finished early"
        );
        world.step(&[], &mut events);
    }
    assert_eq!(
        research_left(world, building),
        None,
        "{key} did not finish in {ticks} ticks"
    );
    events
}

#[test]
fn research_shoulder_packs_raises_settler_carry_to_15() {
    let mut world = rich_world(1);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    spawn_unit(&mut world, "settler", 30, 30);
    assert_eq!(stat_of(&world, "settler", Stat::Carry), 10);
    assert_eq!(stat_of(&world, "levy", Stat::Carry), 10);

    let def = tech_id(&world, "shoulder_packs");
    let events = run_research(&mut world, hall, "shoulder_packs");
    assert_eq!(world.player(OWNER).expect("player").techs, vec![def]);
    assert_eq!(stat_of(&world, "settler", Stat::Carry), 15);
    assert_eq!(stat_of(&world, "levy", Stat::Carry), 10);
    assert_eq!(research_done(&events), vec![(OWNER, def)]);
    assert!(state(&world, hall).queue.is_empty());
}

#[test]
fn pull_carts_settler_walks_49_per_tick() {
    let mut world = rich_world(2);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let settler = spawn_unit(&mut world, "settler", 30, 30);
    let levy = spawn_unit(&mut world, "levy", 30, 40);
    run_research(&mut world, hall, "pull_carts");
    assert_eq!(stat_of(&world, "settler", Stat::SpeedPermille), 990);
    assert_eq!(stat_of(&world, "levy", Stat::SpeedPermille), 960);
    let settler_start = unit_pos(&world, settler);
    let levy_start = unit_pos(&world, levy);
    move_east(&mut world, settler, 5_000);
    move_east(&mut world, levy, 5_000);
    world.step(&[], &mut Vec::new());
    let settler_pos = unit_pos(&world, settler);
    let levy_pos = unit_pos(&world, levy);
    assert_eq!(settler_pos.x - settler_start.x, 49, "990 / 20 per tick");
    assert_eq!(settler_pos.y, settler_start.y);
    assert_eq!(levy_pos.x - levy_start.x, 48, "960 / 20 per tick");
    assert_eq!(levy_pos.y, levy_start.y);
}

#[test]
fn melee_attack_1_raises_levy_and_settler_attack() {
    let mut world = rich_world(3);
    world.players[0].era = 2;
    let forge = spawn(&mut world, "forge", OWNER, 15, 5);
    assert_eq!(stat_of(&world, "levy", Stat::Attack), 5);
    assert_eq!(stat_of(&world, "settler", Stat::Attack), 3);
    assert_eq!(stat_of(&world, "bowman", Stat::Attack), 4);
    let events = run_research(&mut world, forge, "melee_attack_1");
    assert_eq!(stat_of(&world, "levy", Stat::Attack), 6);
    assert_eq!(stat_of(&world, "settler", Stat::Attack), 4);
    // The effect has no tags, so every unit gains the point, archers included.
    assert_eq!(stat_of(&world, "bowman", Stat::Attack), 5);
    assert_eq!(
        research_done(&events),
        vec![(OWNER, tech_id(&world, "melee_attack_1"))]
    );
}

#[test]
fn era_2_needs_two_buildings_and_advances_era() {
    let mut world = rich_world(4);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let before = world.players[0].resources;
    assert!(!research(&mut world, hall, "era_2"), "no support buildings");
    assert!(!research(&mut world, hall, "era_3"), "era 3 before era 2");
    assert!(research_left(&world, hall).is_none());
    assert_eq!(world.players[0].resources, before);
    assert_eq!(world.players[0].era, 1);

    spawn(&mut world, "granary", OWNER, 15, 5);
    spawn(&mut world, "sawpit", OWNER, 20, 10);
    spawn(&mut world, "forge", OWNER, 25, 5);
    spawn(&mut world, "archery_yard", OWNER, 30, 10);
    assert!(!research(&mut world, hall, "era_3"), "era 3 needs era 2");
    assert_eq!(world.players[0].resources, before);

    let era2 = tech_id(&world, "era_2");
    let events = run_research(&mut world, hall, "era_2");
    assert_eq!(world.players[0].era, 2);
    assert!(
        world.players[0].techs.is_empty(),
        "era tech is not research"
    );
    assert_eq!(research_done(&events), vec![(OWNER, era2)]);
    assert_eq!(world.tick, 2000);
    assert_eq!(
        world.players[0].resources,
        [before[0] - 450_000, before[1], before[2], before[3]]
    );

    assert!(research(&mut world, hall, "era_3"), "era 2 unlocks era 3");
    assert_eq!(
        research_left(&world, hall).map(|(def, _)| def),
        Some(tech_id(&world, "era_3"))
    );
}

#[test]
fn active_research_blocks_a_second_one() {
    let mut world = rich_world(5);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let tech = tech_id(&world, "shoulder_packs");
    assert!(research(&mut world, hall, "shoulder_packs"));
    let started = research_left(&world, hall);
    assert_eq!(started.map(|(def, _)| def), Some(tech));
    let spent = world.players[0].resources;
    assert!(spent[0] < RICH, "the first research was paid for");
    assert!(
        !research(&mut world, hall, "pull_carts"),
        "one research at a time"
    );
    assert_eq!(world.players[0].resources, spent, "nothing deducted twice");
    assert_eq!(research_left(&world, hall), started);
}

#[test]
fn wrong_building_is_ignored() {
    let mut world = rich_world(6);
    world.players[0].era = 2;
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let granary = spawn(&mut world, "granary", OWNER, 15, 5);
    let forge = spawn(&mut world, "forge", OWNER, 25, 5);
    let foreign = spawn(&mut world, "hall", PlayerId(1), 35, 5);

    assert!(!research(&mut world, granary, "shoulder_packs"));
    assert!(!research(&mut world, hall, "melee_attack_1"));
    assert!(!research(&mut world, foreign, "shoulder_packs"));
    assert!(research_left(&world, hall).is_none());
    assert!(research_left(&world, granary).is_none());
    assert!(research_left(&world, forge).is_none());

    let settler = world.data.unit_key("settler").expect("settler");
    let train = Command::Train {
        building: hall,
        def: settler,
        count: 1,
    };
    assert!(apply_command(&mut world, OWNER, &train, &mut Vec::new()));
    assert!(
        !research(&mut world, hall, "shoulder_packs"),
        "training queue must be empty"
    );
    assert_eq!(state(&world, hall).queue.len(), 1);
    assert!(research_left(&world, hall).is_none());
}

#[test]
fn hp_effect_raises_existing_units() {
    let mut world = rich_world(7);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let full = spawn_unit(&mut world, "settler", 30, 30);
    let hurt = spawn_unit(&mut world, "settler", 32, 30);
    let levy = spawn_unit(&mut world, "levy", 34, 30);
    world.entities.get_mut(hurt).expect("settler").hp = 5;
    assert_eq!(unit_hp(&world, full), 30);
    assert_eq!(unit_hp(&world, levy), 45);

    run_research(&mut world, hall, "thick_cloaks");
    assert_eq!(stat_of(&world, "settler", Stat::Hp), 40);
    assert_eq!(stat_of(&world, "levy", Stat::Hp), 45);
    assert_eq!(unit_hp(&world, full), 40);
    assert_eq!(unit_hp(&world, hurt), 15);
    assert_eq!(unit_hp(&world, levy), 45);
}

#[test]
fn events_and_era_tech_never_enters_techs() {
    let mut world = rich_world(8);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    spawn(&mut world, "granary", OWNER, 15, 5);
    spawn(&mut world, "sawpit", OWNER, 20, 10);
    let era2 = tech_id(&world, "era_2");
    let pull = tech_id(&world, "pull_carts");
    let shoulder = tech_id(&world, "shoulder_packs");
    let mut events = run_research(&mut world, hall, "era_2");
    events.extend(run_research(&mut world, hall, "pull_carts"));
    events.extend(run_research(&mut world, hall, "shoulder_packs"));

    let techs = &world.players[0].techs;
    let mut expected = vec![pull, shoulder];
    expected.sort_unstable();
    assert_eq!(*techs, expected);
    assert!(!techs.contains(&era2));
    assert!(techs.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(techs.iter().all(|&id| {
        world
            .data
            .tech(id)
            .is_some_and(|tech| tech.kind == TechKind::Normal)
    }));
    assert_eq!(
        research_done(&events),
        vec![(OWNER, era2), (OWNER, pull), (OWNER, shoulder)]
    );
}

#[test]
fn research_determinism() {
    fn run(seed: u64) -> (Vec<u64>, World) {
        let mut world = rich_world(seed);
        let hall = spawn(&mut world, "hall", OWNER, 5, 5);
        spawn(&mut world, "granary", OWNER, 15, 5);
        spawn(&mut world, "sawpit", OWNER, 20, 10);
        let forge = spawn(&mut world, "forge", OWNER, 25, 5);
        let settler = spawn_unit(&mut world, "settler", 30, 30);
        let shoulder = tech_id(&world, "shoulder_packs");
        let melee = tech_id(&world, "melee_attack_1");
        let mut checksums = Vec::new();
        for tick in 0..2500 {
            match tick {
                0 => assert!(research(&mut world, hall, "era_2")),
                250 => move_east(&mut world, settler, 5_000),
                2000 => {
                    assert!(research(&mut world, hall, "shoulder_packs"));
                    assert!(research(&mut world, forge, "melee_attack_1"));
                }
                _ => {}
            }
            world.step(&[], &mut Vec::new());
            if (tick + 1) % 100 == 0 {
                checksums.push(world.checksum());
            }
        }
        assert_eq!(world.players[0].era, 2);
        assert_eq!(research_left(&world, hall), Some((shoulder, 100)));
        assert_eq!(research_left(&world, forge), Some((melee, 100)));
        (checksums, world)
    }
    let (first_checksums, first) = run(9);
    let (second_checksums, second) = run(9);
    assert_eq!(first_checksums, second_checksums);
    assert_eq!(first.checksum(), second.checksum());
}

#[test]
fn cancel_queue_slot_zero_refunds_research() {
    let mut world = rich_world(10);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let before = world.players[0].resources;
    assert!(research(&mut world, hall, "shoulder_packs"));
    assert!(research_left(&world, hall).is_some());
    assert!(world.players[0].resources[0] < before[0]);
    assert!(state(&world, hall).queue.is_empty());

    let cancel = Command::CancelQueue {
        building: hall,
        slot: 0,
    };
    assert!(apply_command(&mut world, OWNER, &cancel, &mut Vec::new()));
    assert!(research_left(&world, hall).is_none());
    assert_eq!(world.players[0].resources, before);
}

#[test]
fn research_needs_a_complete_affordable_building_and_own_issuer() {
    let mut world = rich_world(11);
    let hall = spawn(&mut world, "hall", OWNER, 5, 5);
    let def = tech_id(&world, "shoulder_packs");
    let cmd = Command::Research {
        building: hall,
        def,
    };
    assert!(!apply_command(
        &mut world,
        PlayerId(1),
        &cmd,
        &mut Vec::new()
    ));
    state_mut(&mut world, hall).build_ticks_left = 10;
    assert!(!research(&mut world, hall, "shoulder_packs"));
    state_mut(&mut world, hall).build_ticks_left = 0;
    world.players[0].resources = [0; 4];
    assert!(!research(&mut world, hall, "shoulder_packs"));
    assert!(research_left(&world, hall).is_none());
}
