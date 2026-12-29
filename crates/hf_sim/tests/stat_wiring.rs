//! Integration tests for technology stat wiring through the systems and for
//! the tech gates on training and building (phase 09, tasks 8.1/8.2).

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_data::{Cost, Def, Effect, Op, Stat, TechDef, TechKind};
use hf_sim::{BuildingState, Command, Order, Resource, Stance, World, apply_command};

const OWNER: PlayerId = PlayerId(0);
const RICH: i64 = 50_000_000;

fn fund(world: &mut World) {
    world.players[0].resources = [RICH; 4];
}

/// Pushes a synthetic global technology (empty tags) into the world and marks
/// it researched for player 0.
fn inject_tech(world: &mut World, key: &str, effects: Vec<Effect>) -> DefId {
    let id = DefId(u16::try_from(world.data.defs.len()).expect("def index fits"));
    let building = world.data.building_key("hall").expect("hall definition");
    world.data.defs.push(Def::Tech(TechDef {
        def_id: id,
        key: key.to_owned(),
        name: key.to_owned(),
        era: 1,
        building,
        cost: Cost::default(),
        research_ticks: 1,
        requires: Vec::new(),
        kind: TechKind::Normal,
        effects,
        requires_any: Vec::new(),
        requires_any_n: 0,
        requires_any_alt: Vec::new(),
        requires_any_alt_n: 0,
    }));
    world.players[0].techs.push(id);
    world.players[0].techs.sort_unstable();
    id
}

fn effect(stat: Stat, op: Op, value: i32) -> Effect {
    Effect {
        stat,
        op,
        value,
        tags: Vec::new(),
        era: 0,
        res: String::new(),
    }
}

fn building_state(world: &World, id: EntityId) -> BuildingState {
    world
        .entities
        .get(id)
        .expect("building alive")
        .building
        .clone()
        .expect("building state")
}

/// Spawns a hall and a settler, funds the player and starts a barracks site at
/// (10, 10) with the settler working it. Returns the site.
fn barracks_site(world: &mut World) -> EntityId {
    fund(world);
    let hall = world.data.building_key("hall").expect("hall definition");
    world
        .spawn_building(hall, OWNER, Tile { x: 2, y: 2 })
        .expect("hall spawns");
    let settler_def = world.data.unit_key("settler").expect("settler definition");
    let settler = world
        .spawn_unit(settler_def, OWNER, Pos::tile_center(Tile { x: 9, y: 10 }))
        .expect("settler spawns");
    let barracks = world
        .data
        .building_key("barracks")
        .expect("barracks definition");
    let mut events = Vec::new();
    world.step(
        &[(
            OWNER,
            Command::Build {
                units: vec![settler],
                def: barracks,
                tile: Tile { x: 10, y: 10 },
                queue: false,
            },
        )],
        &mut events,
    );
    world
        .entities
        .iter()
        .find(|entity| entity.def == barracks && entity.building.is_some())
        .map(|entity| entity.id)
        .expect("barracks site spawned")
}

#[test]
fn build_permille_doubles_construction_progress() {
    let mut base = World::new(1);
    let base_site = barracks_site(&mut base);
    {
        let state = base
            .entities
            .get_mut(base_site)
            .and_then(|entity| entity.building.as_mut())
            .expect("site state");
        state.build_ticks_left = 100;
        state.build_acc = 0;
    }
    let mut events = Vec::new();
    base.step(&[], &mut events);
    assert_eq!(building_state(&base, base_site).build_ticks_left, 99);

    let mut fast = World::new(1);
    let fast_site = barracks_site(&mut fast);
    inject_tech(
        &mut fast,
        "test_build_speed",
        vec![effect(Stat::BuildPermille, Op::MulPermille, 2000)],
    );
    {
        let state = fast
            .entities
            .get_mut(fast_site)
            .and_then(|entity| entity.building.as_mut())
            .expect("site state");
        state.build_ticks_left = 100;
        state.build_acc = 0;
    }
    fast.step(&[], &mut events);
    assert_eq!(
        building_state(&fast, fast_site).build_ticks_left,
        98,
        "2000 permille doubles the accumulator"
    );
}

