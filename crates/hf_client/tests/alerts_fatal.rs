//! Headless checks that fatal hits on own units still produce alerts.

use hf_ai::Game;
use hf_client::app::{App, Demo};
use hf_client::ui::alerts::Alerts;
use hf_core::{EntityId, PlayerId, Pos};
use hf_net::LocalSession;
use hf_sim::{Order, SimEvent, World};

const ME: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);

/// Spawns the unit named `key` for `owner` at `pos`.
fn spawn(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit def");
    world.spawn_unit(def, owner, pos).expect("spawn unit")
}

#[test]
fn alerts_resolve_a_fatal_hit_from_the_pre_step_snapshot() {
    let mut world = World::new(7);
    let pos = Pos::new(1_500, 2_500);
    let own = spawn(&mut world, "levy", ME, pos);
    let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
    let mut alerts = Alerts::new();
    alerts.begin_tick(&world);
    world.entities.remove(own).expect("own unit removed");
    assert!(world.entities.get(own).is_none());

    let stale = EntityId {
        index: 999,
        generation: 0,
    };
    let stale_attacked = SimEvent::Attacked {
        target: stale,
        by: foe,
    };
    let stale_dealt = SimEvent::Dealt {
        target: stale,
        amount: 50,
        by: ENEMY,
    };
    alerts.push_from_event(&stale_attacked, &world, ME);
    alerts.push_from_event(&stale_dealt, &world, ME);
    assert_eq!(alerts.last_position(), None);
    assert!(!alerts.event_hits_player(&stale_attacked, &world, ME));
    assert!(!alerts.event_hits_player(&stale_dealt, &world, ME));

    let attacked = SimEvent::Attacked {
        target: own,
        by: foe,
    };
    let dealt = SimEvent::Dealt {
        target: own,
        amount: 50,
        by: ENEMY,
    };
    alerts.push_from_event(&attacked, &world, ME);
    alerts.push_from_event(&dealt, &world, ME);
    assert_eq!(alerts.last_position(), Some(pos));
    assert!(alerts.event_hits_player(&attacked, &world, ME));
    assert!(alerts.event_hits_player(&dealt, &world, ME));
    assert!(!alerts.event_hits_player(&attacked, &world, ENEMY));
    assert!(!alerts.event_hits_player(&dealt, &world, ENEMY));
}

#[test]
fn app_sim_tick_records_a_fatal_hit_on_an_own_unit() {
    let mut world = World::new(7);
    let own_pos = Pos::new(1_000, 1_000);
    let own = spawn(&mut world, "levy", ME, own_pos);
    world.entities.get_mut(own).expect("own unit").hp = 1;
    let foe = spawn(&mut world, "levy", ENEMY, Pos::new(1_500, 1_000));
    let attack_unit = world
        .entities
        .get_mut(foe)
        .and_then(|entity| entity.unit.as_mut())
        .expect("enemy has unit state");
    attack_unit.order = Order::Attack { target: own };
    attack_unit.target = Some(own);

    let session = LocalSession::new(Game::from_world(world), ME);
    let mut app = App::new(Demo::Terrain);
    app.session = Some(session.into());
    let mut events = Vec::new();
    app.sim_tick(&mut events);

    let world = app.session.as_ref().expect("session").world();
    assert!(
        world.entities.get(own).is_none(),
        "the lethal hit removes the own unit before alerts are recorded"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::Attacked { target, .. } if *target == own
    )));
    let dealt = events
        .iter()
        .find(|event| matches!(event, SimEvent::Dealt { target, .. } if *target == own))
        .expect("the lethal Dealt event targets the own unit");
    assert_eq!(app.alerts.last_position(), Some(own_pos));
    assert!(app.alerts.event_hits_player(dealt, world, ME));
    assert!(!app.alerts.event_hits_player(dealt, world, ENEMY));
}
