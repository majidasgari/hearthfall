//! Regression tests for concurrent research across several buildings.

use hf_core::{DefId, EntityId, PlayerId, Tile};
use hf_data::{Def, TechKind};
use hf_sim::{Command, SimEvent, World, apply_command};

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

fn spawn(world: &mut World, key: &str, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key(key).expect("building key");
    world
        .spawn_building(def, OWNER, Tile { x, y })
        .expect("spawn")
}

fn research_left(world: &World, building: EntityId) -> Option<(DefId, u32)> {
    world.entities.get(building)?.building.as_ref()?.research
}

fn set_research(world: &mut World, building: EntityId, def: DefId, ticks: u32) {
    let entity = world.entities.get_mut(building).expect("building");
    entity.building.as_mut().expect("state").research = Some((def, ticks));
}

fn start(world: &mut World, building: EntityId, def: DefId) -> bool {
    apply_command(
        world,
        OWNER,
        &Command::Research { building, def },
        &mut Vec::new(),
    )
}

fn finish(world: &mut World, ticks: u32) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        world.step(&[], &mut events);
    }
    events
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

#[test]
fn two_halls_cannot_start_era_2_twice() {
    let mut world = rich_world(1);
    let first = spawn(&mut world, "hall", 5, 5);
    let second = spawn(&mut world, "hall", 25, 5);
    spawn(&mut world, "granary", 15, 5);
    spawn(&mut world, "sawpit", 20, 10);
    let era2 = tech_id(&world, "era_2");
    let before = world.players[0].resources;

    assert!(start(&mut world, first, era2));
    assert!(!start(&mut world, second, era2), "second start refused");
    assert!(research_left(&world, second).is_none());
    assert_eq!(
        world.players[0].resources[0],
        before[0] - 450_000,
        "charged exactly once"
    );

    let events = finish(&mut world, 2000);
    assert_eq!(world.players[0].era, 2, "era advanced exactly once");
    assert_eq!(research_done(&events), vec![(OWNER, era2)]);
}

#[test]
fn two_halls_cannot_start_the_same_normal_tech_twice() {
    let mut world = rich_world(2);
    let first = spawn(&mut world, "hall", 5, 5);
    let second = spawn(&mut world, "hall", 25, 5);
    let shoulder = tech_id(&world, "shoulder_packs");
    let before = world.players[0].resources;

    assert!(start(&mut world, first, shoulder));
    assert!(!start(&mut world, second, shoulder), "second start refused");
    assert!(research_left(&world, second).is_none());
    assert_eq!(world.players[0].resources[0], before[0] - 100_000);

    let events = finish(&mut world, 600);
    assert_eq!(world.players[0].techs, vec![shoulder]);
    assert_eq!(research_done(&events), vec![(OWNER, shoulder)]);
}

#[test]
fn stale_era_completion_does_not_advance_again() {
    let mut world = rich_world(3);
    let first = spawn(&mut world, "hall", 5, 5);
    let second = spawn(&mut world, "hall", 25, 5);
    spawn(&mut world, "granary", 15, 5);
    spawn(&mut world, "sawpit", 20, 10);
    let era2 = tech_id(&world, "era_2");
    set_research(&mut world, first, era2, 1);
    set_research(&mut world, second, era2, 1);

    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(world.players[0].era, 2, "the stale second era is dropped");
    assert_eq!(research_done(&events), vec![(OWNER, era2)]);
    assert!(research_left(&world, first).is_none());
    assert!(research_left(&world, second).is_none());
}

#[test]
fn active_era_research_blocks_other_era_kind_techs() {
    let mut world = rich_world(4);
    let first = spawn(&mut world, "hall", 5, 5);
    let second = spawn(&mut world, "hall", 25, 5);
    spawn(&mut world, "granary", 15, 5);
    spawn(&mut world, "sawpit", 20, 10);
    let era2 = tech_id(&world, "era_2");
    let shoulder = tech_id(&world, "shoulder_packs");
    if let Some(Def::Tech(def)) = world.data.defs.get_mut(usize::from(shoulder.0)) {
        def.kind = TechKind::Era;
        def.era = 1;
        def.effects.clear();
    }

    assert!(start(&mut world, first, era2));
    assert!(
        !world.tech_available(OWNER, shoulder),
        "one era-kind research at a time"
    );
    assert!(!start(&mut world, second, shoulder));
}
