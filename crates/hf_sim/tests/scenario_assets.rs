use std::path::Path;

use hf_data::load_default;
use hf_data::scenario::{ScenarioEffect, ScenarioObject, load_scenario_file};
use hf_sim::scenario::build_world;
use hf_sim::systems::trigger::{Condition, Effect};
use hf_sim::{GameState, Order, PlayerId, Pos, Tile};

#[test]
fn every_asset_scenario_builds_and_smoke_runs() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenarios");
    assert!(
        dir.is_dir(),
        "scenarios directory {} does not exist",
        dir.display()
    );
    let required = [
        "tutorial.toml",
        "m1_first_hearth.toml",
        "m2_embers_at_dusk.toml",
        "m3_relic_road.toml",
        "m4_saltwind_crossing.toml",
        "m5_the_last_keep.toml",
    ];
    for name in required {
        let path = dir.join(name);
        assert!(
            path.is_file(),
            "required scenario file {} does not exist as a regular file",
            path.display()
        );
    }
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read scenarios dir")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"))
        .collect();
    files.sort();

    let data = load_default().expect("default data loads");
    for path in files {
        let scenario = load_scenario_file(&path, &data)
            .unwrap_or_else(|error| panic!("{} failed to load: {error}", path.display()));
        let mut world = build_world(&data, &scenario);
        assert!(
            scenario.trigger.len() >= 2,
            "{} has fewer than 2 triggers",
            path.display()
        );
        assert!(
            scenario
                .trigger
                .iter()
                .any(|trigger| trigger.effect.iter().any(|effect| matches!(
                    effect,
                    ScenarioEffect::Win { .. } | ScenarioEffect::Lose { .. }
                ))),
            "{} has no win/lose effect",
            path.display()
        );
        let mut events = Vec::new();
        for _ in 0..200 {
            world.step(&[], &mut events);
        }
        assert!(
            matches!(world.state, GameState::Running),
            "{} ended during the 200-tick smoke run: {:?}",
            path.display(),
            world.state
        );
    }
}

#[test]
fn m5_win_requires_keep_destruction_or_completed_great_monument() {
    let data = load_default().expect("default data loads");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenarios/m5_the_last_keep.toml");
    let scenario = load_scenario_file(&path, &data).expect("m5 loads");
    let mut world = build_world(&data, &scenario);
    let keep = data.building_key("keep").expect("keep def");
    let monument = data
        .building_key("great_monument")
        .expect("great_monument def");

    assert!(
        !world.triggers.iter().any(|trigger| {
            trigger
                .conditions
                .iter()
                .any(|condition| matches!(condition, Condition::Timer { .. }))
                && trigger
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Win { .. }))
        }),
        "m5 must not have an unconditional timer win trigger"
    );
    assert!(world.triggers.iter().any(|trigger| {
        trigger
            .conditions
            .iter()
            .any(|condition| matches!(condition, Condition::ObjectDestroyed { def, player: Some(1) } if *def == keep))
            && trigger
                .effects
                .iter()
                .any(|effect| matches!(effect, Effect::Win { .. }))
    }));
    assert!(world.triggers.iter().any(|trigger| {
        trigger.conditions.iter().any(|condition| {
            matches!(
                condition,
                Condition::BuildingComplete { def, player: 0 } if *def == monument
            )
        }) && trigger
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Win { .. }))
    }));

    let mut events = Vec::new();
    for _ in 0..5 {
        world.step(&[], &mut events);
    }
    assert!(matches!(world.state, GameState::Running));

    let mut with_monument = scenario;
    with_monument.object.push(ScenarioObject {
        kind: "building".to_owned(),
        def: "great_monument".to_owned(),
        player: 0,
        tile: [30, 30],
    });
    let mut world = build_world(&data, &with_monument);
    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert!(
        matches!(world.state, GameState::Ended { winner: Some(player), .. } if player.0 == 0),
        "expected player 0 win, got {:?}",
        world.state
    );
}

fn place_unit(world: &mut hf_sim::World, id: hf_sim::EntityId, tile: Tile, carrying_relic: bool) {
    let pos = Pos::tile_center(tile);
    if let Some(entity) = world.entities.get_mut(id) {
        entity.pos = pos;
        if let Some(unit) = entity.unit.as_mut() {
            unit.order = Order::Idle;
            unit.dest = pos;
            unit.moving = false;
            unit.carrying_relic = carrying_relic;
            unit.path.clear();
        }
    }
}

#[test]
fn m3_win_requires_three_units_in_abbey_and_a_delivered_relic() {
    let data = load_default().expect("default data loads");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenarios/m3_relic_road.toml");
    let scenario = load_scenario_file(&path, &data).expect("m3 loads");
    let mut world = build_world(&data, &scenario);
    let p0 = PlayerId(0);

    assert!(world.triggers.iter().any(|trigger| {
        trigger.conditions.iter().any(|condition| {
            matches!(
                condition,
                Condition::Relics {
                    player: 0,
                    count: 1
                }
            )
        })
    }));

    let footman = data.unit_key("footman").expect("footman def");
    let footmen: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.owner == p0 && e.def == footman && e.unit.is_some())
        .map(|e| e.id)
        .collect();
    assert!(footmen.len() >= 3, "m3 starts with three footmen");
    let spots = [
        Tile { x: 45, y: 47 },
        Tile { x: 47, y: 45 },
        Tile { x: 47, y: 49 },
    ];
    for (id, tile) in footmen.iter().zip(spots) {
        place_unit(&mut world, *id, tile, false);
    }
    assert_eq!(world.players[0].relics, 0);

    let mut events = Vec::new();
    for _ in 0..20 {
        world.step(&[], &mut events);
    }
    assert!(
        matches!(world.state, GameState::Running),
        "three units in the abbey area without the relic must not win: {:?}",
        world.state
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, hf_sim::SimEvent::Victory { .. })),
        "no victory event without a delivered relic"
    );

    let chaplain = data.unit_key("chaplain").expect("chaplain def");
    let chaplain_id = world
        .entities
        .iter()
        .find(|e| e.owner == p0 && e.def == chaplain && e.unit.is_some())
        .map(|e| e.id)
        .expect("m3 starts with a chaplain");
    let relic_id = world
        .entities
        .iter()
        .find(|e| e.resource.is_some() && world.data.node(e.def).is_some_and(|n| n.key == "relic"))
        .map(|e| e.id)
        .expect("m3 has a relic");
    world.entities.remove(relic_id);
    place_unit(&mut world, chaplain_id, Tile { x: 45, y: 46 }, true);
    for _ in 0..3 {
        world.step(&[], &mut events);
    }
    assert!(world.players[0].relics >= 1, "chaplain delivers the relic");
    assert!(
        matches!(world.state, GameState::Ended { winner: Some(player), .. } if player == p0),
        "expected player 0 win after relic delivery, got {:?}",
        world.state
    );
}
