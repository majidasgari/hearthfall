//! Regression test: era technologies satisfy the trigger Research condition
//! after the normal research completion path (phase 22 review fix).

use hf_data::load_default;
use hf_sim::systems::trigger::{self, Condition, Effect, Trigger};
use hf_sim::{Command, DefId, PlayerId, SimEvent, Tile, World, apply_command};

const P0: PlayerId = PlayerId(0);

fn t(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn research(player: u8, tech: DefId) -> Condition {
    Condition::Research { player, tech }
}

#[test]
fn research_condition_satisfied_by_completed_era_tech() {
    let mut w = World::new_with(42, load_default().expect("default data loads"));
    w.players[0].resources = [100_000_000; 4];
    let hall_def = w.data.building_key("hall").expect("hall def");
    let hall = w
        .spawn_building(hall_def, P0, t(5, 5))
        .expect("hall spawns");
    let granary = w.data.building_key("granary").expect("granary def");
    let sawpit = w.data.building_key("sawpit").expect("sawpit def");
    w.spawn_building(granary, P0, t(15, 5))
        .expect("granary spawns");
    w.spawn_building(sawpit, P0, t(20, 10))
        .expect("sawpit spawns");
    let era2 = *w.data.tech_ids.get("era_2").expect("era_2 exists");
    assert_eq!(
        w.data.tech(era2).expect("era_2 def").kind,
        hf_data::TechKind::Era
    );
    w.triggers.push(Trigger {
        conditions: vec![research(0, era2)],
        effects: vec![Effect::Message {
            text: "era2".to_owned(),
        }],
        once: true,
        fired: false,
    });
    let mut pre_events = Vec::new();
    trigger::run(&mut w, &mut pre_events);
    assert!(
        !w.triggers[0].fired && pre_events.is_empty(),
        "era_2 must not fire before research"
    );
    let mut events = Vec::new();
    assert!(apply_command(
        &mut w,
        P0,
        &Command::Research {
            building: hall,
            def: era2
        },
        &mut events,
    ));
    assert_eq!(w.players[0].era, 1);
    while w
        .entities
        .get(hall)
        .and_then(|e| e.building.as_ref())
        .and_then(|b| b.research)
        .is_some()
    {
        assert!(!w.triggers[0].fired, "must not fire before era_2 completes");
        w.step(&[], &mut events);
    }
    if !w.triggers[0].fired {
        w.step(&[], &mut events);
    }
    assert_eq!(w.players[0].era, 2);
    assert!(
        !w.players[0].techs.contains(&era2),
        "era tech is not in techs"
    );
    assert!(w.triggers[0].fired);
    assert!(events.contains(&SimEvent::TriggerFired { index: 0 }));
    assert!(events.iter().any(|e| matches!(
        e,
        SimEvent::ResearchDone { player, def } if *player == P0 && *def == era2
    )));
}