#[test]
fn three_builders_use_the_builder_permille_for_every_builder() {
    let mut world = World::new(2);
    let site = barracks_site(&mut world);
    inject_tech(
        &mut world,
        "test_build_speed",
        vec![effect(Stat::BuildPermille, Op::MulPermille, 2000)],
    );
    let settler_def = world.data.unit_key("settler").expect("settler definition");
    let mut extra = Vec::new();
    for (x, y) in [(10u16, 10u16), (11, 10)] {
        let id = world
            .spawn_unit(settler_def, OWNER, Pos::tile_center(Tile { x, y }))
            .expect("settler spawns");
        let unit = world
            .entities
            .get_mut(id)
            .and_then(|entity| entity.unit.as_mut())
            .expect("unit state");
        unit.order = Order::Build { site };
        unit.dest = Pos::tile_center(Tile { x, y });
        unit.moving = false;
        extra.push(id);
    }
    {
        let state = world
            .entities
            .get_mut(site)
            .and_then(|entity| entity.building.as_mut())
            .expect("site state");
        state.build_ticks_left = 100;
        state.build_acc = 0;
    }
    let mut events = Vec::new();
    world.step(&[], &mut events);
    // 200 + 2 * 70 = 340 accumulator units => 3 whole build ticks.
    assert_eq!(building_state(&world, site).build_ticks_left, 97);
    assert_eq!(building_state(&world, site).build_acc, 40);
    assert_eq!(extra.len(), 2);
}

#[test]
fn completed_building_uses_building_hp_max() {
    let mut world = World::new(3);
    let site = barracks_site(&mut world);
    inject_tech(
        &mut world,
        "test_building_hp",
        vec![effect(Stat::BuildingHpPermille, Op::MulPermille, 1200)],
    );
    {
        let state = world
            .entities
            .get_mut(site)
            .and_then(|entity| entity.building.as_mut())
            .expect("site state");
        state.build_ticks_left = 1;
        state.build_acc = 0;
    }
    let mut events = Vec::new();
    world.step(&[], &mut events);
    let barracks = world
        .data
        .building_key("barracks")
        .expect("barracks definition");
    let barracks_def = world.data.building(barracks).expect("barracks def").clone();
    let expected = world.building_hp_max(OWNER, &barracks_def);
    assert_eq!(expected, barracks_def.hp * 1200 / 1000);
    assert_eq!(world.entities.get(site).expect("site alive").hp, expected);
}

#[test]
fn train_permille_scales_the_queued_unit_ticks() {
    let mut world = World::new(4);
    let hall_def = world.data.building_key("hall").expect("hall definition");
    let hall = world
        .spawn_building(hall_def, OWNER, Tile { x: 10, y: 10 })
        .expect("hall spawns");
    fund(&mut world);
    let settler_def = world.data.unit_key("settler").expect("settler definition");
    let base_ticks = world
        .data
        .unit(settler_def)
        .expect("settler definition")
        .train_ticks;
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        OWNER,
        &Command::Train {
            building: hall,
            def: settler_def,
            count: 1,
        },
        &mut events,
    ));
    assert_eq!(building_state(&world, hall).queue[0].ticks_left, base_ticks);

    let mut fast = World::new(4);
    let hall = fast
        .spawn_building(hall_def, OWNER, Tile { x: 10, y: 10 })
        .expect("hall spawns");
    fund(&mut fast);
    inject_tech(
        &mut fast,
        "test_train_speed",
        vec![effect(Stat::TrainPermille, Op::MulPermille, 500)],
    );
    let mut events = Vec::new();
    assert!(apply_command(
        &mut fast,
        OWNER,
        &Command::Train {
            building: hall,
            def: settler_def,
            count: 1,
        },
        &mut events,
    ));
    assert_eq!(
        building_state(&fast, hall).queue[0].ticks_left,
        (base_ticks * 500 / 1000).max(1)
    );
}

