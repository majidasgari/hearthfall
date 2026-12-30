//! Integration tests for `Command::Cheat` and the ended-match command gate.

use hf_data::{Stat, TechKind};
use hf_sim::{Command, GameState, PlayerId, Pos, SimEvent, Tile, VictoryCondition, World};

const P0: PlayerId = PlayerId(0);

fn cheat(world: &mut World, code: u16) -> bool {
    hf_sim::apply_command(world, P0, &Command::Cheat { code }, &mut Vec::new())
}

#[test]
fn cheats_are_ignored_unless_enabled() {
    let mut world = World::new(21);
    let before = world.player(P0).expect("player").resources;
    for code in 1..=4 {
        assert!(!cheat(&mut world, code), "code {code} must be ignored");
    }
    assert_eq!(world.player(P0).expect("player").resources, before);
    assert!(world.is_running());
    assert!(world.player(P0).expect("player").techs.is_empty());
}

#[test]
fn cheat_codes_apply_when_enabled() {
    let mut world = World::new(22);
    world.settings.cheats = true;
    let before = world.player(P0).expect("player").resources;
    assert!(cheat(&mut world, 1));
    for (index, amount) in world
        .player(P0)
        .expect("player")
        .resources
        .iter()
        .enumerate()
    {
        assert_eq!(*amount, before[index] + 1_000_000);
    }

    assert!(cheat(&mut world, 2));
    let player = world.player(P0).expect("player");
    let len = usize::from(world.map.width()) * usize::from(world.map.height());
    assert_eq!(player.vision.len(), len);
    assert!(player.vision.iter().all(|&v| v == 2));

    assert!(cheat(&mut world, 3));
    let techs = world.player(P0).expect("player").techs.clone();
    assert!(!techs.is_empty());
    for &tech in &techs {
        let def = world.data.tech(tech).expect("tech def");
        assert_eq!(def.era, 1);
        assert_eq!(def.kind, hf_data::TechKind::Normal);
    }

    assert!(!cheat(&mut world, 99));
    assert!(cheat(&mut world, 4));
    assert_eq!(
        world.state,
        GameState::Ended {
            winner: Some(P0),
            condition: VictoryCondition::Conquest,
        }
    );
}

#[test]
fn cheat_three_grants_techs_with_hp_and_events() {
    let mut world = World::new(24);
    world.settings.cheats = true;
    let settler_def = world.data.unit_key("settler").expect("settler");
    let settler = world
        .spawn_unit(settler_def, P0, Pos::tile_center(Tile { x: 10, y: 10 }))
        .expect("spawn settler");
    assert_eq!(world.entities.get(settler).expect("settler").hp, 30);

    let thick = world.data.tech_key("thick_cloaks").expect("thick_cloaks");
    let thick_def = world.data.tech(thick).expect("tech def");
    assert_eq!(thick_def.era, 1);
    assert_eq!(thick_def.kind, TechKind::Normal);
    assert!(world.faction_allows_def(P0, thick));

    let expected: Vec<hf_sim::DefId> = world
        .data
        .techs()
        .filter(|tech| {
            tech.era == 1
                && tech.kind == TechKind::Normal
                && world.faction_allows_def(P0, tech.def_id)
        })
        .map(|tech| tech.def_id)
        .collect();
    assert!(expected.contains(&thick));

    let mut events = Vec::new();
    assert!(hf_sim::apply_command(
        &mut world,
        P0,
        &Command::Cheat { code: 3 },
        &mut events
    ));

    let techs = world.player(P0).expect("player").techs.clone();
    let mut sorted_expected = expected.clone();
    sorted_expected.sort_unstable();
    sorted_expected.dedup();
    assert_eq!(techs, sorted_expected);
    assert!(techs.contains(&thick));

    let unit_def = world.data.unit(settler_def).expect("settler def").clone();
    let max_hp = world.unit_stat(P0, &unit_def, Stat::Hp);
    let entity = world.entities.get(settler).expect("settler");
    assert_eq!(entity.hp, 40);
    assert_eq!(entity.hp, max_hp);

    let done: Vec<hf_sim::DefId> = events
        .iter()
        .filter_map(|event| match *event {
            SimEvent::ResearchDone { player, def } => {
                assert_eq!(player, P0);
                Some(def)
            }
            _ => None,
        })
        .collect();
    assert_eq!(done, expected);
    assert_eq!(done.len(), techs.len());

    hf_sim::systems::stats::run(&mut world, &events);
    assert_eq!(world.stats[0].techs, techs.len() as u32);

    let mut second = Vec::new();
    assert!(!hf_sim::apply_command(
        &mut world,
        P0,
        &Command::Cheat { code: 3 },
        &mut second
    ));
    assert!(second.is_empty());
    assert_eq!(world.entities.get(settler).expect("settler").hp, 40);
}

#[test]
fn ended_world_rejects_every_command() {
    let mut world = World::new(23);
    world.settings.cheats = true;
    assert!(cheat(&mut world, 4));
    assert!(!cheat(&mut world, 1));
    assert!(!hf_sim::apply_command(
        &mut world,
        P0,
        &Command::Resign,
        &mut Vec::new()
    ));
    assert!(!hf_sim::apply_command(
        &mut world,
        P0,
        &Command::Stop { units: Vec::new() },
        &mut Vec::new()
    ));
    let tick = world.tick;
    world.step(&[], &mut Vec::new());
    assert_eq!(
        world.tick,
        tick + 1,
        "step keeps advancing ticks after Ended"
    );
}
