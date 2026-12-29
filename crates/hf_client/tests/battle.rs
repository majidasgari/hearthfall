//! Headless checks for `--demo battle`: roster, map, AttackMove and summary.

use std::collections::BTreeMap;

use hf_client::app_battle::{BATTLE_MOVE, battle_attack_move, battle_setup, battle_summary};
use hf_core::{PlayerId, Pos, Tile};
use hf_sim::{Command, SimEvent, Terrain};

#[test]
fn battle_demo_spawns_the_scripted_rosters() {
    let setup = battle_setup();
    let session = &setup.session;
    let world = session.world();

    assert_eq!(session.local_player(), PlayerId(0));
    assert_eq!((world.map.width(), world.map.height()), (48, 48));
    assert_eq!(
        world.map.terrain(Tile { x: 24, y: 24 }),
        Some(Terrain::Dirt)
    );
    assert_eq!(
        world.map.terrain(Tile { x: 24, y: 20 }),
        Some(Terrain::Grass)
    );
    assert_eq!(BATTLE_MOVE, Pos::new(33_500, 24_500));

    let p0 = unit_counts(world, PlayerId(0));
    assert_eq!(p0.len(), 3);
    assert_eq!(p0.get("levy"), Some(&6));
    assert_eq!(p0.get("bowman"), Some(&4));
    assert_eq!(p0.get("knight"), Some(&1));
    assert_eq!(p0.values().sum::<usize>(), 11);

    let p1 = combatant_counts(world, PlayerId(1));
    assert_eq!(p1.len(), 3);
    assert_eq!(p1.get("levy"), Some(&5));
    assert_eq!(p1.get("bowman"), Some(&3));
    assert_eq!(p1.get("watchtower"), Some(&1));
    assert_eq!(p1.values().sum::<usize>(), 9);

    assert_eq!(setup.army.len(), 11);
    for id in &setup.army {
        let entity = world.entities.get(*id).expect("army id is alive");
        assert_eq!(entity.owner, PlayerId(0));
        assert!(world.data.unit(entity.def).is_some());
    }
    assert_eq!(setup.army.len(), p0.values().sum::<usize>());
    assert_eq!(world.tick, 0);
    assert_eq!(
        battle_attack_move(&setup.army),
        Command::AttackMove {
            units: setup.army.clone(),
            to: BATTLE_MOVE,
            queue: false,
        }
    );
}

#[test]
fn battle_demo_fights_and_summarizes() {
    let setup = battle_setup();
    let mut session = setup.session;
    let army = setup.army;
    session.submit(vec![battle_attack_move(&army)]);

    let mut events = Vec::new();
    let mut damage = 0i64;
    let mut projectiles = 0u32;
    for _ in 0..500 {
        session.step_tick(&mut events);
    }
    for event in &events {
        match event {
            SimEvent::Dealt { amount, .. } => damage += i64::from(*amount),
            SimEvent::ProjectileFired { .. } => projectiles += 1,
            _ => {}
        }
    }

    let world = session.world();
    let p0 = unit_counts(world, PlayerId(0)).values().sum::<usize>();
    let p1 = combatant_counts(world, PlayerId(1)).values().sum::<usize>();
    let summary = battle_summary(world, damage, projectiles);
    assert_eq!(
        summary,
        format!("demo battle: p0 {p0} p1 {p1} damage {damage} projectiles {projectiles}")
    );

    let (summary_p0, summary_p1) = parse_counts(&summary);
    assert_eq!(summary_p0, p0);
    assert_eq!(summary_p1, p1);
    assert!(p0 <= 11, "player 0 can only lose units: {p0}");
    assert!(p1 <= 9, "player 1 can only lose entities: {p1}");
    assert!(damage > 0, "the battle must deal damage: {summary}");
    assert!(
        projectiles > 0,
        "the bowmen must fire projectiles: {summary}"
    );
    assert!(
        p1 < 9 || p0 < 11,
        "at least one side must lose something: {summary}"
    );
}

/// Counts owned entities whose def is a unit, keyed by unit key.
fn unit_counts(world: &hf_sim::World, owner: PlayerId) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for entity in world.entities.iter().filter(|entity| entity.owner == owner) {
        if let Some(def) = world.data.unit(entity.def) {
            *counts.entry(def.key.as_str()).or_insert(0) += 1;
        }
    }
    counts
}

/// Counts owned entities whose def is a unit or a building, keyed by def key.
fn combatant_counts(world: &hf_sim::World, owner: PlayerId) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for entity in world.entities.iter().filter(|entity| entity.owner == owner) {
        if let Some(def) = world.data.unit(entity.def) {
            *counts.entry(def.key.as_str()).or_insert(0) += 1;
        } else if let Some(def) = world.data.building(entity.def) {
            *counts.entry(def.key.as_str()).or_insert(0) += 1;
        }
    }
    counts
}

/// Extracts the `p0` and `p1` numbers from a battle summary line.
fn parse_counts(summary: &str) -> (usize, usize) {
    let mut tokens = summary.split_whitespace();
    assert_eq!(tokens.next(), Some("demo"));
    assert_eq!(tokens.next(), Some("battle:"));
    assert_eq!(tokens.next(), Some("p0"));
    let p0 = tokens
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .expect("p0 count");
    assert_eq!(tokens.next(), Some("p1"));
    let p1 = tokens
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .expect("p1 count");
    (p0, p1)
}