#[test]
fn black_powder_gates_gunner_and_bombard_training() {
    let mut world = World::new(5);
    fund(&mut world);
    let hall_def = world.data.building_key("hall").expect("hall definition");
    world
        .spawn_building(hall_def, OWNER, Tile { x: 2, y: 2 })
        .expect("hall spawns");
    let archery = world
        .data
        .building_key("archery_yard")
        .expect("archery yard definition");
    let archery_yard = world
        .spawn_building(archery, OWNER, Tile { x: 10, y: 10 })
        .expect("archery yard spawns");
    let engine = world
        .data
        .building_key("engine_works")
        .expect("engine works definition");
    let engine_works = world
        .spawn_building(engine, OWNER, Tile { x: 20, y: 10 })
        .expect("engine works spawns");
    world.players[0].era = 4;
    let gunner = world.data.unit_key("gunner").expect("gunner definition");
    let bombard = world.data.unit_key("bombard").expect("bombard definition");
    let black_powder = world
        .data
        .tech_key("black_powder")
        .expect("black powder tech");

    let train = |world: &mut World, building, def| {
        let mut events = Vec::new();
        apply_command(
            world,
            OWNER,
            &Command::Train {
                building,
                def,
                count: 1,
            },
            &mut events,
        )
    };
    assert!(!train(&mut world, archery_yard, gunner), "no black powder");
    assert!(!train(&mut world, engine_works, bombard), "no black powder");
    world.players[0].techs.push(black_powder);
    assert!(
        train(&mut world, archery_yard, gunner),
        "black powder owned"
    );
    assert!(
        train(&mut world, engine_works, bombard),
        "black powder owned"
    );
}

#[test]
fn tower_bombards_gates_the_bombard_tower() {
    let mut world = World::new(6);
    fund(&mut world);
    let hall_def = world.data.building_key("hall").expect("hall definition");
    world
        .spawn_building(hall_def, OWNER, Tile { x: 2, y: 2 })
        .expect("hall spawns");
    let settler_def = world.data.unit_key("settler").expect("settler definition");
    let settler = world
        .spawn_unit(settler_def, OWNER, Pos::tile_center(Tile { x: 9, y: 10 }))
        .expect("settler spawns");
    world.players[0].era = 4;
    let tower = world
        .data
        .building_key("bombard_tower")
        .expect("bombard tower definition");
    let build = |world: &mut World| {
        let mut events = Vec::new();
        apply_command(
            world,
            OWNER,
            &Command::Build {
                units: vec![settler],
                def: tower,
                tile: Tile { x: 20, y: 20 },
                queue: false,
            },
            &mut events,
        )
    };
    assert!(!build(&mut world), "tower bombards not researched");
    let tech = world
        .data
        .tech_key("tower_bombards")
        .expect("tower bombards tech");
    world.players[0].techs.push(tech);
    let before = world.players[0].resources[Resource::Gold.index()];
    assert!(build(&mut world), "tower bombards researched");
    assert!(world.players[0].resources[Resource::Gold.index()] < before);
}

#[test]
fn set_stance_changes_only_owned_units() {
    let mut world = World::new(7);
    let settler_def = world.data.unit_key("settler").expect("settler definition");
    let mine = world
        .spawn_unit(settler_def, OWNER, Pos::tile_center(Tile { x: 5, y: 5 }))
        .expect("own settler");
    let theirs = world
        .spawn_unit(
            settler_def,
            PlayerId(1),
            Pos::tile_center(Tile { x: 6, y: 5 }),
        )
        .expect("enemy settler");
    let mut events = Vec::new();
    assert!(apply_command(
        &mut world,
        OWNER,
        &Command::SetStance {
            units: vec![mine, theirs],
            stance: Stance::HoldGround,
        },
        &mut events,
    ));
    let stance = |world: &World, id| {
        world
            .entities
            .get(id)
            .and_then(|entity| entity.unit.as_ref())
            .map(|unit| unit.stance)
    };
    assert_eq!(stance(&world, mine), Some(Stance::HoldGround));
    assert_eq!(stance(&world, theirs), Some(Stance::Aggressive));
}
